//! A library record with few peaks can never reach `min_shared` or `min_score`, and the levels have a rule for it, «3a, few peaks»: its matches are kept for
//! `annot.level` to judge (#9520). The numbers are those of the profile `mzlab` of the levels; a test of `mzlab-feat` keeps them equal.

/// Most peaks of a record that the rule reads.
pub const FEW_PEAKS_MAX: usize = 6;
/// Fewest peaks shared.
pub const FEW_SHARED_MIN: usize = 2;
/// Smallest share of the peaks of the record found.
pub const FEW_SHARE_MIN: f64 = 0.5;
/// Smallest share of the intensity of the query explained.
pub const FEW_EXPLAINED_MIN: f64 = 0.6;
/// Largest precursor error, ppm.
pub const FEW_PPM_MAX: f64 = 5.0;

/// The rule stands in for `min_shared` in negative mode only, where few fragments are common, and at its default or looser: a stricter value is the user's
/// and holds. In positive mode the control without the right record gave more false names than the 5 % limit (#9520). `min_score` always holds.
pub(super) fn applies(polarity: i8, min_shared: f64) -> bool {
    polarity < 0 && min_shared <= 3.0
}

/// A record of `nlib` peaks of which `shared` are found, explaining `explained` of the query, `ppm` away from its precursor.
pub(super) fn holds(nlib: usize, shared: usize, explained: Option<f64>, ppm: f64) -> bool {
    nlib <= FEW_PEAKS_MAX
        && shared >= FEW_SHARED_MIN
        && shared as f64 >= FEW_SHARE_MIN * nlib as f64
        && explained.is_some_and(|x| x >= FEW_EXPLAINED_MIN)
        && ppm.abs() <= FEW_PPM_MAX
}
