//! The m/z a spectrum is read at when it has no `by_feature`: the one written in the scan, unless it sits off its feature. Some instruments write a precursor
//! that is not corrected like the MS1 axis, several ppm away from every feature (#9519).

use mzlab_lib::spec::Spectrum;

use super::Cand;

/// How far a written precursor may sit from the feature it was taken of, ppm.
const LINK_PPM: f64 = 20.0;
/// How far in time, minutes.
const LINK_RT: f64 = 0.2;

/// The m/z of the feature of `sp` when no feature is within `ppm` of the written precursor and one is within `LINK_PPM` at its time (the one named by the
/// spectrum first, then the nearest in time and m/z); `None` = read the written precursor.
pub(super) fn feature_mz(cands: &[Cand], sp: &Spectrum, ppm: f64) -> Option<f64> {
    let off = |mz: f64| (mz - sp.prec).abs() / sp.prec * 1e6;
    if cands.iter().any(|c| c.mz.is_some_and(|mz| off(mz) <= ppm)) {
        return None;
    }
    let rt = sp.rt?;
    cands
        .iter()
        .filter_map(|c| {
            let (mz, away) = (c.mz?, (c.rt? - rt).abs());
            let other = c.feature != sp.meta.accession;
            (off(mz) <= LINK_PPM && away <= LINK_RT).then_some((other, away, off(mz), mz))
        })
        .min_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
        })
        .map(|x| x.3)
}

#[cfg(test)]
#[path = "precursor_tests.rs"]
mod tests;
