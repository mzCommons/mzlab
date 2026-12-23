//! The MS2 scans of a row in every file of the series (DDA only): which scans, with what isolation window, energy and scan range, how pure the
//! precursor was (MS1 before and after, interpolated to the time of the MS2), the consensus spectrum and the separation of isomers by the traces of
//! the main fragments. Used by `interp::build_row`.

use crate::sortc::SortC;
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::rawms2_checks::is_own;

/// The old path of `attributio::review::window::ms1_window_metrics`, which needs the review settings of the attribution engine.
#[cfg(feature = "attributio")]
pub use crate::attributio::review::window::ms1_window_metrics;
use crate::axis::half;
use crate::finder_base::ms2::{consensus, read_scans, Consensus, Ms2Sorted};
use crate::sweep::windows;

/// Isolation centre within this many ppm of the m/z of the row (as mzFinder pools the MS2).
pub const SELECT_PPM: f64 = 10.0;
/// Precursor window of the purity, ppm.
pub const PURITY_PPM: f64 = 5.0;
/// Purity below which a scan is chimeric and does not vote.
pub const PURITY_MIN: f64 = 0.8;
/// Correlation between the traces of two fragments below which they belong to different isomers.
pub const ISO_CORR: f64 = 0.5;
/// Fewest clean scans to look for isomers.
pub const ISO_MIN_SCANS: usize = 4;
/// Fragments whose traces are compared.
pub const ISO_FRAGMENTS: usize = 5;

/// The thresholds of the link (`tp.link`): `Default` is the constants above and `edit::MATCH_PPM`, which the page always uses.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkParams {
    pub select_ppm: f64,
    pub purity_ppm: f64,
    pub purity_min: f64,
    /// Tolerance of the modification (neutral formula change), ppm.
    pub match_ppm: f64,
    pub iso_corr: f64,
    pub iso_min_scans: usize,
    pub iso_fragments: usize,
}

impl Default for LinkParams {
    fn default() -> Self {
        LinkParams {
            select_ppm: SELECT_PPM,
            purity_ppm: PURITY_PPM,
            purity_min: PURITY_MIN,
            match_ppm: super::edit::MATCH_PPM,
            iso_corr: ISO_CORR,
            iso_min_scans: ISO_MIN_SCANS,
            iso_fragments: ISO_FRAGMENTS,
        }
    }
}

/// One MS2 scan linked to a row.
#[derive(Debug, Clone, PartialEq)]
pub struct Ms2Scan {
    pub file: usize,
    pub scan: usize,
    pub rt: f64,
    pub precursor: f64,
    pub iso: (f64, f64),
    pub ce: Option<f64>,
    pub scan_range: Option<(f64, f64)>,
    /// `NaN` when no MS1 scan lies around the MS2.
    pub purity: f64,
    pub chimeric: bool,
    pub mz: Vec<f64>,
    pub it: Vec<f64>,
}

/// Collision energy and scan range from a Thermo-style filter text (`... ms2 337.17@hcd30.00 [50.0000-355.0000]`), for the files whose index lacks them.
pub fn parse_filter(filter: &str) -> (Option<f64>, Option<(f64, f64)>) {
    let ce = filter.split('@').nth(1).and_then(|s| {
        let num: String = s
            .chars()
            .skip_while(|c| c.is_alphabetic())
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        num.parse().ok()
    });
    let range = filter.rfind('[').zip(filter.rfind(']')).and_then(|(a, b)| {
        let (lo, hi) = filter.get(a + 1..b)?.split_once('-')?;
        Some((lo.trim().parse().ok()?, hi.trim().parse().ok()?))
    });
    (ce, range)
}

/// Purity at time `t` from the purities of the MS1 scans before and after: `(time, purity)`; linear between them, the one that exists otherwise.
pub fn interpolate(t: f64, before: Option<(f64, f64)>, after: Option<(f64, f64)>) -> f64 {
    match (before, after) {
        (Some(b), Some(a)) if a.0 > b.0 => {
            b.1 + (a.1 - b.1) * ((t - b.0) / (a.0 - b.0)).clamp(0.0, 1.0)
        }
        (Some(b), _) => b.1,
        (None, Some(a)) => a.1,
        (None, None) => f64::NAN,
    }
}

/// The scans of file `k` that belong to the row (`select` with the edges of the peak in this file), without peaks and purity yet.
pub fn pick_scans<R: ReadAt>(ix: &Index<R>, k: usize, mz: f64, limits: (f64, f64)) -> Vec<Ms2Scan> {
    pick_scans_with(ix, k, mz, limits, &LinkParams::default())
}

/// `pick_scans` with the thresholds of `p`.
pub fn pick_scans_with<R: ReadAt>(
    ix: &Index<R>,
    k: usize,
    mz: f64,
    limits: (f64, f64),
    p: &LinkParams,
) -> Vec<Ms2Scan> {
    pick_scans_in(ix, &Ms2Sorted::of(ix), k, mz, limits, p)
}

/// `pick_scans_with` for a file whose `Ms2Sorted` is already built (one per file for all the rows).
pub fn pick_scans_in<R: ReadAt>(
    ix: &Index<R>,
    m2: &Ms2Sorted,
    k: usize,
    mz: f64,
    limits: (f64, f64),
    p: &LinkParams,
) -> Vec<Ms2Scan> {
    m2.select_file(k, mz, limits, p.select_ppm)
        .into_iter()
        .map(|(_, g, rt)| {
            let s = &ix.scans[g];
            let (fce, frange) = parse_filter(&s.filter);
            let ce = s
                .collision_energy
                .or_else(|| s.path.as_ref().and_then(|p| p.last().map(|x| x.2)))
                .or(fce);
            Ms2Scan {
                file: k,
                scan: g,
                rt,
                precursor: s.prec(mz),
                iso: s.iso.unwrap_or((mz, mz)),
                ce,
                scan_range: frange,
                purity: f64::NAN,
                chimeric: false,
                mz: vec![],
                it: vec![],
            }
        })
        .collect()
}

/// Fills `purity` and `chimeric` of `scans` (all of file `ix`) from the MS1 scans of the section of `polarity` around each of them.
pub fn fill_purity<R: ReadAt>(
    ix: &mut Index<R>,
    polarity: i8,
    scans: &mut [Ms2Scan],
) -> Result<()> {
    fill_purity_with(ix, polarity, scans, &LinkParams::default())
}

/// The places in the section `si` of the survey scans just before and just after each MS2 scan, of its own FAIMS voltage when it has one: the ions that pass
/// at another voltage are not in its window.
pub(crate) fn beside<R: ReadAt>(
    ix: &mut Index<R>,
    si: usize,
    scans: &[Ms2Scan],
) -> Result<Vec<(Option<usize>, Option<usize>)>> {
    let (rt, ids) = {
        let a = ix.arrays(si)?;
        (a.rt.clone(), a.scan_ids.clone())
    };
    let volt = |g: usize| ix.scans.get(g).and_then(|s| s.voltage());
    let same = |p: usize, v: Option<&str>| {
        let of = ids.get(p).and_then(|&g| usize::try_from(g).ok());
        v.is_none() || of.and_then(volt) == v
    };
    let find = |s: &Ms2Scan| {
        let (after, v) = (rt.partition_point(|&t| t <= s.rt), volt(s.scan));
        let first = (after.checked_sub(1), (after < rt.len()).then_some(after));
        (
            (0..after).rev().find(|&p| same(p, v)).or(first.0),
            (after..rt.len()).find(|&p| same(p, v)).or(first.1),
        )
    };
    Ok(scans.iter().map(find).collect())
}

/// `fill_purity` with the thresholds of `p`.
pub fn fill_purity_with<R: ReadAt>(
    ix: &mut Index<R>,
    polarity: i8,
    scans: &mut [Ms2Scan],
    p: &LinkParams,
) -> Result<()> {
    let Some(si) = ix.own_of(1, Some(polarity)) else {
        return Ok(());
    };
    let near = beside(ix, si, scans)?;
    let rt = ix.arrays(si)?.rt.clone();
    let mut asks: Vec<(f64, f64, usize, bool, u32)> = Vec::new();
    for (i, (s, n)) in scans.iter().zip(&near).enumerate() {
        if let Some(p) = n.0 {
            asks.push((s.iso.0, s.iso.1, i, true, p as u32));
        }
        if let Some(p) = n.1 {
            asks.push((s.iso.0, s.iso.1, i, false, p as u32));
        }
    }
    asks.sortc_by(|a, b| a.0.total_cmp(&b.0));
    let charge: Vec<u32> = scans
        .iter()
        .map(|s| ix.scans.get(s.scan).and_then(|x| x.charge))
        .map(|z| {
            z.map_or(1, |z| {
                u32::try_from(z.unsigned_abs().clamp(1, 100)).unwrap_or(1)
            })
        })
        .collect();
    let ranges: Vec<(f64, f64)> = asks.iter().map(|a| (a.0, a.1)).collect();
    // purity before / after each scan; the first window found for a scan stays
    let mut before_v: Vec<Option<f64>> = vec![None; scans.len()];
    let mut after_v: Vec<Option<f64>> = vec![None; scans.len()];
    windows(ix, si, &ranges, 1 << 20, |k, a, b, slab| {
        let (_, _, i, before, pos) = asks[k];
        let prec = scans[i].precursor;
        let tol = half(prec, p.purity_ppm);
        let (mut own, mut total) = (0.0, 0.0);
        for j in (a..b).filter(|&j| slab.pos[j] == pos) {
            total += slab.it[j];
            if is_own(slab.mz[j] - prec, tol, charge[i], true) {
                own += slab.it[j];
            }
        }
        if total > 0.0 {
            let slot = if before {
                &mut before_v[i]
            } else {
                &mut after_v[i]
            };
            slot.get_or_insert(own / total);
        }
        Ok(())
    })?;
    for (i, s) in scans.iter_mut().enumerate() {
        let at = |before: bool| {
            let pos = if before { near[i].0 } else { near[i].1 };
            let v = (if before { before_v[i] } else { after_v[i] })?;
            pos.and_then(|p| rt.get(p)).map(|&t| (t, v))
        };
        s.purity = interpolate(s.rt, at(true), at(false));
        s.chimeric = s.purity.is_nan() || s.purity < p.purity_min;
    }
    Ok(())
}

/// Reads the peaks of `scans` from the file.
pub fn fill_peaks<R: ReadAt>(ix: &mut Index<R>, scans: &mut [Ms2Scan]) -> Result<()> {
    let wanted: Vec<usize> = scans.iter().map(|s| s.scan).collect();
    for (s, (mz, it)) in scans.iter_mut().zip(read_scans(ix, &wanted)?) {
        s.mz = mz;
        s.it = it;
    }
    Ok(())
}

/// How the clean scans split into isomers.
#[derive(Debug, Clone, PartialEq)]
pub enum Isomers {
    Single,
    Separated(Vec<Vec<usize>>),
    NotSeparated,
}

/// Pearson correlation; 0 when a trace is flat.
pub fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    if saa <= 0.0 || sbb <= 0.0 {
        0.0
    } else {
        sab / (saa * sbb).sqrt()
    }
}

/// Intensity of the peak nearest to `mz` within `tol_ppm` in a scan (0 when none).
fn at(s: &Ms2Scan, mz: f64, tol_ppm: f64) -> f64 {
    let tol = half(mz, tol_ppm);
    s.mz.iter()
        .zip(&s.it)
        .filter(|(m, _)| (**m - mz).abs() <= tol)
        .map(|(_, i)| *i)
        .fold(0.0, f64::max)
}

/// Splits the clean scans (given in time order) into isomers by the traces of the strongest fragments of their consensus `cons`:
/// two groups of fragments whose traces correlate below `ISO_CORR`, and the scans each group dominates. Returns indices into `scans`.
pub fn separate(scans: &[&Ms2Scan], cons: &Consensus) -> Isomers {
    separate_with(scans, cons, &LinkParams::default())
}

/// `separate` with the thresholds of `p`.
pub fn separate_with(scans: &[&Ms2Scan], cons: &Consensus, p: &LinkParams) -> Isomers {
    if scans.len() < p.iso_min_scans || cons.mz.len() < 2 {
        return Isomers::Single;
    }
    let mut order: Vec<usize> = (0..cons.mz.len()).collect();
    order.sortc_by(|&a, &b| cons.rel[b].total_cmp(&cons.rel[a]));
    order.truncate(p.iso_fragments);
    let traces: Vec<Vec<f64>> = order
        .iter()
        .map(|&f| scans.iter().map(|s| at(s, cons.mz[f], 8.0)).collect())
        .collect();
    let mut seed = (0, 1, f64::INFINITY);
    for i in 0..traces.len() {
        for j in i + 1..traces.len() {
            let c = pearson(&traces[i], &traces[j]);
            if c < seed.2 {
                seed = (i, j, c);
            }
        }
    }
    if seed.2 >= p.iso_corr {
        return Isomers::Single;
    }
    let sum = |idx: &[usize]| -> Vec<f64> {
        (0..scans.len())
            .map(|s| idx.iter().map(|&i| traces[i][s]).sum())
            .collect()
    };
    let (mut ga, mut gb) = (vec![seed.0], vec![seed.1]);
    for i in (0..traces.len()).filter(|i| *i != seed.0 && *i != seed.1) {
        let (ca, cb) = (
            pearson(&traces[i], &traces[seed.0]),
            pearson(&traces[i], &traces[seed.1]),
        );
        if ca >= cb {
            ga.push(i)
        } else {
            gb.push(i)
        }
    }
    let (ta, tb) = (sum(&ga), sum(&gb));
    if pearson(&ta, &tb) >= p.iso_corr {
        return Isomers::Single;
    }
    let (ma, mb) = (
        ta.iter().copied().fold(0.0, f64::max),
        tb.iter().copied().fold(0.0, f64::max),
    );
    let mut groups = vec![vec![], vec![]];
    for s in 0..scans.len() {
        groups[usize::from(ta[s] / ma <= tb[s] / mb)].push(s);
    }
    if groups.iter().any(|g| g.len() < 2) {
        Isomers::NotSeparated
    } else {
        Isomers::Separated(groups)
    }
}

/// The consensus of the clean scans, and of each isomer group when they separate.
pub struct Pooled {
    pub consensus: Consensus,
    pub groups: Vec<Consensus>,
    pub isomers: Isomers,
}

pub fn pool(scans: &[Ms2Scan]) -> Pooled {
    pool_with(scans, &LinkParams::default())
}

/// `pool` with the thresholds of `p`.
pub fn pool_with(scans: &[Ms2Scan], p: &LinkParams) -> Pooled {
    let mut clean: Vec<&Ms2Scan> = scans.iter().filter(|s| !s.chimeric).collect();
    clean.sortc_by_key(|s| (s.file, s.rt.to_bits()));
    let spectra: Vec<(Vec<f64>, Vec<f64>)> =
        clean.iter().map(|s| (s.mz.clone(), s.it.clone())).collect();
    let cons = consensus(&spectra);
    let isomers = separate_with(&clean, &cons, p);
    let groups = match &isomers {
        Isomers::Separated(g) => g
            .iter()
            .map(|idx| consensus(&idx.iter().map(|&i| spectra[i].clone()).collect::<Vec<_>>()))
            .collect(),
        _ => vec![],
    };
    Pooled {
        consensus: cons,
        groups,
        isomers,
    }
}
