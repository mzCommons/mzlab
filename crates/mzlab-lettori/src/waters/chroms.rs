//! The chromatograms of a folder: the TIC of all the functions (the TICs of the index, merged in the order of time), one SRM (or SIC) per channel of each SIR/MRM function, the TIC of
//! the lock mass function, and the analog traces of the LC (`_CHROMS.INF` with `_CHROnnn.DAT`: pressure, flow, gradient, temperatures, a UV wavelength).

use super::folder::{f32_at, text, Folder};
use super::idx;
use super::mrm;
use super::reader::{Fun, WatersReader};
use mzlab_core::error::Result;
use mzlab_core::mzml::{ChromKind, Chromatogram};
use mzlab_core::sortc::slice_by;

const UNITS: &str = "number of detector counts";
const CHROMS_INF: &str = "_CHROMS.INF";
const HEADER: usize = 128;
const RECORD_INF: usize = 85;
const RECORD_DAT: usize = 8;

/// One analog trace: `_CHROMS.INF` record `n - 1` is the file `_CHROnnn.DAT`.
#[derive(Debug, Clone)]
pub(super) struct Analog {
    pub(super) n: u32,
    pub(super) name: String,
    pub(super) units: String,
    /// Counts of the file in one unit (1000000 for a wavelength in AU, 1 for the others seen).
    pub(super) scale: f64,
    /// The text after the name, as the file wrote it (`$CC$,scale,type,low,high,units`).
    pub(super) raw_value: String,
}

/// The analog traces `_CHROMS.INF` lists (none when the folder has no `_CHROMS.INF`); a list that is there and cannot be read leaves the traces out, with the notice that says so.
pub(super) fn analog(c: &mut Folder) -> (Vec<Analog>, Option<String>) {
    match listed(c) {
        Ok(v) => (v, None),
        Err(_) => (
            Vec::new(),
            Some(format!("{CHROMS_INF} unreadable: analog traces left out")),
        ),
    }
}

fn listed(c: &mut Folder) -> Result<Vec<Analog>> {
    let Some(b) = c.read(CHROMS_INF)? else {
        return Ok(Vec::new());
    };
    let n = b.len().saturating_sub(HEADER) / RECORD_INF;
    c.limits.ok_entries(n as u64)?;
    Ok((0..n)
        .map(|i| {
            let r = &b[HEADER + i * RECORD_INF..HEADER + (i + 1) * RECORD_INF];
            let mut fields = r[4..].split(|&x| x == 0);
            let name = text(fields.next().unwrap_or(&[])).trim().to_string();
            let raw_value = text(fields.next().unwrap_or(&[])).trim().to_string();
            let p: Vec<&str> = raw_value.split(',').collect();
            Analog {
                n: i as u32 + 1,
                name,
                units: p.get(5).map_or(String::new(), |u| u.trim().to_string()),
                scale: p
                    .get(1)
                    .and_then(|s| s.trim().parse().ok())
                    .filter(|x: &f64| x.is_finite() && *x > 0.0)
                    .unwrap_or(1.0),
                raw_value,
            }
        })
        .collect())
}

fn analog_kind(a: &Analog) -> ChromKind {
    let n = a.name.to_ascii_lowercase();
    if n.contains("pressure") {
        ChromKind::Pressure
    } else if a.units.eq_ignore_ascii_case("AU") || n.contains(" nm") {
        ChromKind::Pda
    } else {
        ChromKind::Analog
    }
}

fn trace(c: &mut Folder, a: &Analog, indice: usize) -> Result<Option<Chromatogram>> {
    let Some(b) = c.read(&format!("_CHRO{:03}.DAT", a.n))? else {
        return Ok(None);
    };
    if b.len() < HEADER {
        return Err(super::cuts::in_file(
            c,
            "err.file.folderDamaged",
            &format!("_CHRO{:03}.DAT", a.n),
        ));
    }
    let n = (b.len() - HEADER) / RECORD_DAT;
    c.limits.ok_entries(n as u64)?;
    let (mut time, mut intensity) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for r in b[HEADER..].chunks_exact(RECORD_DAT) {
        let (t, v) = (f64::from(f32_at(r, 0)), f64::from(f32_at(r, 4)) / a.scale);
        if t.is_finite() && v.is_finite() {
            time.push(t);
            intensity.push(v);
        }
    }
    Ok(Some(Chromatogram {
        index: indice,
        id: a.name.clone(),
        kind: analog_kind(a),
        q1: None,
        q3: None,
        unit: a.units.clone(),
        time,
        intensity,
    }))
}

/// The id of a channel of an SRM function: `SRM SIC Q1=277.1 Q3=71 ce=34 polarity=negative function=1 offset=0 name=ALA` (a SIR channel: `SIC 277.1 function=… offset=…`).
/// `srm` tells the two apart: see `product`.
/// Q1 and Q3 are the shortest decimals that give back the `f32` of `_FUNCTNS.INF`; `polarity=negative` only when `_extern.inf` says so, as in the other SRM readers.
fn channel_id(
    f: &Fun,
    j: usize,
    q: Option<(f32, f32)>,
    srm: bool,
    ce: Option<f64>,
    name: &str,
) -> String {
    let mut id = match q {
        Some((q1, q3)) if srm => format!("SRM SIC Q1={q1} Q3={q3}"),
        Some((q1, _)) => format!("SIC {q1}"),
        None => "SRM SIC".to_string(),
    };
    if let Some(ce) = ce.filter(|&x| x > 0.0) {
        id.push_str(&format!(" ce={ce}"));
    }
    if f.polarita < 0 {
        id.push_str(" polarity=negative");
    }
    id.push_str(&format!(" function={} offset={j}", f.f.indice));
    if !name.is_empty() {
        id.push_str(&format!(" name={}", name.replace(['\r', '\n'], " ")));
    }
    id
}

/// The `f32` of `_FUNCTNS.INF` as the decimal its label shows (`200.1`, not `200.10000610351562`), so the target m/z and the id agree.
fn decimal(x: f32) -> f64 {
    x.to_string().parse().unwrap_or(f64::from(x))
}

/// The chromatograms of one SIR/MRM function and how many of its scans are damaged (`mrm::damaged`), left out of every channel; `None` when its DAT
/// cannot be read as channels.
fn channels(
    l: &mut WatersReader,
    i: usize,
    first_one: usize,
) -> Result<Option<(Vec<Chromatogram>, usize)>> {
    let f = &l.funs[i];
    let (Some(dat), Some(larg)) = (f.dat, f.larg) else {
        return Ok(None);
    };
    if f.dat_len > l.c.limits.byte / 4 || !(larg == 2 || larg == 4) {
        return Ok(None);
    }
    let rows: Vec<_> = f.righe.iter().copied().filter(|r| r.count > 0).collect();
    let n = rows.iter().map(|r| r.count as usize).max().unwrap_or(0);
    l.c.limits
        .ok_entries((n as u64).saturating_mul(rows.len() as u64))?;
    let datum = l.c.read_from(dat, 0, f.dat_len)?;
    let f = &l.funs[i];
    // a channel has a point only in the scans that hold it: a scan with fewer records than channels gives no value, not 0
    let mut col: Vec<(Vec<f64>, Vec<f64>)> = vec![(Vec::new(), Vec::new()); n];
    let mut scans = Vec::with_capacity(rows.len());
    for r in &rows {
        let (o, len) = idx::extension(std::slice::from_ref(r), 0, larg, f.dat_len)?;
        let v = mrm::values(
            &datum[o as usize..(o + len) as usize],
            larg,
            r.count as usize,
        )?;
        scans.push((v, r.tic));
    }
    let bad = mrm::damaged(&scans);
    for (r, (v, _)) in rows
        .iter()
        .zip(scans)
        .zip(&bad)
        .filter_map(|(x, bad)| (!bad).then_some(x))
    {
        for (j, x) in v.into_iter().enumerate() {
            col[j].0.push(f64::from(r.rt));
            col[j].1.push(x);
        }
    }
    let can = f.f.channels();
    // A function with a product unlike its precursor is MRM, so a channel with Q3 = Q1 there is a transition too (a parent
    // that is not fragmented). In a SIR function every Q3 is Q1 or zero.
    let mrm = can.iter().any(|c| c.1 > 0.0 && c.1 != c.0);
    let product = |c: (f32, f32)| c.1 > 0.0 && (mrm || c.1 != c.0);
    let out = col
        .into_iter()
        .enumerate()
        .map(|(j, (time, intensity))| {
            let q = can.get(j).map(|c| (c.0, c.1));
            let ce = f.ee.as_ref().and_then(|t| t.value("Collision Energy", j));
            let name = f.names.get(j).map_or("", String::as_str);
            Chromatogram {
                index: first_one + j,
                id: channel_id(f, j, q, q.is_some_and(product), ce, name),
                kind: if q.is_some_and(product) {
                    ChromKind::Srm
                } else {
                    ChromKind::Sic
                },
                q1: q.map(|c| decimal(c.0)),
                q3: q.filter(|&c| product(c)).map(|c| decimal(c.1)),
                unit: UNITS.into(),
                time,
                intensity,
            }
        })
        .collect();
    Ok(Some((out, bad.iter().filter(|b| **b).count())))
}

/// The TIC of the scans of a set of functions, in the order of time.
fn tic(
    funs: &[Fun],
    keep: &dyn Fn(&Fun) -> bool,
    id: &str,
    kind: ChromKind,
) -> Option<Chromatogram> {
    let mut v: Vec<(f32, f32)> = Vec::new();
    for f in funs.iter().filter(|f| keep(f)) {
        v.extend(f.righe.iter().map(|r| (r.rt, r.tic)));
    }
    if v.is_empty() {
        return None;
    }
    slice_by(&mut v, |a, b| a.0.total_cmp(&b.0));
    Some(Chromatogram {
        index: 0,
        id: id.into(),
        kind,
        q1: None,
        q3: None,
        unit: UNITS.into(),
        time: v.iter().map(|x| f64::from(x.0)).collect(),
        intensity: v.iter().map(|x| f64::from(x.1)).collect(),
    })
}

pub(super) fn all_of_them(l: &mut WatersReader) -> Result<Vec<Chromatogram>> {
    let mut out: Vec<Chromatogram> = Vec::new();
    out.extend(tic(
        &l.funs,
        &|f| !f.f.riferimento() && !f.f.optical(),
        "TIC",
        ChromKind::Tic,
    ));
    for f in l.funs.iter().filter(|f| f.f.riferimento()) {
        let id = format!("lock mass function={} TIC", f.f.indice);
        let one = |g: &Fun| g.f.indice == f.f.indice;
        out.extend(tic(&l.funs, &one, &id, ChromKind::Other));
    }
    for i in 0..l.funs.len() {
        if !l.funs[i].f.mirato() {
            continue;
        }
        // a function whose channels cannot be read is left out with its notice, the other chromatograms are read
        match channels(l, i, out.len() + 1).ok().flatten() {
            Some((v, bad)) => {
                out.extend(v);
                l.funs[i].bad_visits = bad;
                if bad > 0 {
                    let k = l.funs[i].f.indice;
                    let a = format!("{}: function {k}: {bad} damaged scans left out", l.c.name);
                    l.warnings.push(("meta.notDecoded".into(), a));
                }
            }
            None if l.funs[i].left_out.is_some() => {}
            None => {
                let f = &mut l.funs[i];
                if f.dat.is_some() && f.decoded() {
                    f.bad_visits = f.righe.iter().filter(|r| r.count > 0).count();
                }
                let a = format!("{}: function {} channels", l.c.name, l.funs[i].f.indice);
                l.warnings.push(("meta.notDecoded".into(), a));
            }
        }
    }
    // before the bands of `_CHROMS.INF`: the first UV trace of a file is its total one
    if let Some(i) = super::uv::detector(&l.funs) {
        out.push(super::uv::total(&l.funs[i]));
    }
    let mut gone = Vec::new();
    for a in l.analogiche.clone() {
        let n = out.len();
        match trace(&mut l.c, &a, n) {
            Ok(h) => out.extend(h),
            Err(_) => gone.push(format!("{} ({})", a.n, a.name)),
        }
    }
    if !gone.is_empty() {
        let a = format!(
            "{}: {} analog traces unreadable, left out: {}",
            l.c.name,
            gone.len(),
            gone.join(", ")
        );
        l.warnings.push(("meta.notDecoded".into(), a));
    }
    for (i, h) in out.iter_mut().enumerate() {
        h.index = i;
    }
    Ok(out)
}
