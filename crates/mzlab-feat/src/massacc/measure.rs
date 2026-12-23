//! The trace of each reference ion in the MS1 scans of one index: per scan, the most intense peak inside the search window (its m/z, its intensity) and the summed intensity of the
//! window. Only the peak table of the index is read; nothing is written. Used by `massacc::run`.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::json::Value;

use super::refs::RefIon;
use super::Params;

/// A reference needs at least this many scans over `min_intensity` to have a trace.
pub const MIN_SCANS: usize = 3;
/// A listed background ion must be seen in at least this share of the MS1 scans of the file: background is there all along, an analyte is not.
pub const BACKGROUND_SHARE: f64 = 0.5;

/// The scans of one reference, in scan order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    /// Position of the reference in the list that was searched.
    pub r: usize,
    pub rt: Vec<f64>,
    /// m/z of the most intense peak of each scan.
    pub mz: Vec<f64>,
    pub inten: Vec<f64>,
    /// Summed intensity of the peaks in the window.
    pub sum: Vec<f64>,
    /// RT of the MS1 scans just before and just after each one (its own at the ends of the run and of the RT window). A scan with nothing over the
    /// intensity floor has no entry in the trace, so the entry before may be minutes away.
    pub beside: Vec<(f64, f64)>,
}

/// What one index gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileMeasure {
    /// Polarity of the MS1 group: 1, -1, or 0 when the file does not say it.
    pub pol: i8,
    pub n_scans: usize,
    /// SHA-256 of the file the index was made from (empty when it does not say).
    pub sha256: String,
    /// References that could be looked for in this file (their polarity is in it).
    pub searched: usize,
    pub traces: Vec<Trace>,
}

/// The MS1 group of a polarity: its position and its scans (None when it has none).
fn group<R: ReadAt>(index: &Index<R>, pol: Option<i8>) -> Option<(usize, usize)> {
    let si = index.section_of(1, pol)?;
    let n = index.sections[si].n_scans;
    (n > 0).then_some((si, n))
}

/// The lock mass the method record of a file declares (`method/1`, `ms.calibration.lock_mass`, as the Thermo and Waters readers write it); `None` when the text is empty, is not
/// JSON or has no lock mass. It is reported, never applied.
pub fn lock_mass(method: &str) -> Option<Value> {
    let doc = mzlab_core::json::parse(method.trim().as_bytes()).ok()?;
    doc.get("ms")?
        .get("calibration")?
        .get("lock_mass")
        .filter(|l| !l.is_null())
        .cloned()
}

/// The trace of one reference in the group `si` of `n_scans` scans (`rt` = their times), if it has enough scans over the intensity floor.
fn trace_of<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    reference: &RefIon,
    rt: &mut Option<Vec<f64>>,
    r: usize,
    p: &Params,
) -> Result<Option<Trace>> {
    let n_scans = index.sections[si].n_scans;
    let (lo, hi) = (
        reference.mz * (1.0 - p.search_ppm * 1e-6),
        reference.mz * (1.0 + p.search_ppm * 1e-6),
    );
    let (a, b) = (index.search(si, lo, false)?, index.search(si, hi, true)?);
    if b <= a {
        return Ok(None);
    }
    let mut peaks: Vec<(u32, f64, f64)> = Vec::new();
    index.each_peak(si, a, b, |scan, mz, y| {
        if y >= p.min_intensity {
            peaks.push((scan as u32, mz, y));
        }
    })?;
    if peaks.len() < MIN_SCANS {
        return Ok(None);
    }
    if rt.is_none() {
        *rt = Some(index.arrays(si)?.rt.clone());
    }
    let rt = rt.as_deref().unwrap_or_default();
    // by scan, the most intense peak first (the lower m/z on a tie)
    crate::sortc::by(&mut peaks, |x, y| {
        x.0.cmp(&y.0)
            .then(y.2.total_cmp(&x.2))
            .then(x.1.total_cmp(&y.1))
    });
    let mut t = Trace {
        r,
        ..Trace::default()
    };
    let mut i = 0;
    while i < peaks.len() {
        let j = peaks[i..]
            .iter()
            .position(|q| q.0 != peaks[i].0)
            .map_or(peaks.len(), |k| i + k);
        let at = peaks[i].0 as usize;
        let scan_rt = rt.get(at).copied().unwrap_or(f64::NAN);
        let inside = |x: f64| {
            let window = reference.window;
            x.is_finite() && window.is_none_or(|(w0, w1)| x >= w0 && x <= w1)
        };
        if inside(scan_rt) {
            let beside = |k: Option<usize>| {
                let x = k.and_then(|k| rt.get(k)).copied();
                x.filter(|&x| inside(x)).unwrap_or(scan_rt)
            };
            t.beside
                .push((beside(at.checked_sub(1)), beside(Some(at + 1))));
            t.rt.push(scan_rt);
            t.mz.push(peaks[i].1);
            t.inten.push(peaks[i].2);
            t.sum.push(peaks[i..j].iter().map(|q| q.2).sum());
        }
        i = j;
    }
    let needed = if reference.background {
        ((BACKGROUND_SHARE * n_scans as f64).ceil() as usize).max(MIN_SCANS)
    } else {
        MIN_SCANS
    };
    Ok((t.rt.len() >= needed).then_some(t))
}

/// The main MS1 group of the file with its polarity: the larger of the two polarities, else the group the index does not split.
fn main_group(
    pos: Option<(usize, usize)>,
    neg: Option<(usize, usize)>,
    all: Option<(usize, usize)>,
) -> Option<((usize, usize), i8)> {
    match (pos, neg) {
        (Some(a), Some(b)) => Some(if b.1 > a.1 { (b, -1) } else { (a, 1) }),
        (Some(a), None) => Some((a, 1)),
        (None, Some(b)) => Some((b, -1)),
        (None, None) => all.map(|a| (a, 0)),
    }
}

/// The traces of `refs` in `index`: one measure per polarity group, the main group first. A file that switches polarity gives two, so the
/// positive and the negative traces never share a fit; a reference that does not name its polarity is looked for in the main group only.
/// A file that does not say its polarity has the same scans for both: it gives one measure, with the polarity whose ions are found more often.
pub fn measure<R: ReadAt>(
    index: &mut Index<R>,
    refs: &[RefIon],
    p: &Params,
) -> Result<Vec<FileMeasure>> {
    let (pos, neg, all) = (
        group(index, Some(1)),
        group(index, Some(-1)),
        group(index, None),
    );
    let main = main_group(pos, neg, all);
    let base = FileMeasure {
        sha256: crate::series::source_sha256(index),
        ..FileMeasure::default()
    };
    let Some((g_main, pol_main)) = main else {
        return Ok(vec![base]);
    };
    let mut groups = vec![(g_main, pol_main)];
    if let (Some(a), Some(b)) = (pos, neg) {
        groups.push(if pol_main == 1 { (b, -1) } else { (a, 1) });
    }
    let unsaid = matches!((pos, neg), (Some(a), Some(b)) if a.0 == b.0);
    let mut out = Vec::with_capacity(groups.len());
    for (k, &((si, n), pol)) in groups.iter().enumerate() {
        let mut m = FileMeasure {
            pol,
            n_scans: n,
            ..base.clone()
        };
        let mut rt: Option<Vec<f64>> = None;
        for (r, reference) in refs.iter().enumerate() {
            let here = match reference.pol {
                0 => k == 0 || unsaid,
                x => x == pol,
            };
            if !here {
                continue;
            }
            m.searched += 1;
            m.traces
                .extend(trace_of(index, si, reference, &mut rt, r, p)?);
        }
        out.push(m);
    }
    if unsaid {
        // the first on a tie: the main group
        let second = usize::from(out.len() > 1 && out[1].traces.len() > out[0].traces.len());
        let mut best = out.swap_remove(second);
        best.pol = 0;
        return Ok(vec![best]);
    }
    Ok(out)
}
