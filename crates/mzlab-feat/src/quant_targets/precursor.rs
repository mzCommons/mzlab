//! Product ions of a target list (`precursor`): the trace of `mz` over the MS2 scans that selected that precursor, as a PRM run records it.
//! The precursor window is the unit one (`PRECURSOR_DA`); the product window is `da`, as for every target.

use mzlab_core::error::Result;
use mzlab_core::idxread::ReadAt;
use mzlab_core::routes::Routes;

use super::params::Params;
use super::targets::Target;

/// How far the precursor a scan states may be from the one of the row.
const PRECURSOR_DA: f64 = 0.5;

/// The raw trace (min, counts) of one target in the polarity and offset `routes` holds; `None` when the file has no scan for it.
pub(super) fn column<R: ReadAt>(
    routes: &mut Routes<R>,
    t: &Target,
    p: &Params,
) -> Result<Option<(Vec<f64>, Vec<f64>)>> {
    let Some(precursor) = t.precursor else {
        let m = routes.sweep_by_type(&[t.mz], &[p.half(t.mz, false)], p.ms_level, None)?;
        return Ok((!m.is_empty()).then(|| {
            let (rt, y) = m.column(0);
            (rt.into_owned(), y.into_owned())
        }));
    };
    let window = [(t.mz + routes.mz_off, p.half(t.mz, true))];
    Ok(routes
        .product_traces(precursor, PRECURSOR_DA, &window)?
        .map(|(rt, mut y)| (rt, y.remove(0))))
}
