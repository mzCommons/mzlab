//! Evidence of a row against the background beside it, for data where most points of the background are 0 (ion counting): their MAD is 0, so the S/N of
//! `quality` lets every spike through. Here the ions of the peak, without its highest scan (one spike is no peak), are compared with what as many
//! scans of the background give: `(sum - n mean) / (sqrt(n) sd)`. The quieter side counts, so that a strong neighbour does not hide a weak peak.
//! `pipeline::analyse_with` calls it, only when `Params::min_sigma` is set.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use crate::quality::QParams;
use crate::resolve::Multi;
use crate::sweep::{ppm_ranges, windows_by_slab};
use crate::table::FileFeatures;
use crate::trace::Params;
use crate::trace_base::filled;

/// Width of the background on each side of the row, minutes.
const SIDE: f64 = 1.0;
/// Fewest scans of a side that tell its background.
const MIN_SCANS: usize = 10;

/// Sigmas of the peak of `y` with its edges at `lo..=hi` and the full width at half maximum `fwhm` (scans) over the quieter side; the sigma of one scan is
/// never below `least`. `None` when no side has enough scans: such a row is not judged.
fn sigmas(y: &[f64], lo: usize, hi: usize, fwhm: f64, least: f64) -> Option<f64> {
    let k = (lo..=hi).fold(lo, |k, i| if y[i] > y[k] { i } else { k });
    let half = (libm::ceil(fwhm) as usize).max(1);
    let core = &y[lo.max(k.saturating_sub(half))..=hi.min(k + half)];
    let n = (core.len() - 1) as f64;
    let ions = core.iter().sum::<f64>() - y[k];
    [&y[..lo], &y[hi + 1..]]
        .into_iter()
        .filter(|side| side.len() >= MIN_SCANS)
        .map(|side| {
            let m = side.len() as f64;
            let mean = side.iter().sum::<f64>() / m;
            let var = side.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / (m - 1.0);
            if n > 0.0 {
                (ions - n * mean) / (n * var.max(least * least)).sqrt()
            } else {
                0.0
            }
        })
        .reduce(f64::max)
}

/// Drops the rows of `f` below `p.min_sigma`; `multi` follows as in `lrnoise::reject`.
pub(crate) fn reject<R: ReadAt>(
    index: &mut Index<R>,
    f: &mut FileFeatures,
    multi: &mut Vec<Multi>,
    p: &Params,
    q: &QParams,
) -> Result<()> {
    let Some(si) = index.survey_of(p.polarity) else {
        return Ok(());
    };
    let rt: Vec<f64> = index.arrays(si)?.rt.clone();
    let Some(last) = rt.len().checked_sub(1) else {
        return Ok(());
    };
    let mut keep = filled(f.len(), true)?;
    let max_peaks = (p.budget / 24).clamp(1024, crate::trace_base::SLAB_PEAKS);
    let ranges = ppm_ranges(&f.mz, q.window_ppm);
    windows_by_slab(index, si, &ranges, max_peaks, |slab, hits| {
        for &(i, a, b) in hits {
            let hi = (f.scan_hi[i] as usize).min(last);
            let lo = (f.scan_lo[i] as usize).min(hi);
            let w0 = rt.partition_point(|&t| t < rt[lo] - SIDE);
            let w1 = rt.partition_point(|&t| t <= rt[hi] + SIDE);
            let mut y = filled(w1 - w0, 0.0f64)?;
            slab.add_trace(a, b, w0, &mut y)?;
            keep[i] = sigmas(&y, lo - w0, hi - w0, f64::from(f.fwhm[i]), p.floor / 3.0)
                .is_none_or(|s| s >= p.min_sigma);
        }
        Ok(())
    })?;
    crate::lrnoise::retain(f, multi, &keep);
    Ok(())
}

#[cfg(test)]
#[path = "evidence_tests.rs"]
mod tests;
