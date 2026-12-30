//! Every candidate of one m/z, without the cut of `identify`: the wider search of `formula.ms2` chooses among them with the fragments.

use mzlab_core::error::Result;
use mzlab_core::json::{self, Out, Value};

use super::{ranges, reasons, search, write_candidate, Candidate, Opts};

/// Hits of one m/z that `every` scores: more than any mass and tolerance of a small molecule gives.
const EVERY: usize = 5000;

/// Every formula of the ion at `mz` (charge 1) within `o.tol_ppm` in the written `o.elements` that breaks no rule, with its MS1 score on the observed
/// isotope peaks `obs`. The candidates of `identify` without its cut, for the MS2 of a feature to choose among them.
pub(crate) fn every(mz: f64, obs: Vec<(f64, f64)>, o: &Opts) -> Result<Vec<Candidate>> {
    let all = Opts {
        max_results: EVERY,
        ..o.clone()
    };
    let r = ranges(o, &[])?;
    let (mut found, _) = search(mz, 1, obs, &r, &all)?;
    found.retain(|c| c.rules_failed.is_empty());
    Ok(found)
}

/// `c` as the object of a candidate of `to_json`, scored as in a list of `identify` (with or without an isotope pattern).
pub(crate) fn candidate_value(c: &Candidate, with_pattern: bool) -> Result<Value> {
    let mut c = c.clone();
    if !with_pattern {
        c.score = 0.0;
    }
    c.why = reasons(&c, with_pattern);
    let mut out = Out::default();
    write_candidate(&mut out, &c);
    json::parse(out.0.as_bytes())
}
