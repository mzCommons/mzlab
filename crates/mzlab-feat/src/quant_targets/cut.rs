//! A target read in ppm on a profile whose ion reaches out of its window (a mass that drifts, a broad or saturated peak): the row is flagged
//! `cut_by_window`, so a smaller area never goes out without a word (#10561).

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::routes::Routes;

use super::params::Params;
use super::polarity::Sides;
use super::targets::Target;
use super::trace::Trace;

/// The flag of the row.
pub(super) const FLAG: &str = "cut_by_window";
/// The window is compared with one this many times as wide.
const WIDER: f64 = 1.5;
/// Share of the area of the wider window that the area of the window must reach.
const HELD: f64 = 0.93;
/// Targets swept at once.
const CHUNK: usize = 64;

/// Flag the rows of the polarity group read now that were integrated in ppm and whose area is clearly larger in a wider window (also when that
/// finds its top elsewhere: then the narrow one integrated another piece).
pub(super) fn mark<R: ReadAt>(
    routes: &mut Routes<R>,
    sides: &mut Sides,
    targets: &[Target],
    p: &Params,
) -> Result<()> {
    if p.window_ppm(false).is_none() {
        return Ok(());
    }
    let pol = routes.pol;
    let read: Vec<usize> = (0..targets.len())
        .filter(|&i| {
            let t = &targets[i];
            let free = t.polarity.is_none();
            (t.polarity == pol || sides.both() && free)
                && t.precursor.is_none()
                && sides.row_mut(i, free, pol).is_some_and(|r| r.hit.is_some())
        })
        .collect();
    for chunk in read.chunks(CHUNK) {
        routes.forget_sweep();
        let centres: Vec<f64> = chunk.iter().map(|&i| targets[i].mz).collect();
        let halves: Vec<f64> = centres.iter().map(|&m| p.half(m, false) * WIDER).collect();
        let m = routes.sweep_by_type(&centres, &halves, p.ms_level, None)?;
        if m.is_empty() {
            continue;
        }
        for (c, &i) in chunk.iter().enumerate() {
            let t = &targets[i];
            let Some(row) = sides.row_mut(i, t.polarity.is_none(), pol) else {
                continue;
            };
            let window = ((t.rt_min + row.rt_shift).max(0.0), t.rt_max + row.rt_shift);
            let (rt, y) = m.column(c);
            let mut last = None;
            let wide = Trace::of(&mut last, &rt, &y, p).tallest(window).0;
            if let (Some(own), Some(wide)) = (&row.hit, wide) {
                if own.area < HELD * wide.area {
                    row.flags.push(FLAG);
                }
            }
        }
    }
    routes.forget_sweep();
    Ok(())
}
