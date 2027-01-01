//! The XIC half window of a high-resolution level without one given: ±5 ppm on centroids; on a profile the width of its own peaks (their median FWHM),
//! because 5 ppm cuts the top off a time-of-flight peak and keeps a quarter of the ion (#10561).

use std::collections::HashMap;

use crate::error::Result;
use crate::idxread::{Index, ReadAt};

/// Half window on centroids, and the least one of a profile.
pub const CENTROID_PPM: f64 = 5.0;
/// Widest window the measure can give.
const MAX_PPM: f64 = 100.0;
/// Peaks of the table read for the measure: a slice around the middle m/z of the section, every scan of it.
const SLICE: u64 = 400_000;
/// Tallest maxima of the slice measured, and the fewest that make a measure.
const TAKEN: usize = 60;
const FEWEST: usize = 5;

/// The points of each scan of the slice, in m/z order.
type Scans = HashMap<usize, Vec<(f64, f64)>>;

/// The half window in ppm of a level read without one given; `None` at unit resolution, where the window is in Da.
pub fn file_ppm<R: ReadAt>(idx: &mut Index<R>, level: u8) -> Result<Option<f64>> {
    let (survey, product) = crate::iteminfo::levels_hr(&idx.scans);
    if !(if level > 1 { product } else { survey }) {
        return Ok(None);
    }
    Ok(Some(profile_half_ppm(idx, level)?.unwrap_or(CENTROID_PPM)))
}

/// The half window in ppm for the scans of `level`; `None`: no profile there, or no peak that can be measured (the caller keeps 5 ppm).
pub fn profile_half_ppm<R: ReadAt>(idx: &mut Index<R>, level: u8) -> Result<Option<f64>> {
    if !idx
        .scans
        .iter()
        .filter(|s| s.level == level)
        .take(50)
        .any(|s| s.profile)
    {
        return Ok(None);
    }
    let Some(si) = idx.section_of(level, None) else {
        return Ok(None);
    };
    let n = idx.sections[si].n_peaks;
    let from = (n / 2).saturating_sub(SLICE / 2);
    let mut scans: Scans = HashMap::new();
    idx.each_peak(si, from, (from + SLICE).min(n), |pos, mz, y| {
        scans.entry(pos).or_default().push((mz, y));
    })?;
    Ok(half_of(&scans))
}

/// Median full width at half maximum of the tallest maxima, ppm, as a half window.
fn half_of(scans: &Scans) -> Option<f64> {
    let mut tops: Vec<(f64, usize, usize)> = Vec::new();
    for (&pos, v) in scans {
        for i in 1..v.len().saturating_sub(1) {
            if v[i].1 > 0.0 && v[i].1 > v[i - 1].1 && v[i].1 >= v[i + 1].1 {
                tops.push((v[i].1, pos, i));
            }
        }
    }
    // the same peaks whatever the order of the map
    crate::sortc::by(&mut tops, |a, b| {
        b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2))
    });
    let mut widths: Vec<f64> = tops
        .iter()
        .filter_map(|&(_, pos, i)| fwhm_ppm(&scans[&pos], i))
        .take(TAKEN)
        .collect();
    if widths.len() < FEWEST {
        return None;
    }
    crate::sortc::by(&mut widths, |a, b| a.total_cmp(b));
    Some(widths[widths.len() / 2].ceil().clamp(CENTROID_PPM, MAX_PPM))
}

/// Width at half height of the maximum at `i`. `None`: a side does not come down inside the slice, or the peak is a lone point.
fn fwhm_ppm(v: &[(f64, f64)], i: usize) -> Option<f64> {
    let (mz, top) = v[i];
    let half = top / 2.0;
    // the spacing of the points at the apex: a longer jump is where a zero-suppressed profile left the zeros out
    let step = (v[i + 1].0 - v[i - 1].0) / 2.0;
    let side = |dir: isize| -> Option<f64> {
        let mut k = i as isize;
        loop {
            let (m0, y0) = v[k as usize];
            let next = k + dir;
            if next < 0 || next as usize >= v.len() {
                return None;
            }
            let (m1, y1) = v[next as usize];
            if (m1 - m0).abs() > 3.0 * step {
                return Some(m0 + dir as f64 * step / 2.0);
            }
            if y1 <= half {
                return Some(m0 + (m1 - m0) * (y0 - half) / (y0 - y1));
            }
            k = next;
        }
    };
    let (lo, hi) = (side(-1)?, side(1)?);
    let lone = v[i - 1].1 <= 0.0 && v[i + 1].1 <= 0.0;
    (!lone && mz > 0.0 && hi > lo).then(|| (hi - lo) / mz * 1e6)
}

#[cfg(test)]
#[path = "peakwidth_tests.rs"]
mod tests;
