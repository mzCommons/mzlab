//! A library damaged where a search reads it only after the hits (metadata, fragment index) is left out of that search and listed in `skipped`, as one whose
//! spectra cannot be read is (`LibSet::identity_lenient`): the intact libraries still answer.

use super::MatchResult;
use crate::error::{Error, Result};
use crate::io::Source;
use crate::libset::LibSet;
use mzlab_picchi::sortc::SortC;

/// Marks the damage found by a read of library `k`, so that the search can be done again without it (`without_damaged`).
pub(super) fn in_lib<T>(k: u16, read: Result<T>) -> Result<T> {
    read.map_err(|e| match e.is_corrupt() {
        true => e.with("library", k),
        false => e,
    })
}

/// Runs `search` over the libraries of `mask`. One that is damaged where it is read only after the hits (metadata, fragment index) is left out and listed
/// in `skipped`, and the search is done again with the others; when none is left the error is returned.
pub(super) fn without_damaged<S: Source>(
    set: &LibSet<S>,
    mask: u16,
    search: &dyn Fn(u16) -> Result<MatchResult>,
) -> Result<MatchResult> {
    let (mut left, mut out) = (mask, Vec::new());
    loop {
        let e = match search(left) {
            Ok(mut r) => {
                r.mask = mask;
                r.skipped.libraries.extend(out);
                r.skipped.libraries.sortc_by(|a, b| a.cmp(b));
                r.skipped.libraries.dedup();
                return Ok(r);
            }
            Err(e) => e,
        };
        let named = e.params.iter().find(|p| p.0 == "library");
        let Some(k) = named.and_then(|p| p.1.parse::<u16>().ok()) else {
            return Err(e);
        };
        left &= !(1 << k);
        if out.contains(&k) || !(0..set.len()).any(|i| left & (1 << i) != 0 && set.lib(i).is_some())
        {
            return Err(e);
        }
        out.push(k);
    }
}

/// A library that answered the exact window and fails in the analogue pass is damaged: none of its hits are shown.
pub(super) fn no_hits_of(damaged: &[u16], hits: impl Iterator<Item = u16>) -> Result<()> {
    let mut hits = hits;
    match hits.find(|k| damaged.contains(k)) {
        Some(k) => in_lib(k, Err(Error::corrupt("index"))),
        None => Ok(()),
    }
}
