//! The query of `spectra.match`: its spectrum with the isotope peaks joined when its window held one, the range its scan recorded, its identifier, and the score it
//! has as measured.

use crate::frag_tol::FragTol;
use crate::isofold::Isolation;
use crate::scores::modified_cosine;
use crate::search::{Hit, Query};
use crate::spec::Spectrum;

/// The query of a spectrum: with the window it isolated, the isotope peaks of its fragments are joined (`isofold.rs`); with the range it recorded, the library
/// peaks outside do not count (`Query::recorded`).
pub(super) fn query_of(s: &Spectrum, frag: FragTol) -> Option<Query> {
    let scan = s
        .isolation
        .and_then(|r| r.isolated)
        .map(|(lo, hi)| Isolation {
            prec: s.prec,
            lo,
            hi,
            charge: s.meta.charge.unsigned_abs().into(),
        });
    let mut q = Query::of_scan(s.prec, 0.0, s.pol, (&s.mz, &s.it), (scan, frag))?;
    q.recorded = s.isolation.and_then(|r| r.recorded);
    Some(q)
}

/// The identifier of the k-th query spectrum: its accession or title, else `q<k>`.
pub fn query_id(k: usize, s: &Spectrum) -> String {
    if s.meta.accession.is_empty() {
        format!("q{k}")
    } else {
        s.meta.accession.clone()
    }
}

/// The score of `h` by the algorithm with the peaks as measured and the whole library spectrum; `None` when it is the score itself.
pub(super) fn measured(alg: &str, q: &Query, h: &Hit, frag: FragTol) -> Option<f64> {
    match alg {
        "modified_cosine" => {
            let own = q.measured.as_ref().map_or(&q.spec, |m| &m.0);
            let library = h.whole.as_ref().unwrap_or(&h.spec);
            h.measured
                .map(|_| modified_cosine(own, library, frag).cosine)
        }
        "cosine" => h.measured.map(|m| m.cosine),
        _ => h.measured.and_then(|m| m.entropy),
    }
}
