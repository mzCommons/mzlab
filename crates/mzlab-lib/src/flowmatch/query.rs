//! The query of `spectra.match`: its spectrum with the isotope peaks joined when its window held one, its identifier, and the score it has without the joining.

use crate::frag_tol::FragTol;
use crate::isofold::Isolation;
use crate::scores::modified_cosine;
use crate::search::{Hit, Query};
use crate::spec::Spectrum;

/// The query of a spectrum: with the window it isolated, the isotope peaks of its fragments are joined (`isofold.rs`).
pub(super) fn query_of(s: &Spectrum, frag: FragTol) -> Option<Query> {
    let scan = s.isolation.map(|(lo, hi)| Isolation {
        prec: s.prec,
        lo,
        hi,
        charge: s.meta.charge.unsigned_abs().into(),
    });
    Query::of_scan(s.prec, 0.0, s.pol, (&s.mz, &s.it), (scan, frag))
}

/// The identifier of the k-th query spectrum: its accession or title, else `q<k>`.
pub fn query_id(k: usize, s: &Spectrum) -> String {
    if s.meta.accession.is_empty() {
        format!("q{k}")
    } else {
        s.meta.accession.clone()
    }
}

/// The score of `h` by the algorithm before the isotope peaks were joined; `None` when they were not.
pub(super) fn measured(alg: &str, q: &Query, h: &Hit, frag: FragTol) -> Option<f64> {
    match alg {
        "modified_cosine" => {
            (q.measured.as_ref()).map(|(m, _)| modified_cosine(m, &h.spec, frag).cosine)
        }
        "cosine" => h.measured.map(|m| m.cosine),
        _ => h.measured.and_then(|m| m.entropy),
    }
}
