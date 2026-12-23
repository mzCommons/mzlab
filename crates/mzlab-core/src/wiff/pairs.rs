//! A scan block of a `.wiff.scan` with no head: the points as `(m/z, cps)` pairs, as Analyst 1.4 wrote them (`docs/agenti/wiff-variants.md`).

use super::{zeroed, Points};
use crate::error::Result;
use crate::idxread::ReadAt;

/// Bytes of one point of a scan stored as pairs: m/z and intensity (cps), an f32 each.
const PAIR: usize = 8;

/// The points of a scan block with no head: Analyst 1.4 of a 4000 QTRAP writes `(m/z, cps)` pairs, the points that measured zero left out. The windows of
/// an enhanced resolution scan come one after the other and may overlap, so the points are put in order of m/z. The index row must call the block a scan
/// and the intensities must add up to its ion current; any other block (an MRM cycle, a scan whose head was damaged) is `None`.
pub(super) fn pairs(
    scan: &mut dyn ReadAt,
    scan_len: u64,
    r: &crate::wiff::Record,
) -> Result<Option<Points>> {
    let size = r.size as usize;
    if !r.scan || r.tic <= 0.0 || size == 0 || !size.is_multiple_of(PAIR) || r.cut(scan_len) {
        return Ok(None);
    }
    let mut data = zeroed(size)?;
    scan.read_at(r.at, &mut data)?;
    let mut points: Vec<(f64, f64)> = data
        .as_chunks::<PAIR>()
        .0
        .iter()
        .map(|&[a, b, c, d, e, k, g, h]| {
            let f = |b| f64::from(f32::from_le_bytes(b));
            (f([a, b, c, d]), f([e, k, g, h]))
        })
        .collect();
    let whole = points
        .iter()
        .all(|&(mz, y)| mz.is_finite() && mz > 0.0 && y.is_finite() && y >= 0.0);
    let sum: f64 = points.iter().map(|p| p.1).sum();
    // f32 values added in f64 against the f64 of the index
    if !whole || (sum - r.tic).abs() > 1e-5 * r.tic.abs() {
        return Ok(None);
    }
    crate::sortc::slice_by(&mut points, |a, b| a.0.total_cmp(&b.0));
    let (mz, intensity) = points.into_iter().unzip();
    Ok(Some(Points {
        mz,
        intensity,
        version: 0,
        ranges: Vec::new(),
    }))
}
