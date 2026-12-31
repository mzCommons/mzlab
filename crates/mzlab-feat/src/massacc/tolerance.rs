//! The mass tolerance of the files of a run, for a step that needs one number and not the report: the same measure as `qc.mass_accuracy` with its default
//! parameters (model none), summed up as the largest `tolerance_ppm` of the files it could assess (the offset and three spreads of the lab background ions).

use super::{analyse, measure_all, refs, FileSpec, Params};
use mzlab_core::error::Result;
use mzlab_core::idxread::{Index, ReadAt};

/// What the check of the files says of their mass calibration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tolerance {
    /// The largest tolerance of the files assessed, ppm.
    pub ppm: f64,
    /// The results with enough reference ions (`Params::min_refs`) and all the results (a file that switches polarity has one for each).
    pub assessed: usize,
    pub results: usize,
}

/// The tolerance of the `files` files `open(k)` gives, or None when it cannot be trusted: no result with enough reference ions, or fewer than half of the
/// results assessed (the files then say little of the others). An empty `contaminants` is no list: None.
pub fn tolerance<R: ReadAt>(
    open: &mut dyn FnMut(usize) -> Result<Index<R>>,
    files: usize,
    contaminants: &[u8],
) -> Result<Option<Tolerance>> {
    if contaminants.is_empty() {
        return Ok(None);
    }
    tolerance_of(open, files, refs::references(contaminants, None)?)
}

/// `tolerance` over the reference ions `refs` (before `refs::prepare`).
pub fn tolerance_of<R: ReadAt>(
    open: &mut dyn FnMut(usize) -> Result<Index<R>>,
    files: usize,
    refs: Vec<refs::RefIon>,
) -> Result<Option<Tolerance>> {
    if files == 0 {
        return Ok(None);
    }
    let p = Params::default();
    let refs = refs::prepare(refs, p.search_ppm);
    let measured = measure_all(open, files, &refs, &p)?;
    let spec = FileSpec::default();
    let results: Vec<_> = measured
        .iter()
        .flatten()
        .map(|m| analyse::analyse_file(&spec, m, &refs, &p))
        .collect();
    let seen: Vec<f64> = results
        .iter()
        .filter(|r| r.assessed)
        .filter_map(|r| r.tolerance_ppm)
        .collect();
    let ppm = seen.iter().copied().fold(f64::NAN, f64::max);
    Ok(
        (!seen.is_empty() && 2 * seen.len() >= results.len()).then_some(Tolerance {
            ppm,
            assessed: seen.len(),
            results: results.len(),
        }),
    )
}
