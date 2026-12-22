//! Peaks that hide two ions: a trace with several maxima is cut at its valleys.
//!
//! A feature is looked at again when its trace is long (more scans than `Params::long_trace`), its shape is poor (below
//! `ResolveParams::max_shape`) or a clear valley crosses it: the trace within `window_ppm` is searched for maxima with `peakq::detect_prominence`. Two neighbouring maxima
//! are two ions when the valley between them is lower than `valley_frac` of the lower maximum (or `shallow_frac`, when the dip is clear of the noise) and their apexes are at least `min_sep` minutes
//! apart; the feature becomes one row per ion (`FLAG_RESOLVED`; area, height, edges and quality come from the trace of the piece). Maxima
//! that are not separated stay one feature; `mark_mixtures` sets `FLAG_MIXTURE` on it when the MS2 spectra before and after the deepest valley
//! differ (cosine of the square-rooted spectra binned at `bin` m/z below `mix_cosine`). Runs after `quality::assess` and before the
//! isotope groups and the MS2 links, which refer to the rows of the new table.

use crate::sortc;
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::peakq::{detect_prominence, ProminenceParams};

use crate::ms2::Ms2Links;
use crate::quality::{around_apex, assess_with, fill_row, QParams, RowQ, AREA_HALF_WINDOW};
use crate::table::{FileFeatures, FLAG_MIXTURE, FLAG_RESOLVED};
use crate::trace::Params;
use crate::trace_base::filled;

#[derive(Debug, Clone)]
pub struct ResolveParams {
    pub window_ppm: f64,
    pub pad: usize,
    /// Features with a shape correlation below this are searched for several maxima (long traces and traces with a deep valley always).
    pub max_shape: f64,
    /// The valley must be lower than this fraction of the lower of the two maxima.
    pub valley_frac: f64,
    /// ... or lower than this fraction, when the dip is at least `dip_snr` times the scatter of the points around it. Not on a long trace: a
    /// background ion undulates this much.
    pub shallow_frac: f64,
    pub dip_snr: f64,
    /// Minimum distance between the apexes of two ions, minutes.
    pub min_sep: f64,
    pub prom: ProminenceParams,
    /// Width of the m/z bins of the MS2 comparison.
    pub bin: f64,
    pub mix_cosine: f64,
}

impl Default for ResolveParams {
    fn default() -> Self {
        ResolveParams {
            window_ppm: 6.0,
            pad: 15,
            max_shape: 0.9,
            valley_frac: 0.5,
            shallow_frac: 0.8,
            dip_snr: 5.0,
            min_sep: 0.04,
            prom: ProminenceParams::default(),
            bin: 0.05,
            mix_cosine: 0.7,
        }
    }
}

/// A feature with several maxima that were not separated: its deepest valley, minutes.
#[derive(Debug, Clone, PartialEq)]
pub struct Multi {
    pub row: usize,
    pub valley_rt: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Resolved {
    /// Features that were cut and the rows they became.
    pub split: usize,
    pub pieces: usize,
    pub multi: Vec<Multi>,
}

/// Cheap necessary condition of a split, on the trace between the edges of a feature smoothed with three points: a point lower than 0.9 times
/// the lower of the highest points on both sides, the lower of which is at least a twentieth of the highest of the trace. A trace of good
/// shape asks for a real valley (`depth`) and takes a lower maximum (`least`): a small isomer beside a large one hardly changes the shape.
fn may_split(y: &[f64], depth: f64, least: f64) -> Result<bool> {
    let n = y.len();
    if n < 7 {
        return Ok(false);
    }
    let sm: Vec<f64> = (0..n)
        .map(|i| (y[i.saturating_sub(1)] + y[i] + y[(i + 1).min(n - 1)]) / 3.0)
        .collect();
    let top = sm.iter().fold(0.0f64, |m, &v| m.max(v));
    let mut right = filled(n, 0.0f64)?;
    for i in (0..n).rev() {
        right[i] = sm[i].max(if i + 1 < n { right[i + 1] } else { 0.0 });
    }
    let mut left = 0.0f64;
    for i in 0..n {
        left = left.max(sm[i]);
        let lower = left.min(right[i]);
        if lower >= least * top && sm[i] < depth * lower {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether the dip `v` between the maxima `x` and `z` stands out of the scatter of the points (around the line of their neighbours) of the two
/// peaks, so that a ripple on the top of one peak is not a valley. The three levels are means of three points.
fn clear_dip(y: &[f64], (x, v, z): (usize, usize, usize), snr: f64) -> bool {
    let n = y.len();
    let mean = |i: usize| {
        let (a, b) = (i.saturating_sub(1), (i + 2).min(n));
        y[a..b].iter().sum::<f64>() / (b - a) as f64
    };
    let half = (z - x).max(4);
    let (a, b) = (
        x.saturating_sub(half).max(2),
        (z + half).min(n - 1).min(n.saturating_sub(3)),
    );
    // the residue of the smoothing by a parabola of five points: free of the slope and the curvature of a peak
    let res = |i: usize| {
        (y[i - 2] - 4.0 * y[i - 1] + 6.0 * y[i] - 4.0 * y[i + 1] + y[i + 2]) / 70f64.sqrt()
    };
    if a > b {
        return false;
    }
    let ss: f64 = (a..=b).map(|i| res(i).powi(2)).sum();
    let noise = (ss / (b - a + 1) as f64).sqrt();
    mean(x).min(mean(z)) - mean(v) >= snr * noise
}

/// Pieces and unseparated maxima found while the traces go by.
#[derive(Default)]
struct Found {
    pieces: Vec<(usize, FileFeatures)>,
    multi: Vec<(usize, usize)>,
}

/// Look at row `i` (finished, with its trace `y` from scan `w0`): if it hides several ions, the pieces or the deepest valley go to `out`.
#[allow(clippy::too_many_arguments)]
fn look(
    f: &FileFeatures,
    i: usize,
    shape: f32,
    rt: &[f64],
    y: &[f64],
    w0: usize,
    p: &Params,
    q: &QParams,
    rp: &ResolveParams,
    out: &mut Found,
) -> Result<()> {
    let (slo, shi) = (
        f.scan_lo[i] as usize,
        (f.scan_hi[i] as usize).min(rt.len() - 1),
    );
    if f.npts[i] < 2 * p.min_points as u16 {
        return Ok(());
    }
    let long = f.scan_hi[i] - f.scan_lo[i] + 1 > p.long_trace;
    let shallow = if long {
        rp.valley_frac
    } else {
        rp.shallow_frac
    };
    let (depth, least) = if long || (shape as f64) < rp.max_shape {
        (0.9, 0.05)
    } else {
        (shallow, rp.prom.rel_prominence)
    };
    if !may_split(&y[slo - w0..=shi - w0], depth, least)? {
        return Ok(());
    }
    let w1 = w0 + y.len() - 1;
    let mut prom = rp.prom;
    prom.min_scans = p.min_points as usize;
    let mut peaks: Vec<_> = detect_prominence(&rt[w0..=w1], y, prom)
        .into_iter()
        .filter(|pk| pk.apex_i + w0 >= slo && pk.apex_i + w0 <= shi)
        .collect();
    if peaks.len() < 2 {
        return Ok(());
    }
    sortc::any_by_key(&mut peaks, |pk| pk.apex_i);
    // consecutive maxima: separated by a valley or part of the same feature
    let mut cuts: Vec<usize> = Vec::new();
    let mut deepest: Option<(f64, usize)> = None;
    for w in peaks.windows(2) {
        let (x, z) = (w[0].apex_i, w[1].apex_i);
        let mut v = x;
        for t in x..=z {
            if y[t] < y[v] {
                v = t;
            }
        }
        let ratio = y[v] / y[x].min(y[z]).max(1e-300);
        let deep =
            ratio < rp.valley_frac || (ratio < shallow && clear_dip(y, (x, v, z), rp.dip_snr));
        if deep && rt[w0 + z] - rt[w0 + x] >= rp.min_sep {
            cuts.push(v);
        } else if deepest.is_none_or(|d| ratio < d.0) {
            deepest = Some((ratio, v));
        }
    }
    if cuts.is_empty() {
        if let Some((_, v)) = deepest {
            out.multi.push((i, w0 + v));
        }
        return Ok(());
    }
    let mut bounds = vec![slo - w0];
    bounds.extend(cuts.iter().copied());
    bounds.push(shi - w0);
    for g in 0..bounds.len() - 1 {
        out.pieces
            .push((i, piece(f, i, rt, y, w0, (bounds[g], bounds[g + 1]), p, q)));
    }
    Ok(())
}

/// The piece of row `i` between the positions `lo..=hi` of its trace `y` (scans `w0..`): the row with its own apex, edges, area and quality.
#[allow(clippy::too_many_arguments)]
fn piece(
    f: &FileFeatures,
    i: usize,
    rt: &[f64],
    y: &[f64],
    w0: usize,
    (lo, hi): (usize, usize),
    p: &Params,
    q: &QParams,
) -> FileFeatures {
    let w1 = w0 + y.len() - 1;
    let mut k2 = lo;
    for t in lo..=hi {
        if y[t] > y[k2] {
            k2 = t;
        }
    }
    let mut tmp = FileFeatures {
        dt: f.dt,
        ..Default::default()
    };
    tmp.push_row(f, i);
    tmp.scan_lo[0] = (w0 + lo) as u32;
    tmp.scan_hi[0] = (w0 + hi) as u32;
    tmp.apex[0] = (w0 + k2) as u32;
    tmp.rt[0] = rt[w0 + k2] as f32;
    tmp.left[0] = rt[w0 + lo] as f32;
    tmp.right[0] = rt[w0 + hi] as f32;
    tmp.height[0] = y[k2] as f32;
    tmp.area[0] = y[lo..=hi].iter().sum::<f64>() * f.dt;
    tmp.npts[0] = y[lo..=hi]
        .iter()
        .filter(|&&v| v > 0.0)
        .count()
        .min(u16::MAX as usize) as u16;
    tmp.flags[0] |= FLAG_RESOLVED;
    let (wa, wb) = around_apex(rt, w0 + k2, AREA_HALF_WINDOW);
    fill_row(&mut tmp, 0, rt, y, (w0, wa.max(w0), wb.min(w1)), p.floor, q);
    tmp
}

/// `quality::assess` and, in the same walk through the peak table, the cut of the features with several separated maxima. Rows keep the
/// order by m/z (the pieces of one ion are consecutive, by time). Run before the isotope groups and the MS2 links.
pub fn assess_and_resolve<R: ReadAt>(
    index: &mut Index<R>,
    f: &mut FileFeatures,
    p: &Params,
    q: &QParams,
    rp: &ResolveParams,
) -> Result<Resolved> {
    let found = assess_with(
        index,
        f,
        p,
        q,
        |f, i, rq: &RowQ, rt, y, w0, out: &mut Found| {
            look(f, i, rq.shape, rt, y, w0, p, q, rp, out)
        },
        |all, part| {
            all.pieces.extend(part.pieces);
            all.multi.extend(part.multi);
        },
    )?;
    let mut out = Resolved::default();
    let Some(si) = index.section_of(1, p.polarity) else {
        return Ok(out);
    };
    if found.pieces.is_empty() && found.multi.is_empty() {
        return Ok(out);
    }
    let rt: Vec<f64> = index.arrays(si)?.rt.clone();
    let (mut pieces, mut multi) = (found.pieces, found.multi);
    sortc::any_by_key(&mut pieces, |x| x.0);
    sortc::ord(&mut multi);
    let mut g = FileFeatures {
        dt: f.dt,
        ..Default::default()
    };
    let (mut pi, mut mi) = (0, 0);
    for i in 0..f.len() {
        if pi < pieces.len() && pieces[pi].0 == i {
            out.split += 1;
            while pi < pieces.len() && pieces[pi].0 == i {
                g.push_row(&pieces[pi].1, 0);
                out.pieces += 1;
                pi += 1;
            }
            continue;
        }
        if mi < multi.len() && multi[mi].0 == i {
            out.multi.push(Multi {
                row: g.len(),
                valley_rt: rt[multi[mi].1],
            });
            mi += 1;
        }
        g.push_row(f, i);
    }
    *f = g;
    Ok(out)
}

/// Square-rooted spectra, binned at `bin` m/z, of the MS2 scans `want` (global scan numbers) from one pass over the MS2 section.
fn spectra<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    want: &[u32],
    bin: f64,
) -> Result<Vec<Vec<(i64, f64)>>> {
    let ids = index.arrays(si)?.scan_ids.clone();
    let mut slot = vec![u32::MAX; ids.len()];
    for (k, &g) in ids.iter().enumerate() {
        if let Ok(j) = want.binary_search(&(g.max(0) as u32))
            && g >= 0
        {
            slot[k] = j as u32;
        }
    }
    let mut raw: Vec<Vec<(i64, f64)>> = vec![Vec::new(); want.len()];
    let n = index.sections[si].n_peaks;
    index.each_peak(si, 0, n, |pos, mz, it| {
        if let Some(&j) = slot.get(pos)
            && j != u32::MAX
        {
            raw[j as usize].push(((mz / bin).floor() as i64, it));
        }
    })?;
    Ok(raw
        .into_iter()
        .map(|mut v| {
            sortc::by_key(&mut v, |x| x.0);
            let mut out: Vec<(i64, f64)> = Vec::new();
            for (k, w) in v {
                match out.last_mut() {
                    Some(l) if l.0 == k => l.1 += w,
                    _ => out.push((k, w)),
                }
            }
            for o in &mut out {
                o.1 = libm::sqrt(o.1);
            }
            out
        })
        .collect())
}

/// Binned spectrum: (bin, weight) ascending by bin.
type Spec = Vec<(i64, f64)>;

fn add_into(acc: &mut Vec<(i64, f64)>, s: &[(i64, f64)]) {
    let mut m: Vec<(i64, f64)> = Vec::with_capacity(acc.len() + s.len());
    let (mut x, mut y) = (0, 0);
    while x < acc.len() || y < s.len() {
        if y >= s.len() || (x < acc.len() && acc[x].0 < s[y].0) {
            m.push(acc[x]);
            x += 1;
        } else if x >= acc.len() || s[y].0 < acc[x].0 {
            m.push(s[y]);
            y += 1;
        } else {
            m.push((acc[x].0, acc[x].1 + s[y].1));
            x += 1;
            y += 1;
        }
    }
    *acc = m;
}

fn cosine(a: &[(i64, f64)], b: &[(i64, f64)]) -> f64 {
    let (mut dot, mut na, mut nb) = (0.0, 0.0, 0.0);
    let (mut x, mut y) = (0, 0);
    while x < a.len() && y < b.len() {
        if a[x].0 < b[y].0 {
            x += 1;
        } else if a[x].0 > b[y].0 {
            y += 1;
        } else {
            dot += a[x].1 * b[y].1;
            x += 1;
            y += 1;
        }
    }
    for v in a {
        na += v.1 * v.1;
    }
    for v in b {
        nb += v.1 * v.1;
    }
    if na <= 0.0 || nb <= 0.0 {
        0.0
    } else {
        dot / libm::sqrt(na * nb)
    }
}

/// `FLAG_MIXTURE` on the unseparated features whose MS2 spectra change across the deepest valley (they need an MS2 scan on each side).
/// Returns how many were marked.
pub fn mark_mixtures<R: ReadAt>(
    index: &mut Index<R>,
    f: &mut FileFeatures,
    links: &Ms2Links,
    multi: &[Multi],
    p: &Params,
    rp: &ResolveParams,
) -> Result<usize> {
    let Some(s2) = index.section_of(2, p.polarity) else {
        return Ok(0);
    };
    let mut want: Vec<u32> = multi
        .iter()
        .flat_map(|m| links.of(m.row).0.iter().copied())
        .collect();
    sortc::ord(&mut want);
    want.dedup();
    let sp = spectra(index, s2, &want, rp.bin)?;
    let mut marked = 0;
    for m in multi {
        let (scans, _) = links.of(m.row);
        let (mut left, mut right) = (Spec::new(), Spec::new());
        let (mut nl, mut nr) = (0, 0);
        for &g in scans {
            let sp = &sp[want.binary_search(&g).unwrap_or(0)];
            if index.scans[g as usize].rt < m.valley_rt {
                add_into(&mut left, sp);
                nl += 1;
            } else {
                add_into(&mut right, sp);
                nr += 1;
            }
        }
        if nl > 0 && nr > 0 && cosine(&left, &right) < rp.mix_cosine {
            f.flags[m.row] |= FLAG_MIXTURE;
            marked += 1;
        }
    }
    Ok(marked)
}

#[cfg(test)]
mod tests;
