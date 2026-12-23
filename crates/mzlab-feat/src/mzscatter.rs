//! The scatter of the centroids of one ion inside a high-resolution file, measured before the detection: the section is cut in pieces of equal numbers of peaks,
//! one peak of each names an ion, and the centroids of that ion around its apex give the errors. `Recipe::measure_mz_tol` turns it into the m/z tolerance of
//! the detection. The scatter grows as the ion gets weaker (few counts), several times over on a time-of-flight file, so it is read on the weakest ions the
//! detection keeps: a tolerance from the strong ones breaks the traces of the others.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use crate::params::median;

/// Robust sigmas in the half window of the trace of an ion.
pub const SIGMAS: f64 = 4.0;
/// Largest half window proposed, ppm.
pub const TOL_MAX: f64 = 40.0;
/// Largest half window of a Fourier-transform file, ppm. No such analyzer scatters more: a wider answer comes from other ions in the windows read, and the
/// constant stays.
pub const FOURIER_MAX: f64 = 10.0;
/// Pieces of the section, and the peaks read of each at most.
const PIECES: u64 = 200;
const READ: u64 = 1 << 14;
/// Half window of m/z (ppm) and scans on each side of the apex where the centroids of an ion are looked for.
const WINDOW_PPM: f64 = 50.0;
const SCANS: usize = 5;
/// A centroid counts from this share of its apex; an ion from this many centroids.
const SHARE: f64 = 0.2;
const MIN_CENTROIDS: usize = 4;
/// The weak centroids: up to this many times the minimum height, at the apex of a weak ion or on the flank of a strong one.
const WEAK: f64 = 3.0;
/// Ions and centroids needed to say something: the robust sigma of 40 values is known within about a fifth.
const MIN_IONS: usize = 5;
const MIN_USED: usize = 40;

/// The robust sigma of one centroid around the m/z of its ion (ppm) and the centroids it comes from, on the weak centroids of the ions above `min_height`, or on
/// all of them when the weak ones are too few; `None` when all are too few.
pub fn measure<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    min_height: f64,
) -> Result<Option<(f64, usize)>> {
    let ask = (crate::known::SCATTER, min_height);
    let found = crate::known::or_measure(index, si, ask, |index| {
        let weak = between(index, si, min_height, WEAK * min_height)?;
        let all = match weak {
            Some(x) => Some(x),
            None => between(index, si, min_height, f64::INFINITY)?,
        };
        Ok(all.map(|(sigma, n)| [sigma, n as f64, 0.0]))
    })?;
    Ok(found.map(|[sigma, n, _]| (sigma, n as usize)))
}

/// `measure` around peaks from `lowest` to `highest`, on centroids up to `highest`.
fn between<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    lowest: f64,
    highest: f64,
) -> Result<Option<(f64, usize)>> {
    let n = index.sections[si].n_peaks;
    let step = (n / PIECES).max(1);
    let (mut errors, mut ions, mut last) = (Vec::new(), 0, 0.0f64);
    for k in 0..PIECES {
        let a = k * step;
        if a >= n {
            break;
        }
        // (scan, m/z, intensity) of the strongest peak of the piece within the bounds
        let mut top = (0usize, 0.0f64, 0.0f64);
        index.each_peak(si, a, (a + step.min(READ)).min(n), |p, m, it| {
            if it > top.2 && it >= lowest && it <= highest {
                top = (p, m, it);
            }
        })?;
        let w = top.1 * WINDOW_PPM * 1e-6;
        if top.2 <= 0.0 || top.1 - last <= 2.0 * w {
            continue;
        }
        last = top.1;
        let Some(near) = centroids(index, si, top, highest)? else {
            continue;
        };
        let mid = near.iter().sum::<f64>() / near.len() as f64;
        // the mean is made of the same centroids: the variance it takes away is given back
        let back = libm::sqrt(near.len() as f64 / (near.len() - 1) as f64);
        errors.extend(near.iter().map(|x| (x - mid).abs() * back));
        ions += 1;
    }
    let used = errors.len();
    Ok((ions >= MIN_IONS && used >= MIN_USED).then(|| (1.4826 * median(&mut errors), used)))
}

/// The centroids around the peak `(scan, m/z, intensity)` up to `highest`, in ppm from it; `None` with too few of them or with two ions.
fn centroids<R: ReadAt>(
    index: &mut Index<R>,
    si: usize,
    top: (usize, f64, f64),
    highest: f64,
) -> Result<Option<Vec<f64>>> {
    let w = top.1 * WINDOW_PPM * 1e-6;
    let (from, to) = (top.0.saturating_sub(SCANS), top.0 + SCANS);
    let lo = index.search(si, top.1 - w, false)?;
    let hi = index.search(si, top.1 + w, true)?;
    let (mut near, mut seen) = (Vec::new(), 0);
    index.each_peak(si, lo, hi, |p, m, it| {
        if (from..=to).contains(&p) && it >= SHARE * top.2 {
            seen += 1;
            if it <= highest {
                near.push((m / top.1 - 1.0) * 1e6);
            }
        }
    })?;
    // more centroids than scans: two ions, not one
    let one = seen <= 2 * SCANS + 1;
    Ok((one && near.len() >= MIN_CENTROIDS).then_some(near))
}

#[cfg(test)]
#[path = "mzscatter_tests.rs"]
pub(crate) mod tests;
