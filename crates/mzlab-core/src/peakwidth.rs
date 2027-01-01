//! The XIC half window of a high-resolution level without one given, measured on the file: on a profile the width of its own peaks (their median
//! FWHM), on centroids the scatter of their m/z between scans (`peakscatter`). 5 ppm cuts a time-of-flight ion and keeps part of it (#10561).

use std::collections::HashMap;

use crate::error::Result;
use crate::idxread::{Index, ReadAt};

#[path = "peakscatter.rs"]
mod scatter;

/// The least half window, and the one of an Orbitrap or FT-ICR on centroids.
pub const CENTROID_PPM: f64 = 5.0;
/// The half window of a time-of-flight level that cannot be measured (too few scans or peaks).
pub const TOF_PPM: f64 = 20.0;
/// Widest window the measure can give.
const MAX_PPM: f64 = 100.0;
/// The measure reads small slices of the peak table (which is in m/z order): some at fixed shares of it, some around the m/z of the strongest scans.
const SLICES: u64 = 8;
const SLICE: u64 = 50_000;
const IONS: usize = 24;
const ION_DA: f64 = 0.3;
/// Of a slice: maxima tried, from the tallest, and measured at most.
const TRIED: usize = 2000;
const TAKEN: usize = 12;
/// Fewest measured peaks that make a slice count.
const FEWEST: usize = 3;
/// A profile samples a peak more finely than this; a longer step is a centroid, a spike or a hole.
const STEP_PPM: f64 = 40.0;

/// The points of each scan of a slice, in m/z order.
type Scans = HashMap<usize, Vec<(f64, f64)>>;

/// The half window in ppm of a level read without one given; `None` at unit resolution, where the window is in Da.
pub fn file_ppm<R: ReadAt>(idx: &mut Index<R>, level: u8) -> Result<Option<f64>> {
    let (survey, product) = crate::iteminfo::levels_hr(&idx.scans);
    if !(if level > 1 { product } else { survey }) {
        return Ok(None);
    }
    Ok(Some(measured_half_ppm(idx, level)?.unwrap_or(CENTROID_PPM)))
}

/// Whether the scans of `level` include profile ones.
pub fn has_profile<R: ReadAt>(idx: &mut Index<R>, level: u8) -> Result<bool> {
    let Some(si) = idx.section_of(level, None) else {
        return Ok(false);
    };
    let (arrays, scans) = idx.arrays_scans(si)?;
    Ok((arrays.scan_ids.iter()).any(|&id| scans.get(id as usize).is_some_and(|s| s.profile)))
}

/// The half window in ppm measured on the scans of `level`; `None`: nothing to change, the caller keeps 5 ppm. A level with profile scans is
/// measured on their peaks; a centroid one on the scatter of its ions, except an Orbitrap or FT-ICR, which stays at 5 ppm.
pub fn measured_half_ppm<R: ReadAt>(idx: &mut Index<R>, level: u8) -> Result<Option<f64>> {
    let Some(si) = idx.section_of(level, None) else {
        return Ok(None);
    };
    let an = crate::iteminfo::group_an(&idx.scans, level == 1);
    let tof = (an == "TOFMS").then_some(TOF_PPM);
    // a file can mix profile and centroid scans, anywhere in the run: each measure reads its own kind
    let (arrays, scans) = idx.arrays_scans(si)?;
    let of = |id: &i64| scans.get(*id as usize);
    let profile: Vec<bool> = arrays
        .scan_ids
        .iter()
        .map(|id| of(id).is_some_and(|s| s.profile))
        .collect();
    if profile.contains(&true) {
        return Ok(profile_half_ppm(idx, si, &profile)?.or(tof));
    }
    if an == "FTMS" {
        return Ok(None);
    }
    // the scans of the polarity of the first one, in their order
    let pol = arrays.scan_ids.first().and_then(of).map(|s| s.polarity);
    let mut k = 0;
    let rank: Vec<Option<usize>> = arrays
        .scan_ids
        .iter()
        .map(|id| {
            (of(id).map(|s| s.polarity) == pol).then(|| {
                k += 1;
                k - 1
            })
        })
        .collect();
    let keep: Vec<bool> = rank.iter().map(Option::is_some).collect();
    let ranges = ranges(idx, si, &keep)?;
    Ok(scatter::half_ppm(idx, si, &ranges, &rank)?.or(tof))
}

/// The width of the peaks of the profile scans of section `si`; `None`: no peak that can be measured.
fn profile_half_ppm<R: ReadAt>(
    idx: &mut Index<R>,
    si: usize,
    profile: &[bool],
) -> Result<Option<f64>> {
    let ranges = ranges(idx, si, profile)?;
    let mut widths = Vec::with_capacity(ranges.len());
    for (a, b) in ranges {
        let mut scans: Scans = HashMap::new();
        idx.each_peak(si, a, b, |pos, mz, y| {
            if profile.get(pos) == Some(&true) {
                scans.entry(pos).or_default().push((mz, y));
            }
        })?;
        widths.extend(slice_width(&scans));
    }
    Ok((!widths.is_empty()).then(|| typical(&mut widths).ceil().clamp(CENTROID_PPM, MAX_PPM)))
}

/// The slices of the peak table of section `si` that a measure reads, from the positions `keep`.
fn ranges<R: ReadAt>(idx: &mut Index<R>, si: usize, keep: &[bool]) -> Result<Vec<(u64, u64)>> {
    let n = idx.sections[si].n_peaks;
    let mut ranges: Vec<(u64, u64)> = (0..SLICES)
        .map(|k| (n / (2 * SLICES) * (2 * k + 1)).saturating_sub(SLICE / 2))
        .map(|a| (a, (a + SLICE).min(n)))
        .collect();
    for mz in strongest(idx, si, keep)? {
        let a = idx.search(si, mz - ION_DA, false)?;
        let b = idx.search(si, mz + ION_DA, true)?;
        ranges.push((a, b.min(a + SLICE)));
    }
    Ok(ranges)
}

/// The median of the slices, capped at twice their lower quartile: two ions merged into one broad peak measure too wide, and the narrowest
/// clean peaks are what the instrument resolves.
fn typical(widths: &mut [f64]) -> f64 {
    let m = median(widths);
    m.min(2.0 * widths[widths.len() / 4])
}

/// The base-peak m/z of the scans with the tallest base peaks, 1.5 Da apart.
fn strongest<R: ReadAt>(idx: &mut Index<R>, si: usize, profile: &[bool]) -> Result<Vec<f64>> {
    let a = idx.arrays(si)?;
    let mut tops: Vec<(f64, f64)> = a
        .bp_inten
        .iter()
        .copied()
        .zip(a.bp_mz.iter().copied())
        .zip(profile)
        .filter_map(|(top, &p)| p.then_some(top))
        .collect();
    crate::sortc::by(&mut tops, |a, b| {
        b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1))
    });
    let mut out: Vec<f64> = Vec::new();
    for (y, mz) in tops {
        if y > 0.0 && out.iter().all(|x| (x - mz).abs() > 1.5) {
            out.push(mz);
            if out.len() == IONS {
                break;
            }
        }
    }
    Ok(out)
}

fn median(v: &mut [f64]) -> f64 {
    crate::sortc::by(v, |a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// Median full width at half maximum of the tallest clean peaks of a slice, ppm.
fn slice_width(scans: &Scans) -> Option<f64> {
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
        .take(TRIED)
        .filter_map(|&(_, pos, i)| fwhm_ppm(&scans[&pos], i))
        .take(TAKEN)
        .collect();
    (widths.len() >= FEWEST).then(|| median(&mut widths))
}

/// Width at half height of the maximum at `i`. `None` when the peak is not clean: fewer than three points above half height, another maximum
/// before half height is reached, or points too far apart or unevenly spaced (centroids, lone spikes, holes).
fn fwhm_ppm(v: &[(f64, f64)], i: usize) -> Option<f64> {
    let (mz, top) = v[i];
    let half = top / 2.0;
    let (mut least, mut most, mut above) = (f64::MAX, 0.0_f64, 1);
    let mut side = |dir: isize| -> Option<f64> {
        let mut k = i as isize;
        loop {
            let (m0, y0) = v[k as usize];
            let next = k + dir;
            let &(m1, y1) = v.get(usize::try_from(next).ok()?)?;
            least = least.min((m1 - m0).abs());
            most = most.max((m1 - m0).abs());
            if y1 <= half {
                return Some(m0 + (m1 - m0) * (y0 - half) / (y0 - y1));
            }
            if y1 > y0 {
                return None;
            }
            above += 1;
            k = next;
        }
    };
    let (lo, hi) = (side(-1)?, side(1)?);
    let even = most <= 2.5 * least && most <= mz * STEP_PPM * 1e-6;
    (above >= 3 && even && hi > lo).then(|| (hi - lo) / mz * 1e6)
}

#[cfg(test)]
#[path = "peakwidth_tests.rs"]
mod tests;
