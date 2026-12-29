//! The cell of a broad row on a flat signal (#9380). A tail or a hump of minutes has its highest point at a different time in each file, so one signal can
//! be several rows; the signal of a file then belongs to one of them and the cells of the others would read "absent", in a blank too. Such a cell takes
//! the signal over the minutes of its row. A narrow row, or a window where a peak stands out, stays as `own` left it.
//! Only at high resolution (a tolerance in ppm): a window of 1 Da holds several ions, and two rows of it would get the same signal.

use super::own::VALLEY;

/// A row at least this wide (minutes, median of the files that have it) is broad: its highest point does not say where its signal is.
const BROAD: f64 = 0.5;

/// The points (inclusive) of `x` in the minutes of a row `width` wide around `centre`, when the signal there is flat: its median is at least half of its
/// highest point. `rt` (minutes) is aligned with `x`.
pub(super) fn span(x: &[f64], rt: &[f64], centre: f64, width: f64) -> Option<(usize, usize)> {
    if width.is_nan() || width < BROAD {
        return None;
    }
    let a = rt.partition_point(|&t| t < centre - width / 2.0);
    let z = rt.partition_point(|&t| t <= centre + width / 2.0);
    let own = x.get(a..z).filter(|s| s.len() > 2)?;
    let top = own.iter().fold(0.0f64, |m, &v| m.max(v));
    let level = super::median(own.to_vec());
    (top > 0.0 && level >= VALLEY * top).then_some((a, z - 1))
}
