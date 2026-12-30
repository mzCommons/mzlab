//! A strong row whose highest point is on its first or last scan, while the signal at its m/z is still higher just outside it in points that no other row
//! holds, has lost its top. The row gets `REASON_TOP`, so that its area is not read as the area of a whole peak. Numbers do not change.

use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

use crate::quality::REASON_TOP;
use crate::sortc;
use crate::sweep::{ppm_ranges, windows_by_slab};
use crate::table::FileFeatures;
use crate::trace_base::reserve;
use crate::trace_params::Params;

/// Only rows this many times the lowest height of a row: an edge of the noise is no lost top.
const STRONG: f64 = 5.0;
/// The m/z window, ppm, where the lost points are sought (the top of a saturated peak can climb by several ppm).
const WINDOW: f64 = 40.0;
/// Scans looked at beyond the edge, and how much higher than the row the signal there has to be.
const BEYOND: u32 = 15;
const HIGHER: f64 = 1.5;
/// A point within this many ppm of another row, inside its scans, belongs to that row.
const OWNED: f64 = 15.0;

/// Marks the rows of `f` that lost their top (time-of-flight and other ppm data only: not FTMS, not unit resolution).
pub(crate) fn mark<R: ReadAt>(
    index: &mut Index<R>,
    f: &mut FileFeatures,
    p: &Params,
) -> Result<()> {
    if p.axis.is_da() || crate::post::is_fourier(index, p.polarity) {
        return Ok(());
    }
    let Some(si) = index.survey_of(p.polarity) else {
        return Ok(());
    };
    let nscan = index.arrays(si)?.rt.len() as u32;
    // (row, first and last scan beyond the edge that carries the apex)
    let mut cut: Vec<(usize, u32, u32)> = Vec::new();
    for i in 0..f.mz.len() {
        if f64::from(f.height[i]) < STRONG * p.min_height {
            continue;
        }
        let (lo, hi, apex) = (f.scan_lo[i], f.scan_hi[i], f.apex[i]);
        let beyond = if apex <= lo && lo > 0 {
            Some((lo.saturating_sub(BEYOND), lo - 1))
        } else if apex >= hi && hi + 1 < nscan {
            Some((hi + 1, (hi + BEYOND).min(nscan - 1)))
        } else {
            None
        };
        if let Some((a, b)) = beyond {
            reserve(&mut cut, 1)?;
            cut.push((i, a, b));
        }
    }
    if cut.is_empty() {
        return Ok(());
    }
    sortc::by(&mut cut, |a, b| {
        f.mz[a.0].total_cmp(&f.mz[b.0]).then(a.0.cmp(&b.0))
    });
    let mut rows: Vec<u32> = Vec::new();
    reserve(&mut rows, f.mz.len())?;
    rows.extend(0..f.mz.len() as u32);
    sortc::by(&mut rows, |&a, &b| {
        f.mz[a as usize]
            .total_cmp(&f.mz[b as usize])
            .then(a.cmp(&b))
    });
    let centres: Vec<f64> = cut.iter().map(|c| f.mz[c.0]).collect();
    let max_peaks = (p.budget / 24).clamp(1024, crate::trace_base::SLAB_PEAKS);
    let mut lost: Vec<usize> = Vec::new();
    windows_by_slab(
        index,
        si,
        &ppm_ranges(&centres, WINDOW),
        max_peaks,
        |slab, hits| {
            for &(k, x, y) in hits {
                let (i, a, b) = cut[k];
                let least = HIGHER * f64::from(f.height[i]);
                let higher = (x..y).any(|j| {
                    let s = slab.pos[j];
                    s >= a && s <= b && slab.it[j] >= least && !owned(f, &rows, i, slab.mz[j], s)
                });
                if higher {
                    reserve(&mut lost, 1)?;
                    lost.push(i);
                }
            }
            Ok(())
        },
    )?;
    for i in lost {
        f.qreason[i] |= REASON_TOP;
    }
    Ok(())
}

/// Whether a row other than `not` holds the point (`mz`, scan `s`); `rows` = the row numbers by m/z.
fn owned(f: &FileFeatures, rows: &[u32], not: usize, mz: f64, s: u32) -> bool {
    let tol = mz * OWNED * 1e-6;
    let from = rows.partition_point(|&r| f.mz[r as usize] < mz - tol);
    rows[from..]
        .iter()
        .map(|&r| r as usize)
        .take_while(|&r| f.mz[r] <= mz + tol)
        .any(|r| r != not && f.scan_lo[r] <= s && s <= f.scan_hi[r])
}

#[cfg(test)]
#[path = "topmark_tests.rs"]
mod tests;
