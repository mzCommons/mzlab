//! MRM files (one chromatogram per transition Q1 > Q3, no scans): the same table as the other files, with the transition as the unit.
//!
//! A peak is a peak of the chromatogram of a transition, found by its own resolver: the 3200 reports multiples of one count, mostly zeros, so the
//! chromatogram is averaged over seconds and its counting noise made even (`Stabilise`) before the peaks are measured in standard deviations; its `mz`
//! is the Q1 and its `q3` the Q3. There are no isotopes, no MS2 and no families: the Q3 is already the proof.
//! The series are aligned by transition (Q1, Q3 to 0.01) and RT, and the cells without a peak are integrated on the chromatogram of the transition.
//! The qualifier/quantifier ratios and the long table of the calibration standards are here too; the calibration line is never computed.

use crate::sortc::SortC;
use mzlab_core::error::Result;
use mzlab_core::peakq::{quality, Quality};
use mzlab_core::source::Traces;
use std::collections::BTreeMap;

mod resolver;
mod step;
use resolver::{area_above, boxcar, odd_points, resolve, strongest, Span, Stabilise};
pub use step::{
    manifest_shells, mrm_table, mrm_table_of, Shell, Tabled, WARN_CUT, WARN_NO_TRANSITIONS,
    WARN_REPEATED,
};

use crate::gapfill::{expected_window, FillParams};
use crate::recipe::Recipe;
use crate::store::{write_file_to, write_table_to, Origin};
use crate::table::*;
use mzlab_core::budget::WriteAt;

/// The chromatogram of one transition: times in minutes.
#[derive(Debug, Clone, PartialEq)]
pub struct Srm {
    pub q1: f64,
    pub q3: f64,
    pub name: String,
    pub t: Vec<f64>,
    pub y: Vec<f64>,
}

/// The SRM chromatograms of a file read through `Tracce` (an mzML: `MzmlTraces`, whose `scans_end` is where its last scan ends, 0 without scans; or a sample of a
/// vendor file), ordered by Q1 then Q3.
pub fn read_srm<T: Traces>(t: &mut T) -> Result<Vec<Srm>> {
    let mut out: Vec<Srm> = mzlab_core::srm::leggi(t)?
        .into_iter()
        .map(|s| Srm {
            q1: s.q1,
            q3: s.q3,
            name: s.name,
            t: s.t,
            y: s.y,
        })
        .collect();
    out.sortc_by(|a, b| a.q1.total_cmp(&b.q1).then(a.q3.total_cmp(&b.q3)));
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct MrmParams {
    /// Rise of a peak over the higher of its valleys, in standard deviations of the noise of the averaged chromatogram (`Stabilise`). The rise is the
    /// difference of two noisy points (x 1.4) picked as the extremes among the thousands of windows of a chromatogram, and with a few counts per window
    /// the Poisson tail is longer than the Gaussian one: 10 keeps that noise out.
    pub snr: f64,
    /// Lowest height of a peak, counts; the noise of the chromatogram sets the real threshold above it. In a file written in fractions of a count the
    /// default is that many times its smallest value (`lowest`).
    pub min_height: f64,
    /// Shortest LC peak at its base, seconds: the chromatogram is smoothed over half of it and a peak spans at least all of it. A peak of liquid
    /// chromatography lasts seconds (a few in UHPLC, tens in HPLC) while an MRM chromatogram has a point every few hundredths of a second: a width in
    /// points would let an isolated count through.
    pub min_width_s: f64,
    /// Peaks of one transition closer than this (minutes) are one row.
    pub rt_gap: f64,
    /// Half width added to the window of the peak when a cell is integrated (minutes).
    pub fill_tol: f64,
    pub fill: bool,
}

impl Default for MrmParams {
    fn default() -> Self {
        MrmParams {
            snr: 10.0,
            min_height: 10.0,
            min_width_s: 3.0,
            rt_gap: 0.15,
            fill_tol: 0.1,
            fill: true,
        }
    }
}

/// The transition key: Q1 and Q3 to the hundredth of a dalton.
fn key(q: f64) -> i64 {
    (q * 100.0).round() as i64
}

/// Median interval between two points, seconds.
fn interval(t: &[f64]) -> f64 {
    let mut d: Vec<f64> = t.windows(2).map(|w| (w[1] - w[0]) * 60.0).collect();
    crate::sortc::by(&mut d, f64::total_cmp);
    d.get(d.len() / 2).copied().unwrap_or(0.0)
}

/// The chromatogram averaged over half the shortest peak, the same in standard deviations of its noise (`Stabilise`), and that deviation in counts.
fn smoothed(s: &Srm, p: &MrmParams) -> (Vec<f64>, Vec<f64>, f64) {
    let y = &s.y[..s.y.len().min(s.t.len())];
    let w = odd_points(p.min_width_s / 2.0, interval(&s.t));
    let ys = boxcar(y, w);
    let st = Stabilise::new(y, w);
    let zs = ys.iter().map(|&v| st.z(v)).collect();
    (ys, zs, st.sigma)
}

/// The lowest height of a peak of this file. Ten counts are above everything in a file scaled to 1, whose table would be empty: when the smallest positive
/// value is under one count, the default counts that value. A height the user chose holds as it is.
fn lowest(traces: &[Srm], p: &MrmParams) -> f64 {
    if p.min_height != MrmParams::default().min_height {
        return p.min_height;
    }
    let all = traces.iter().flat_map(|s| &s.y).copied();
    p.min_height * all.filter(|&v| v > 0.0).fold(1.0, f64::min)
}

/// The peaks of every transition of a file, ordered by Q1, Q3 and RT. Area in counts x seconds. The chromatogram is averaged over half the shortest
/// peak (`MrmParams.min_width_s`) and stabilised (`Stabilise`); a peak rises `MrmParams.snr` standard deviations over its valleys and spans at least
/// `min_width_s`. Height and area are taken on the averaged chromatogram (the moving average keeps the area); a peak without area is dropped.
pub fn detect(traces: &[Srm], p: &MrmParams) -> FileFeatures {
    let mut f = FileFeatures {
        dt: traces.first().map_or(0.0, |s| interval(&s.t)),
        ..FileFeatures::default()
    };
    let min_height = lowest(traces, p);
    for s in traces {
        let dt = interval(&s.t);
        let (ys, zs, sigma) = smoothed(s, p);
        let min_pts = if dt > 0.0 {
            (p.min_width_s / dt).ceil() as usize
        } else {
            0
        }
        .max(3);
        for k in resolve(&zs, p.snr, min_pts) {
            let area = area_above(&s.t, &ys, k.lo, k.hi) * 60.0;
            if ys[k.apex] < min_height || area <= 0.0 {
                continue;
            }
            let q = quality(&s.t, &ys, k.lo, k.hi, sigma);
            push_peak(&mut f, s, &k, (ys[k.apex], area), &q);
        }
    }
    f
}

/// Appends the peak `k` of the transition `s` to `f`, with its height and its area in counts x seconds.
fn push_peak(f: &mut FileFeatures, s: &Srm, k: &Span, (height, area): (f64, f64), q: &Quality) {
    f.mz.push(s.q1);
    f.q3.push(s.q3);
    f.rt.push(s.t[k.apex] as f32);
    f.left.push(s.t[k.lo] as f32);
    f.right.push(s.t[k.hi] as f32);
    f.apex.push(k.apex as u32);
    f.scan_lo.push(k.lo as u32);
    f.scan_hi.push(k.hi as u32);
    f.area.push(area);
    f.height.push(height as f32);
    f.npts
        .push((k.hi - k.lo + 1).min(usize::from(u16::MAX)) as u16);
    f.flags.push(FLAG_GOOD);
    f.iso_group.push(0);
    f.charge.push(1);
    f.shape.push(q.gaussian as f32);
    f.snr.push(k.rise as f32);
    f.fwhm.push(0.0);
    f.asym.push(q.asymmetry.unwrap_or(0.0) as f32);
    f.gaps.push(0);
    f.qreason.push(0);
    f.ms2_n.push(0);
    f.purity.push(-1.0);
    f.area_win.push(area);
    f.family_id.push(0);
    f.role.push(ROLE_M);
    f.alt.push(0);
}

/// (key of Q1, key of Q3, RT, file, position in the file) of a peak, and the transition key with the (file, position) of the peaks of a row.
type Peak = (i64, i64, f32, usize, usize);
type Cluster = ((i64, i64), Vec<(usize, usize)>);

/// Aligns the files by transition and RT. Cells without a peak have area 0, NaN apex and width, state `CELL_ABSENT`.
pub fn align(files: &[&FileFeatures], p: &MrmParams) -> Aligned {
    let nf = files.len();
    let mut all: Vec<Peak> = Vec::new();
    for (k, f) in files.iter().enumerate() {
        for i in 0..f.len() {
            all.push((key(f.mz[i]), key(f.q3[i]), f.rt[i], k, i));
        }
    }
    all.sortc_by(|a, b| {
        (a.0, a.1)
            .cmp(&(b.0, b.1))
            .then(a.2.total_cmp(&b.2))
            .then((a.3, a.4).cmp(&(b.3, b.4)))
    });
    // Clusters in order of key then RT. Peaks of one transition at the same RT are taken together: they join the last cluster when it is within the gap of
    // their RT and holds none of their files, else they start a new one. The file index never decides where a peak goes, so the rows are the same
    // whatever the order and the names of the files.
    let mut clusters: Vec<Cluster> = Vec::new();
    for tie in all.chunk_by(|x, y| (x.0, x.1) == (y.0, y.1) && x.2 == y.2) {
        let (a, b, rt, ..) = tie[0];
        let joins = clusters.last().is_some_and(|(ky, m)| {
            *ky == (a, b)
                && !m.iter().any(|x| tie.iter().any(|peak| peak.3 == x.0))
                && m.iter()
                    .map(|&(k, i)| f64::from(files[k].rt[i]))
                    .sum::<f64>()
                    / m.len() as f64
                    - f64::from(rt)
                    >= -p.rt_gap
        });
        let from = clusters.len() - usize::from(joins);
        for &(_, _, _, k, i) in tie {
            match (from..clusters.len()).find(|&c| !clusters[c].1.iter().any(|x| x.0 == k)) {
                Some(c) => clusters[c].1.push((k, i)),
                None => clusters.push(((a, b), vec![(k, i)])),
            }
        }
    }
    let mut t = Aligned::with_capacity(nf, clusters.len());
    for (_, m) in &clusters {
        // the lowest Q1 and Q3 of the row: files that round them differently give the same row in any order
        let lowest = |of: fn(&FileFeatures, usize) -> f64| {
            m.iter()
                .map(|&(k, i)| of(files[k], i))
                .fold(f64::INFINITY, f64::min)
        };
        t.mz.push(lowest(|f, i| f.mz[i]));
        t.q3.push(lowest(|f, i| f.q3[i]));
        t.rt.push(
            m.iter()
                .map(|&(k, i)| f64::from(files[k].rt[i]))
                .sum::<f64>()
                / m.len() as f64,
        );
        for (k, &f) in files.iter().enumerate() {
            match m.iter().find(|x| x.0 == k) {
                Some(&(_, i)) => {
                    t.area.push(f.area[i]);
                    t.height.push(f.height[i]);
                    t.apex_rt.push(f.rt[i]);
                    t.width.push(f.right[i] - f.left[i]);
                    t.state.push(CELL_DETECTED);
                }
                None => {
                    t.area.push(0.0);
                    t.height.push(0.0);
                    t.apex_rt.push(f32::NAN);
                    t.width.push(f32::NAN);
                    t.state.push(CELL_ABSENT);
                }
            }
        }
    }
    t.sort_rows();
    t
}

/// The RTs of the rows of each transition, ascending.
fn rows_of(al: &Aligned) -> BTreeMap<(i64, i64), Vec<f64>> {
    let mut m: BTreeMap<(i64, i64), Vec<f64>> = BTreeMap::new();
    for r in 0..al.len() {
        m.entry((key(al.mz[r]), key(al.q3[r])))
            .or_default()
            .push(al.rt[r]);
    }
    for v in m.values_mut() {
        crate::sortc::by(v, f64::total_cmp);
    }
    m
}

/// The window `c` ± `w` cut half way to the rows before and after `rt` of the same transition: a stretch of the chromatogram belongs to one row.
fn own_window(rts: &[f64], rt: f64, c: f64, w: f64) -> (f64, f64) {
    let before = rts.iter().rev().find(|&&x| x < rt);
    let after = rts.iter().find(|&&x| x > rt);
    (
        before.map_or(c - w, |x| (c - w).max((x + rt) / 2.0)),
        after.map_or(c + w, |x| (c + w).min((x + rt) / 2.0)),
    )
}

/// The scans of `lo..hi` of the chromatogram of `s` outside the peaks that `found` already holds: no count is given to two rows.
fn free_spans(s: &Srm, found: &FileFeatures, lo: usize, hi: usize) -> Vec<(usize, usize)> {
    let mut out = vec![(lo, hi)];
    for i in 0..found.len() {
        if key(found.mz[i]) != key(s.q1) || key(found.q3[i]) != key(s.q3) {
            continue;
        }
        let (a, b) = (found.scan_lo[i] as usize, found.scan_hi[i] as usize + 1);
        let cut = |(x, y): (usize, usize)| [(x, y.min(a)), (x.max(b), y)];
        out = out.into_iter().flat_map(cut).collect();
        out.retain(|(x, y)| x < y);
    }
    out
}

/// Integrates the cells of `file` without a peak on the chromatogram of their transition, measured as `detect` measures a peak (averaged chromatogram,
/// area above the line between its feet) but with half its `snr`: what rises less is noise and the cell stays absent. `found` holds the peaks `detect`
/// gave for that file, which are never integrated twice. A cell whose RT the chromatogram does not cover is `CELL_NA` (NaN area), as in a full-scan
/// table; a transition the file does not have stays `CELL_ABSENT`. Returns the number of cells filled.
pub fn fill_file(
    al: &mut Aligned,
    file: usize,
    traces: &[Srm],
    found: &FileFeatures,
    p: &MrmParams,
) -> usize {
    let nf = al.n_files;
    let window = FillParams {
        rt_tol: p.fill_tol,
        ..FillParams::default()
    };
    let rows = rows_of(al);
    let mut filled = 0;
    for s in traces.iter().filter(|s| s.t.len() >= 3) {
        let k = (key(s.q1), key(s.q3));
        let Some(rts) = rows.get(&k) else {
            continue;
        };
        let (ys, zs, _) = smoothed(s, p);
        for row in 0..al.len() {
            let cell = row * nf + file;
            if al.state[cell] != CELL_ABSENT || (key(al.mz[row]), key(al.q3[row])) != k {
                continue;
            }
            let Some((c, w)) = expected_window(al, row, file, None, &window, &[]) else {
                continue;
            };
            if c < s.t[0] || c > s.t[s.t.len() - 1] {
                al.area[cell] = f64::NAN;
                al.state[cell] = CELL_NA;
                continue;
            }
            let (lo, hi) = own_window(rts, al.rt[row], c, w);
            let i0 = s.t.partition_point(|&r| r < lo);
            let i1 = s.t.partition_point(|&r| r <= hi).min(ys.len());
            let best = free_spans(s, found, i0, i1)
                .into_iter()
                .filter_map(|(a, b)| strongest(&zs, a, b))
                .filter(|b| b.rise >= p.snr / 2.0)
                .max_by(|a, b| a.rise.total_cmp(&b.rise).then(b.apex.cmp(&a.apex)));
            let Some(b) = best else {
                continue;
            };
            let area = area_above(&s.t, &ys, b.lo, b.hi) * 60.0;
            if area > 0.0 {
                al.area[cell] = area;
                al.height[cell] = ys[b.apex] as f32;
                al.state[cell] = CELL_FILLED;
                filled += 1;
            }
        }
    }
    filled
}

/// The recipe written in the meta of the files of an MRM series: the unit one (the masses are nominal), with the threshold of the heights.
pub fn recipe(p: &MrmParams) -> Recipe {
    Recipe::lr(0.0, 0.0, p.min_height)
}

/// The `.mzfeatf` of one MRM file written to `sink` (`name` and `sha256` of the source go in its meta; no times, so the bytes repeat).
pub fn file_to<W: WriteAt>(
    traces: &[Srm],
    name: &str,
    sha256: &str,
    p: &MrmParams,
    sink: &mut W,
) -> Result<()> {
    let o = Origin {
        inputs: vec![(name.to_string(), sha256.to_string())],
        ..Origin::default()
    };
    write_file_to(sink, &detect(traces, p), &recipe(p), &o)
}

/// The `.mzfeat` of a series written to `sink`: the tables of the files aligned by transition and RT, then the cells without a peak integrated on the
/// chromatograms of their file (`load(k)` gives the transitions of file `k`).
pub fn table_to<W: WriteAt>(
    files: &[FileFeatures],
    origin: &Origin,
    p: &MrmParams,
    mut load: impl FnMut(usize) -> Result<Vec<Srm>>,
    sink: &mut W,
) -> Result<()> {
    let refs: Vec<&FileFeatures> = files.iter().collect();
    let mut t = align(&refs, p);
    if p.fill {
        for (k, f) in files.iter().enumerate() {
            fill_file(&mut t, k, &load(k)?, f, p);
        }
    }
    write_table_to(sink, &t, &recipe(p), origin, &mut (&[][..]))
}

/// `file_to` into memory (small series and tests).
pub fn file_bytes(traces: &[Srm], name: &str, sha256: &str, p: &MrmParams) -> Vec<u8> {
    let mut v = Vec::new();
    file_to(traces, name, sha256, p, &mut v).expect("a Vec grows");
    v
}

/// `table_to` into memory (small series and tests).
pub fn table_bytes(
    files: &[FileFeatures],
    origin: &Origin,
    p: &MrmParams,
    load: impl FnMut(usize) -> Result<Vec<Srm>>,
) -> Result<Vec<u8>> {
    let mut v = Vec::new();
    table_to(files, origin, p, load, &mut v)?;
    Ok(v)
}
