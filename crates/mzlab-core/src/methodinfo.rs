//! Acquisition parameters stored in Analyst `.dam` (method) and `.wiff` (data) files: `read_methods` of `mzlab/reader/methodinfo.py`.
//! Values are 32-bit floats after the UTF-16 parameter name; the LC method is XML. Anything not recognised is left out.

use crate::error::Result;
use crate::json::round;
use crate::ole::Ole;
use mass_range::mass;

const NAMES: [(&str, &str, &str); 13] = [
    ("CUR", "Curtain gas (CUR)", "psi"),
    ("GS1", "Ion source gas 1 (GS1)", "psi"),
    ("GS2", "Ion source gas 2 (GS2)", "psi"),
    ("CAD", "Collision gas (CAD)", ""),
    ("IS", "IonSpray voltage (IS)", "V"),
    ("TEM", "Source temperature (TEM)", "°C"),
    ("ihe", "Interface heater (ihe)", ""),
    ("DP", "Declustering potential (DP)", "V"),
    ("EP", "Entrance potential (EP)", "V"),
    ("CEP", "Collision cell entrance potential (CEP)", "V"),
    ("CE", "Collision energy (CE)", "eV"),
    ("CXP", "Collision cell exit potential (CXP)", "V"),
    ("CES", "Collision energy spread (CES)", "eV"),
];

#[derive(Debug, Clone)]
pub struct Param {
    pub id: String,
    pub label: &'static str,
    pub value: f64,
    pub unit: &'static str,
}

#[derive(Debug, Clone, Default)]
pub struct Transition {
    pub q1: f64,
    pub q3: f64,
    pub dwell: f64,
    pub name: String,
    pub ce: Option<f64>,
    pub dp: Option<f64>,
    pub ep: Option<f64>,
    pub cep: Option<f64>,
    pub cxp: Option<f64>,
    /// Detection window (s) of a scheduled `.wiff` transition; `dwell` is then its target RT (min).
    pub window_s: Option<f64>,
}

#[derive(Debug, Clone)]
pub enum Kind {
    Mrm(Vec<Transition>),
    Scan {
        range: Option<[f64; 2]>,
        ce: Vec<f64>,
        /// Collision energy spread (`CES`) and declustering potential (`DP`) of the ranges, distinct values (the 3200 scan and the X500R / ZenoTOF layouts carry them).
        ces: Vec<f64>,
        dp: Vec<f64>,
        /// The fixed m/z the method isolates (product-ion codes 9 and 11); the precursor a dependent scan picks is not in the method.
        precursor: Option<f64>,
        /// `ExperimentHeader` +122: the scan type (`wiff::modes`); `None` when the header is missing.
        code: Option<u32>,
    },
}

#[derive(Debug, Clone)]
pub struct Experiment {
    pub index: usize,
    pub kind: Kind,
    /// The streams of the experiment that are damaged and so were not read (`DAMAGED_*`): counted and reported in `method/1`, never dropped silently.
    pub damaged: Vec<&'static str>,
    /// How the linear ion trap is filled, for a scan of the trap (EMS, EPI) whose method says it.
    pub fill: Option<fill::Fill>,
    /// The resolution set on Q1 (`low`, `unit`, `high`, `open`), for a scan where Q1 selects ions.
    pub q1_resolution: Option<&'static str>,
}

pub const DAMAGED_HEADER: &str = "experiment_header";
pub const DAMAGED_RANGE: &str = "mass_range";

#[derive(Debug, Clone, Default)]
pub struct Pda {
    pub start: Option<f64>,
    pub stop: Option<f64>,
    pub step: Option<f64>,
    pub freq: Option<f64>,
    pub lamp: String,
    pub cell: Option<f64>,
    pub slit: Option<f64>,
}

/// A point of the pump program (`None` = not set).
#[derive(Debug, Clone)]
pub struct GPoint {
    pub t: f64,
    pub b: Option<f64>,
    pub flow: Option<f64>,
}

pub use crate::methodview::Src;

#[derive(Debug, Clone)]
pub struct Lc {
    pub gradient: Vec<GPoint>,
    pub flow: Option<f64>,
    pub b0: Option<f64>,
    pub run_time: Option<f64>,
    pub pda: Pda,
    pub channels: Vec<(f64, Option<f64>)>,
    pub oven: Option<f64>,
    /// The source of each part (`gradient`, `run_time`, `flow`, `oven`, `pda`), only for the parts the reader can name; none for an unnamed one.
    pub src: Vec<(&'static str, Src)>,
}

#[derive(Debug, Clone, Default)]
pub struct Method {
    pub name: String,
    pub sample: Option<i64>,
    pub source: Vec<Param>,
    pub compound: Vec<Param>,
    pub file: Vec<(&'static str, String)>,
    pub experiments: Vec<Experiment>,
    pub lc: Option<Lc>,
    /// Maker of the format the method came from; empty = the SCIEX family (`.dam`, `.wiff`).
    pub maker: &'static str,
    /// Polarities the method declares (`positive`, `negative`), sorted; empty = the file holds none (a `.dam` does not).
    pub polarity: Vec<&'static str>,
}

fn num_param(v: f64) -> f64 {
    if v.abs() < 1e5 {
        round(v, 3)
    } else {
        v
    }
}

fn f32_at(d: &[u8], at: usize) -> Option<f64> {
    d.get(at..at + 4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64)
}

fn is_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

/// A run of `lo..=hi` pairs `[A-Za-z0-9]\x00` starting at `at`: the length in pairs.
fn pairs(d: &[u8], at: usize, hi: usize) -> usize {
    let mut n = 0;
    while n < hi && at + 2 * n + 1 < d.len() && is_alnum(d[at + 2 * n]) && d[at + 2 * n + 1] == 0 {
        n += 1;
    }
    n
}

fn ascii(b: &[u8]) -> String {
    b.chunks(2).map(|c| c[0] as char).collect()
}

fn find(d: &[u8], from: usize, to: usize, pat: &[u8]) -> Option<usize> {
    let to = to.min(d.len());
    (from..to.saturating_sub(pat.len() - 1)).find(|&i| d[i..].starts_with(pat))
}

/// Searches `from..to` for the UTF-16LE parameter tag `tag` (e.g. `b"\x04\x00C\x00E\x00"`) and returns the `f32` value immediately after it.
fn param_after(d: &[u8], from: usize, to: usize, tag: &[u8]) -> Option<f64> {
    find(d, from, to, tag)
        .and_then(|i| f32_at(d, i + tag.len()))
        .filter(|v| v.is_finite())
}

struct MrmHit {
    start: usize,
    end: usize,
    q1: f64,
    q3: f64,
    dwell: f64,
    len: u8,
    name: Vec<u8>,
}

/// One MRM transition: Q1, 0, Q3, dwell (ms), 0, length byte, 0, UTF-16 name, then the compound parameters (DP first).
fn mrm_at(d: &[u8], i: usize) -> Option<MrmHit> {
    if i + 22 > d.len()
        || d[i + 4..i + 8] != [0; 4]
        || d[i + 16..i + 20] != [0; 4]
        || d[i + 21] != 0
    {
        return None;
    }
    let mut p = i + 22;
    while p + 1 < d.len() && (0x20..=0x7e).contains(&d[p]) && d[p + 1] == 0 {
        p += 2;
    }
    if !d[p..].starts_with(&[4, 0, b'D', 0, b'P', 0]) {
        return None;
    }
    Some(MrmHit {
        start: i,
        end: p + 6,
        q1: f32_at(d, i)?,
        q3: f32_at(d, i + 8)?,
        dwell: f32_at(d, i + 12)?,
        len: d[i + 20],
        name: d[i + 22..p].to_vec(),
    })
}

fn transition_from_hit(d: &[u8], h: &MrmHit, end: usize) -> Transition {
    let p = |tag: &[u8]| param_after(d, h.start + 22, end, tag).map(|v| round(v, 2));
    Transition {
        q1: mass(h.q1),
        q3: mass(h.q3),
        dwell: h.dwell,
        name: ascii(&h.name),
        ce: p(&[4, 0, b'C', 0, b'E', 0]),
        dp: p(&[4, 0, b'D', 0, b'P', 0]),
        ep: p(&[4, 0, b'E', 0, b'P', 0]),
        cep: p(&[6, 0, b'C', 0, b'E', 0, b'P', 0]),
        cxp: p(&[6, 0, b'C', 0, b'X', 0, b'P', 0]),
        window_s: None,
    }
}

/// The scan-type code of experiment `i` (`ExperimentHeader` +122).
fn scan_code(ole: &Ole, base: &str, i: usize) -> Option<u32> {
    ole.read(&format!(
        "{base}DeviceMethod0/Period0/Experiment{i}/ExperimentHeader"
    ))
    .and_then(|h| {
        h.get(122..126)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    })
}

/// The shortest `ExperimentHeader` that holds the scan-type code (+122, 4 bytes).
const HEADER_MIN: usize = 126;

/// The fixed m/z of a product-ion experiment (`ExperimentHeader` +42 f64, codes 9 and 11): the precursor the method isolates. `Some(None)`: no fixed
/// precursor in this experiment; `None`: the header is too short, or the value is not a usable mass (damaged).
fn fixed_mz(ole: &Ole, base: &str, i: usize) -> Option<Option<f64>> {
    if !scan_code(ole, base, i).is_some_and(|c| matches!(c, 9 | 11)) {
        return Some(None);
    }
    let h = ole.read(&format!(
        "{base}DeviceMethod0/Period0/Experiment{i}/ExperimentHeader"
    ))?;
    let b: [u8; 8] = h.get(42..50)?.try_into().ok()?;
    let v = f64::from_le_bytes(b);
    (v.is_finite() && v > 0.0).then(|| Some(mass(v)))
}

/// Whether the `ExperimentHeader` of experiment `i` is there but too short to hold what is read from it.
fn header_cut(ole: &Ole, base: &str, i: usize) -> bool {
    ole.read(&format!(
        "{base}DeviceMethod0/Period0/Experiment{i}/ExperimentHeader"
    ))
    .is_some_and(|h| h.len() < HEADER_MIN)
}

fn experiments(ole: &Ole, base: &str) -> Vec<Experiment> {
    let mut out = Vec::new();
    for i in 0.. {
        let key = format!("{base}DeviceMethod0/Period0/Experiment{i}/MassRangeEx/MassRangeEx");
        // MRM (4) or SIM (Q1MI 1, Q3MI 3): a row of their table may have no name
        let is_mrm = scan_code(ole, base, i).is_some_and(|c| matches!(c, 1 | 3 | 4));
        let mut damaged = Vec::new();
        let mut kind = match (ole.read(&key), mass_range::announced(ole, base, i)) {
            (Some(d), Some(n)) => {
                let (kind, cut) = mass_range::counted(&d, n, is_mrm);
                if cut {
                    damaged.push(DAMAGED_RANGE);
                }
                kind
            }
            (Some(d), None) => guessed(&d, is_mrm),
            (None, _) => match older::experiment(ole, base, i) {
                // no file shows where this layout keeps the transitions: the table is said to be unread, not guessed
                Some(_) if is_mrm => {
                    damaged.push(DAMAGED_RANGE);
                    Kind::Mrm(Vec::new())
                }
                Some(k) => k,
                // the table of this experiment only is lost: it is said, and the ones after it are read
                None if mass_range::table_after(ole, base, i) => {
                    damaged.push(DAMAGED_RANGE);
                    mass_range::no_table(is_mrm)
                }
                None => break,
            },
        };
        if let Kind::Mrm(rows) = &mut kind {
            mass_range::settle_dwell(ole, base, i, rows);
        }
        if header_cut(ole, base, i) {
            damaged.push(DAMAGED_HEADER);
        }
        if let Kind::Scan {
            precursor,
            code,
            range,
            ..
        } = &mut kind
        {
            match fixed_mz(ole, base, i) {
                Some(p) => *precursor = p,
                None if !damaged.contains(&DAMAGED_HEADER) => damaged.push(DAMAGED_HEADER),
                None => {}
            }
            *code = scan_code(ole, base, i);
            if code.is_some_and(|c| matches!(c, 8 | 9)) {
                *range = older::tof_range(ole, base, i);
            }
        }
        out.push(Experiment {
            index: i,
            kind,
            damaged,
            fill: fill::read(ole, base, i, scan_code(ole, base, i)),
            q1_resolution: q1::read(ole, base, i, scan_code(ole, base, i)),
        });
    }
    older::drop_placeholders(ole, base, &mut out);
    out
}

/// The table of a header that announces no count: the transitions found by their layout (Q1, 0, Q3, dwell, 0, name, `DP` tag), else a scan range and energies.
fn guessed(d: &[u8], is_mrm: bool) -> Kind {
    let mut hits = Vec::new();
    let mut at = 0;
    while at < d.len() {
        match mrm_at(d, at) {
            Some(h) => {
                at = h.end;
                hits.push(h);
            }
            None => at += 1,
        }
    }
    hits.retain(|h| h.name.len() == h.len as usize && (is_mrm || !h.name.is_empty()));
    if !hits.is_empty() {
        let tr = hits
            .iter()
            .enumerate()
            .map(|(j, h)| transition_from_hit(d, h, hits.get(j + 1).map_or(d.len(), |n| n.start)))
            .collect();
        return Kind::Mrm(tr);
    }
    let mut ce: Vec<f64> = Vec::new();
    let mut at = 0;
    while at + 10 <= d.len() {
        if d[at..].starts_with(&[4, 0, b'C', 0, b'E', 0]) {
            let v = round(f32_at(d, at + 6).unwrap_or(0.0), 2);
            if !ce.contains(&v) {
                ce.push(v);
            }
            at += 10;
        } else {
            at += 1;
        }
    }
    crate::sortc::by(&mut ce, |a, b| a.total_cmp(b));
    let mut range = None;
    if d.len() >= 244 {
        let a = f32_at(d, 40).unwrap_or(f64::NAN);
        let b = if d.len() == 432 {
            f32_at(d, 240)
        } else {
            f32_at(d, 44)
        };
        if let Some(b) = b
            && 10.0 <= a
            && a < b
            && b <= 3000.0
        {
            range = Some([round(a, 2), round(b, 2)]);
        }
    }
    Kind::Scan {
        range,
        ce,
        ces: Vec::new(),
        dp: Vec::new(),
        precursor: None,
        code: None,
    }
}

#[path = "methodinfo/mass_range.rs"]
pub mod mass_range;

#[path = "methodinfo/fill.rs"]
pub mod fill;
#[path = "methodinfo/q1.rs"]
pub(crate) mod q1;

#[path = "methodinfo/older.rs"]
mod older;

#[path = "methodinfo/filerec.rs"]
mod filerec;
#[path = "methodinfo/lc.rs"]
mod lc;
#[path = "methodinfo/shimadzu_driver.rs"]
mod shimadzu_driver;
use filerec::file_info;
use lc::lc;

fn named(id: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    NAMES.iter().find(|n| n.0 == id)
}

fn source(ole: &Ole, base: &str) -> Vec<Param> {
    older::table(
        ole,
        &format!("{base}DeviceMethod0/Period0/Experiment0/IonSourceParamsTable/"),
    )
}

fn compound(ole: &Ole, base: &str) -> Vec<Param> {
    let mut out: Vec<Param> = Vec::new();
    let Some(d) = ole.read(&format!(
        "{base}DeviceMethod0/Period0/Experiment0/MassRangeEx/MassRangeEx"
    )) else {
        return older::table(
            ole,
            &format!("{base}DeviceMethod0/Period0/Experiment0/MassRange0/CompoundDepParams/"),
        );
    };
    let mut at = 0;
    while at + 2 < d.len() {
        let n = if (2..=12).contains(&d[at]) && d[at + 1] == 0 {
            pairs(&d, at + 2, 4)
        } else {
            0
        };
        if n < 2 {
            at += 1;
            continue;
        }
        let end = at + 2 + 2 * n;
        let id = ascii(&d[at + 2..end]);
        if let (Some(nm), true) = (named(&id), !out.iter().any(|p| p.id == id))
            && let Some(v) = f32_at(&d, end)
        {
            out.push(Param {
                id,
                label: nm.1,
                value: num_param(v),
                unit: nm.2,
            });
        }
        at = end;
    }
    out
}

fn method(ole: &Ole, base: &str) -> Method {
    Method {
        lc: lc(ole, base),
        ..spectrometer(ole, base)
    }
}

/// The method without its LC program.
fn spectrometer(ole: &Ole, base: &str) -> Method {
    Method {
        source: source(ole, base),
        compound: compound(ole, base),
        file: file_info(ole, base),
        experiments: experiments(ole, base),
        ..Default::default()
    }
}

fn digits(s: &str) -> i64 {
    s.chars()
        .filter(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .unwrap_or(0)
}

/// The method of sample `n` of a `.wiff` (`None` when the file has no `MethodN`: the samples of a batch may outnumber the methods).
pub fn method_of_sample(ole: &Ole, n: u32) -> Option<Method> {
    Some(Method {
        lc: lc(ole, &format!("MethodSubtree/Method{n}/")),
        ..spectrometer_of_sample(ole, n)?
    })
}

/// As `method_of_sample`, without the LC program: what the opening of the data needs. The module that only lists the streams of a `.wiff` does not carry the readers of the pumps.
pub(crate) fn spectrometer_of_sample(ole: &Ole, n: u32) -> Option<Method> {
    let base = format!("MethodSubtree/Method{n}/");
    ole.has(&format!(
        "{base}DeviceMethod0/Period0/Experiment0/ExperimentHeader"
    ))
    .then(|| Method {
        name: format!("Method {n}"),
        sample: Some(n as i64),
        ..spectrometer(ole, &base)
    })
}

/// `[{name, source, compound, file, ...}]` for a `.dam` (one method) or a `.wiff` (one per sample).
pub fn read_methods(data: Vec<u8>, file_name: &str) -> Result<Vec<Method>> {
    let ole = Ole::open(data, file_name, &crate::readers::Limits::held())?;
    let mut subs: Vec<String> = ole
        .paths_list()
        .filter(|k| k.starts_with("MethodSubtree/Method"))
        .filter_map(|k| k.split('/').nth(1))
        .map(String::from)
        .collect();
    crate::sortc::any_by_key(&mut subs, |s| digits(s));
    subs.dedup();
    if !subs.is_empty() {
        return Ok(subs
            .iter()
            .map(|s| Method {
                name: s.replace("Method", "Method "),
                sample: Some(digits(s)),
                ..method(&ole, &format!("MethodSubtree/{s}/"))
            })
            .collect());
    }
    Ok(vec![Method {
        name: file_name.to_string(),
        sample: None,
        ..method(&ole, "")
    }])
}
