//! The analogue (modified cosine) candidates of `spectra.match`: the library spectra within the mass window whose peaks align after a shift.

use super::evidence as ev;
use super::{mod_terms, num, want_peaks, Cand, Libs, MatchJob};
use crate::libset::Keep;
use crate::search::{AnalogOpts, Query};
use mzlab_core::error::{Error, Result};

pub(super) fn analogues(
    set: &Libs,
    q: &Query,
    job: &MatchJob,
    terms: bool,
    keep: Keep,
) -> Result<Vec<Cand>> {
    let o = AnalogOpts {
        frag_da: num(job, "tol_da"),
        frag_ppm: num(job, "tol_ppm"),
        pol: q.pol,
        max_delta: num(job, "analog_window_da"),
        min_delta: num(job, "analog_min_shift_da"),
        candidates: num(job, "analog_prefilter") as usize,
        top: usize::MAX,
        ..AnalogOpts::default()
    };
    let hits = set
        .set
        .analogs_where(q, &o, set.set.all(), keep)
        .map_err(|_| Error::new("err.flow.match.library"))?;
    Ok(hits
        .into_iter()
        .map(|sh| (sh.lib, sh.libs, sh.hit))
        .map(|(lib, libs, h)| Cand {
            lib,
            libs,
            index: h.index,
            score: h.mc.cosine,
            shared: h.mc.matched,
            mass_ppm: (q.prec - h.prec) / h.prec * 1e6,
            delta: h.mc.delta,
            delta_formula: None,
            explained: h
                .mc
                .pairs
                .iter()
                .filter_map(|&(i, _, _)| h.mc.a_top.mz.get(i).copied())
                .collect(),
            explained_share: None,
            entropy_denoised: None,
            measured: h.measured.map(|m| m.cosine),
            matched: want_peaks(job).then(|| ev::from_modified(&h.mc)),
            terms: terms.then(|| mod_terms(&h.mc)),
            rival: None,
            query: 0,
        })
        .collect())
}
