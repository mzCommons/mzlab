//! `features.ms2_link@1`: the MS2 scans of DDA files and of dedicated MS2 files linked to the rows of a feature table by precursor m/z and RT (between the edges of the peak, else inside a window around its apex, both in the times of the file when the table was made from it), one link
//! per (row, file, collision energy), each with its provenance (file, SHA-256 of its source, scan numbers, CE, apex RT, scan count) and the nitrogen-rule
//! parity of the precursor. Manual links and unlinks (`decisions`, actor user) are applied after the automatic pass and reported, never silently.
//! `flow run` (`mzlab-cli`) and the browser (`mzlab-feat-wasm`) call `link_text`, so the `ms2links/1` text is the same bytes.

mod apply;
mod decide;
mod json;
pub mod slot;

pub use decide::decide_text;

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::{round, Value};

use crate::ms2own::{row_of_scan, time_of_flight, Near, TOF_PICK};
use crate::sortc;

/// Q1 isolation at unit resolution: the m/z window of a unit-resolution file when `tol_da` is not set (logged as an automatic choice).
pub const UNIT_TOL: f64 = 0.5;
const TOL_PPM: f64 = 6.0;
/// Mass of a proton, for the neutral nominal mass of the (de)protonated ion.
const PROTON: f64 = mzlab_core::elements::PROTON_6DP;

/// The thresholds of the step; the defaults are those of the descriptor.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    pub tol_ppm: f64,
    /// Da on every file when set; else ppm on a high-resolution index (`TOF_PICK` on a time-of-flight one, unless `tol_ppm` is changed) and `UNIT_TOL` on a
    /// unit-resolution one.
    pub tol_da: Option<f64>,
    /// Minutes on each side of the row RT within which an MS2 scan outside the edges of the peak may belong to it.
    pub rt_window: f64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            tol_ppm: TOL_PPM,
            tol_da: None,
            rt_window: 0.2,
        }
    }
}

impl Params {
    /// From the object of the resolved parameters; a missing one keeps its default, a wrong one is `err.flow.param.type`. The other parameters of the step
    /// (`default_half_window`, `weak`, `margin_s`) belong to the pass inside `features.detect` and are ignored here.
    pub fn from_value(v: &Value) -> Result<Params> {
        let mut p = Params::default();
        let bad = |name: &str| {
            Error::new("err.flow.param.type")
                .with("instance", "features.ms2_link")
                .with("param", name)
                .with(
                    "detail",
                    v.get(name)
                        .map(mzlab_core::flow::value_text)
                        .unwrap_or_default(),
                )
        };
        let num = |name: &str| -> Result<Option<f64>> {
            match v.get(name) {
                None => Ok(None),
                Some(x) if x.is_null() => Ok(None),
                Some(x) => x
                    .f64()
                    .filter(|n| n.is_finite() && *n >= 0.0)
                    .map(Some)
                    .ok_or_else(|| bad(name)),
            }
        };
        if let Some(x) = num("tol_ppm")? {
            p.tol_ppm = x;
        }
        p.tol_da = num("tol_da")?;
        if let Some(x) = num("rt_window")? {
            p.rt_window = x;
        }
        Ok(p)
    }
}

/// An MS2 scan of a file, as the link needs it.
#[derive(Clone, Debug)]
pub(crate) struct Ms2 {
    pub number: i64,
    pub rt: f64,
    pub prec: f64,
    pub ce: Option<f64>,
    pub polarity: i8,
    /// The charge the scan declares, without sign; 0: none.
    pub charge: u64,
    pub tic: f64,
}

/// A file of the step: name, SHA-256 of its source (of the index when it names none), whether it has survey scans (DDA) and its MS2 scans; `tol` is its m/z window as (value, unit word).
pub(crate) struct File {
    pub name: String,
    pub sha256: String,
    pub dda: bool,
    pub tol: (f64, &'static str),
    pub scans: Vec<Ms2>,
    /// The SHA-256 of the file its index was built from.
    pub source: String,
    /// How far each row is from its RT in the times of this file (min); empty for a file the table was not made from.
    pub moved: Vec<f64>,
}

impl File {
    /// Row `k` in the times of this file.
    pub fn row(&self, rows: &[Row], k: usize) -> Row {
        let d = self.moved.get(k).copied().unwrap_or(0.0);
        let r = rows[k];
        Row {
            rt: r.rt + d,
            edges: (r.edges.0 + d, r.edges.1 + d),
            ..r
        }
    }

    /// The m/z window around `mz` on this file.
    pub fn window(&self, mz: f64) -> f64 {
        match self.tol.1 {
            "ppm" => self.tol.0 * mz * 1e-6,
            _ => self.tol.0,
        }
    }
}

/// A row of the table: id, m/z, RT and the edges of its peak, min (the RT twice when the table has none).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub id: u32,
    pub mz: f64,
    pub rt: f64,
    pub edges: (f64, f64),
}

impl Row {
    fn holds(&self, rt: f64) -> bool {
        (self.edges.0..=self.edges.1).contains(&rt)
    }

    /// Whether a scan at `rt` can be of the row: inside its peak, or within `window` of its apex.
    pub fn reaches(&self, rt: f64, window: f64) -> bool {
        self.holds(rt) || (rt - self.rt).abs() <= window
    }
}

/// A link of scans of one file to one row, at one collision energy.
#[derive(Clone, Debug)]
pub(crate) struct Link {
    pub row: usize,
    pub file: usize,
    pub ce: Option<f64>,
    /// Indexes into `File::scans`.
    pub scans: Vec<usize>,
    pub user: bool,
}

/// What the run made: the files, the links and the applied decisions.
pub(crate) struct Run {
    pub params: Params,
    pub rows: Vec<Row>,
    /// The charge the isotopes of each row gave, without sign; 0: none.
    pub charges: Vec<u64>,
    pub files: Vec<File>,
    pub links: Vec<Link>,
    pub decisions: Vec<apply::Applied>,
    /// The polarity the table was detected in (`None`: all scans); the scans of the other one are not linked and are counted per file.
    pub polarity: Option<i8>,
}

fn file_of<R: ReadAt>(name: &str, mut r: R, size: u64, p: &Params) -> Result<File> {
    let ix = Index::open(&mut r, size)?;
    let dda = ix.scans.iter().any(|s| s.level == 1);
    let tol = match p.tol_da {
        Some(d) => (d, "Da"),
        // a tolerance the plan writes wins
        None if ix.hr1() && p.tol_ppm == TOL_PPM && time_of_flight(&ix) => (TOF_PICK, "Da"),
        None if ix.hr1() => (p.tol_ppm, "ppm"),
        None => (UNIT_TOL, "Da unit"),
    };
    let scans = ix
        .scans
        .iter()
        .enumerate()
        .filter(|(_, s)| s.level == 2)
        .filter_map(|(i, s)| {
            Some(Ms2 {
                number: s.number(i),
                rt: s.rt,
                prec: s.isolated_ion()?,
                ce: s.collision_energy,
                polarity: s.polarity,
                charge: s.charge.map_or(0, i64::unsigned_abs),
                tic: s.tic,
            })
        })
        .collect();
    let source = crate::series::source_sha256(&ix);
    let sha256 = match source.is_empty() {
        false => source.clone(),
        true => mzlab_core::budget::sha256_hex_at(&mut r, size)?,
    };
    Ok(File {
        name: name.to_string(),
        sha256,
        dda,
        tol,
        scans,
        source,
        moved: Vec::new(),
    })
}

/// The rows of the table, their charges and the polarity it was detected in (`None` when the detection took the file as it came). A row is in the common
/// frame of the series: the files the table was made from get their distance from it (`File::moved`).
fn rows_of(table: &[u8], files: &mut [File]) -> Result<(Vec<Row>, Vec<u64>, Option<i8>)> {
    let (t, meta) = crate::store_read::read_table(table)?;
    let inputs = crate::store_read::origin_from_meta(&meta).inputs;
    for f in files.iter_mut().filter(|f| !f.source.is_empty()) {
        if let Some(k) = inputs.iter().take(t.n_files).position(|i| i.1 == f.source) {
            f.moved = (0..t.len()).map(|r| t.moved(r, k)).collect();
        }
    }
    let pol = crate::recipe::polarity_text(meta.get("recipe").and_then(|x| x.str()).unwrap_or(""));
    let charges = (0..t.len())
        .map(|r| match t.meta.is_empty() {
            true => 0,
            false => u64::from(t.meta.get(r).charge.unsigned_abs()),
        })
        .collect();
    Ok((
        (0..t.len())
            .map(|r| Row {
                id: t.id(r),
                mz: t.mz[r],
                rt: t.rt[r],
                edges: match t.meta.is_empty() {
                    true => (t.rt[r], t.rt[r]),
                    false => (
                        f64::from(t.meta.get(r).rt_lo),
                        f64::from(t.meta.get(r).rt_hi),
                    ),
                },
            })
            .collect(),
        charges,
        pol,
    ))
}

/// Whether a scan of polarity `scan` can belong to a table detected in `table`: as the detection links its own MS2 (`ms2::candidates`), a positive table
/// takes positive scans and those with no polarity recorded, a negative one only negative scans, a table of no polarity takes all.
pub(crate) fn same_polarity(table: Option<i8>, scan: i8) -> bool {
    match table {
        None => true,
        Some(1) => scan >= 0,
        Some(x) => scan == x,
    }
}

/// The rows with an m/z, by m/z: a scan looks only at those within its window, so the pass does not grow with scans x rows.
fn by_mz(rows: &[Row]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..rows.len()).filter(|&k| !rows[k].mz.is_nan()).collect();
    sortc::by(&mut order, |&a, &b| rows[a].mz.total_cmp(&rows[b].mz));
    order
}

/// The row of a scan (`row_of_scan`) among those with m/z within the file window and RT inside the peak or within `rt_window` of its apex; `order` is `by_mz`.
fn best_row(rows: &[Row], order: &[usize], f: &File, s: &Ms2, rt_window: f64) -> Option<usize> {
    let w = f.window(s.prec);
    let from = order.partition_point(|&k| s.prec - rows[k].mz > w);
    let near: Vec<Near> = order[from..]
        .iter()
        .take_while(|&&k| (s.prec - rows[k].mz).abs() <= w)
        .map(|&k| (k, f.row(rows, k)))
        .filter(|(_, r)| r.reaches(s.rt, rt_window))
        .map(|(row, r)| Near {
            row,
            mz: r.mz,
            holds: r.holds(s.rt),
            d_rt: (s.rt - r.rt).abs(),
        })
        .collect();
    row_of_scan(s.prec, w, &near)
}

/// The CE of a scan as a group key (0.1 V steps; `None` when the file does not record it).
pub(crate) fn ce_key(ce: Option<f64>) -> Option<i64> {
    ce.map(|c| (c * 10.0).round() as i64)
}

/// The automatic links: every MS2 scan of the polarity of the table to its best row, grouped by (row, file, CE) in the order of first appearance.
fn auto_links(rows: &[Row], files: &[File], rt_window: f64, pol: Option<i8>) -> Vec<Link> {
    let order = by_mz(rows);
    let mut links: Vec<Link> = Vec::new();
    // the last link of every row and, for every link, the one of its row before it: the links of a scan's row are found without reading them all
    let (mut last, mut before) = (vec![None; rows.len()], Vec::new());
    for (fi, f) in files.iter().enumerate() {
        for (si, s) in f.scans.iter().enumerate() {
            if !same_polarity(pol, s.polarity) {
                continue;
            }
            let Some(row) = best_row(rows, &order, f, s, rt_window) else {
                continue;
            };
            let mut at: Option<usize> = last[row];
            while let Some(l) = at.filter(|&l| links[l].file == fi) {
                if ce_key(links[l].ce) == ce_key(s.ce) {
                    break;
                }
                at = before[l];
            }
            match at.filter(|&l| links[l].file == fi) {
                Some(l) => links[l].scans.push(si),
                None => {
                    before.push(last[row]);
                    last[row] = Some(links.len());
                    links.push(Link {
                        row,
                        file: fi,
                        ce: s.ce,
                        scans: vec![si],
                        user: false,
                    });
                }
            }
        }
    }
    links
}

/// The scan of a link with the highest TIC (the first on a tie): its RT is the apex of the link, its precursor the one reported.
pub(crate) fn apex<'a>(f: &'a File, l: &Link) -> &'a Ms2 {
    let mut best = &f.scans[l.scans[0]];
    for &i in &l.scans[1..] {
        if f.scans[i].tic > best.tic {
            best = &f.scans[i];
        }
    }
    best
}

/// Neutral nominal mass of the precursor of `charge` as its protonated ion (polarity + or not recorded) or its deprotonated one, and the ion assumed.
pub(crate) fn nominal(prec: f64, polarity: i8, charge: u64) -> (i64, String) {
    let proton = if polarity < 0 { -PROTON } else { PROTON };
    let mass = (prec - proton) * charge.max(1) as f64;
    (
        mass.round() as i64,
        mzlab_core::specwrite::proton_ion(polarity < 0, charge),
    )
}

pub(crate) fn r4(x: f64) -> f64 {
    round(x, 4)
}

/// The `ms2links/1` text. `names[k]` is the name of file `k`; `open(k)` gives the bytes of its `.mzidx` and their size; `table` is the `.mzfeat`;
/// `decisions` the text of an earlier `ms2links/1` (or a decisions file) whose `decisions` are applied after the automatic pass.
pub fn link_text(
    names: &[String],
    open: &mut dyn FnMut(usize) -> Result<(Box<dyn ReadAt>, u64)>,
    table: &[u8],
    decisions: Option<&[u8]>,
    params: &Value,
) -> Result<String> {
    let p = Params::from_value(params)?;
    let mut files = Vec::with_capacity(names.len());
    for (k, n) in names.iter().enumerate() {
        let (r, size) = open(k)?;
        files.push(file_of(n, r, size, &p)?);
    }
    let (rows, charges, pol) = rows_of(table, &mut files)?;
    let mut links = auto_links(&rows, &files, p.rt_window, pol);
    let asked = match decisions {
        Some(b) => decide::read(b)?,
        None => Vec::new(),
    };
    let decisions = apply::apply(&rows, &files, &mut links, &asked, p.rt_window);
    let run = Run {
        params: p,
        rows,
        charges,
        files,
        links,
        decisions,
        polarity: pol,
    };
    Ok(json::text(&run))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
