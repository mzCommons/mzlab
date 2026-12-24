//! The peaks of the DAD trace with the wavelength of their maximum (`dad peaks`): the total-wavelength trace (or a band of wavelengths) is searched with the
//! same peak finder as the MRM traces, and each peak gets the UV spectrum of its apex, read against the two rows at its edges, so the lambda-max is the
//! analyte's and not the solvent's. The slow drift of the trace (the eluent of a gradient absorbs more and more) is taken off before the search. The MS side (ions at the delay-corrected time) is in `pdapeaks.rs`.

use super::dad::DadData;
use super::dad_uv::window_cols;
use crate::baseline::integrate;
use crate::peak1d::{peaks_counted, smooth, Found, SnrBasis};

/// What is searched: the band of wavelengths of the trace (none: the total trace), at most `max` peaks, with S/N of at least `snr_min`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakOpts {
    pub nm: Option<(f64, f64)>,
    pub max: usize,
    pub snr_min: f64,
}

impl Default for PeakOpts {
    fn default() -> Self {
        Self {
            nm: None,
            max: 20,
            snr_min: 3.0,
        }
    }
}

/// Points a peak must span and the smoothing of the search: the values of the `peak` commands.
const SMOOTH: usize = 3;
const MIN_POINTS: usize = 5;
/// Half-width in minutes of the window that follows the drift: a rise that lasts longer than the whole window is baseline, a peak is narrower.
const DRIFT_HALF_MIN: f64 = 1.0;

/// One UV peak: where and how big (`rt_min`, `height` in mAU of the trace), its extent, and the wavelength of the maximum of its spectrum.
#[derive(Debug, Clone, PartialEq)]
pub struct UvPeak {
    pub rt_min: f64,
    pub height: f64,
    pub area: f64,
    pub snr: f64,
    pub left: f64,
    pub right: f64,
    pub lambda_max_nm: f64,
    /// Absorbance at the lambda-max, in mAU, after the edge rows are taken off.
    pub abs_max: f64,
}

/// The trace the peaks are searched on: the total trace of the file (a mean over the channels when the file keeps none) or the mean of the band.
fn trace(d: &DadData, nm: Option<(f64, f64)>) -> Vec<f64> {
    let cols = nm.and_then(|(a, b)| window_cols(d, a.min(b), a.max(b)));
    if cols.is_none() && d.twc_mau.len() == d.points() && d.twc_mau.iter().any(|v| *v != 0.0) {
        return d.twc_mau.clone();
    }
    let all: Vec<usize> = (0..d.channels()).collect();
    let cols = cols.unwrap_or(all);
    (0..d.points())
        .map(|i| {
            let row = d.spectrum_at(i).unwrap_or_default();
            let n = cols.len().max(1) as f64;
            cols.iter()
                .filter_map(|&j| row.get(j))
                .map(|&v| f64::from(v))
                .sum::<f64>()
                / n
        })
        .collect()
}

/// `f` over the points within `half` minutes of each point.
fn rolling(t: &[f64], y: &[f64], half: f64, f: fn(f64, f64) -> f64) -> Vec<f64> {
    let (mut a, mut b) = (0, 0);
    t.iter()
        .zip(y)
        .map(|(&x, &v)| {
            while t.get(a).is_some_and(|&s| s < x - half) {
                a += 1;
            }
            while t.get(b).is_some_and(|&s| s <= x + half) {
                b += 1;
            }
            y.get(a..b).map_or(v, |w| w.iter().copied().fold(v, f))
        })
        .collect()
}

/// The trace without its drift: the rolling minimum and then the rolling maximum of it (a morphological opening) follow a ramp or a step of the
/// eluent and pass under every peak narrower than the window. Without this the ramp of a gradient is the highest "peak" of the run.
fn without_drift(t: &[f64], y: &[f64]) -> Vec<f64> {
    let low = rolling(t, y, DRIFT_HALF_MIN, f64::min);
    let base = rolling(t, &low, DRIFT_HALF_MIN, f64::max);
    y.iter().zip(&base).map(|(v, b)| v - b).collect()
}

/// The line that touches `y` from below on both sides of the point `at` (the segment of the lower convex hull over it), as (value at `at`, slope).
fn chord_under(t: &[f64], y: &[f64], at: usize) -> Option<(f64, f64)> {
    let mut hull: Vec<(f64, f64)> = Vec::new();
    for (&x, &v) in t.iter().zip(y) {
        while let [.., (x0, v0), (x1, v1)] = hull[..] {
            if (v1 - v0) * (x - x0) < (v - v0) * (x1 - x0) {
                break;
            }
            hull.pop();
        }
        hull.push((x, v));
    }
    let x = *t.get(at)?;
    hull.windows(2).find_map(|w| match *w {
        [(x0, v0), (x1, v1)] if x0 <= x && x <= x1 && x1 > x0 => {
            let slope = (v1 - v0) / (x1 - x0);
            Some((v0 + slope * (x - x0), slope))
        }
        _ => None,
    })
}

/// The peak `f` measured on the trace `y` itself: on a ramp the opening follows the peak a little, so its edges come out short and its area low.
/// The slope is read within one peak width on each side, never past `lo..hi` (the apexes of the neighbours).
fn on_its_slope(t: &[f64], y: &[f64], f: &Found, (lo, hi): (f64, f64)) -> Option<Found> {
    let w = f.right - f.left;
    let a = t.partition_point(|&x| x < (f.left - w).max(lo));
    let b = t.partition_point(|&x| x <= (f.right + w).min(hi));
    let (t, y) = (t.get(a..b)?, y.get(a..b)?);
    let at = t.partition_point(|&x| x < f.apex_rt);
    let x = *t.get(at)?;
    let (v, slope) = chord_under(t, y, at)?;
    let level: Vec<f64> = t
        .iter()
        .zip(y)
        .map(|(s, u)| u - v - slope * (s - x))
        .collect();
    let ys = smooth(&level, SMOOTH);
    let height = *ys.get(at)?;
    let noise = f.height / f.snr;
    let thr = (0.01 * height).max(noise);
    // down each side until the trace is at the foot or, in its lower half, goes up again
    let falls = |from: usize, to: usize| match (ys.get(from), ys.get(to)) {
        (Some(&u), Some(&v)) => v > thr && (v <= u * 1.05 + noise || u > 0.5 * height),
        _ => false,
    };
    let (mut l, mut r) = (at, at);
    while l > 0 && falls(l, l - 1) {
        l -= 1;
    }
    while falls(r, r + 1) {
        r += 1;
    }
    let (t0, v0, t1, v1) = (*t.get(l)?, *level.get(l)?, *t.get(r)?, *level.get(r)?);
    let line = |s: f64| v0 + (v1 - v0) * (s - t0) / (t1 - t0).max(1e-9);
    Some(Found {
        height,
        area: integrate(t, &level, l, r, line).area * 60.0,
        snr: height / noise,
        left: t0,
        right: t1,
        ..*f
    })
}

/// The row nearest to `t`.
fn row_at(d: &DadData, t: f64) -> usize {
    d.time_min
        .partition_point(|&x| x < t)
        .min(d.points().saturating_sub(1))
}

/// The apex spectrum minus the mean of the rows at the two edges of the peak: `(lambda_max, absorbance there)`; `None` for an empty matrix.
fn lambda_max(d: &DadData, f: &Found) -> Option<(f64, f64)> {
    let (apex, l, r) = (row_at(d, f.apex_rt), row_at(d, f.left), row_at(d, f.right));
    let (a, bl, br) = (d.spectrum_at(apex)?, d.spectrum_at(l)?, d.spectrum_at(r)?);
    let diff = |j: usize| {
        let v = |s: &[f32]| s.get(j).map_or(0.0, |x| f64::from(*x));
        v(a) - (v(bl) + v(br)) / 2.0
    };
    (0..d.channels())
        .map(|j| (j, diff(j)))
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .and_then(|(j, v)| Some((*d.wavelengths_nm.get(j)?, v)))
}

/// The UV peaks of `d`, in the order of their retention time; `None` for a matrix with no rows or no channels. A trace with no peak is an empty list.
pub fn uv_peaks(d: &DadData, o: &PeakOpts) -> Option<Vec<UvPeak>> {
    uv_peaks_counted(d, o).map(|r| r.0)
}

/// `uv_peaks` and the number of one-point spikes the search skipped (S/N high enough, too few points across: `peak1d::peaks_counted`).
pub fn uv_peaks_counted(d: &DadData, o: &PeakOpts) -> Option<(Vec<UvPeak>, usize)> {
    if d.points() < 3 || d.channels() == 0 {
        return None;
    }
    let raw = trace(d, o.nm);
    let y = without_drift(&d.time_min, &raw);
    let (mut found, spikes) = peaks_counted(
        &d.time_min,
        &y,
        SMOOTH,
        MIN_POINTS,
        o.snr_min,
        o.max,
        SnrBasis::Raw,
    );
    crate::sortc::slice_by(&mut found, |a, b| a.apex_rt.total_cmp(&b.apex_rt));
    let apex = |i: usize, end: f64| found.get(i).map_or(end, |f| f.apex_rt);
    let found: Vec<Found> = (found.iter().enumerate())
        .map(|(i, f)| {
            let room = (
                apex(i.wrapping_sub(1), f64::NEG_INFINITY),
                apex(i + 1, f64::INFINITY),
            );
            on_its_slope(&d.time_min, &raw, f, room).unwrap_or(*f)
        })
        .collect();
    Some((
        found
            .iter()
            .filter_map(|f| {
                let (nm, abs) = lambda_max(d, f)?;
                Some(UvPeak {
                    rt_min: f.apex_rt,
                    height: f.height,
                    area: f.area,
                    snr: f.snr,
                    left: f.left,
                    right: f.right,
                    lambda_max_nm: nm,
                    abs_max: abs,
                })
            })
            .collect(),
        spikes,
    ))
}

#[cfg(test)]
#[path = "dad_peaks_tests.rs"]
mod tests;
