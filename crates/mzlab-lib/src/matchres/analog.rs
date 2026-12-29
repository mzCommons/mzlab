//! The analogue half of `match_query`: the search options and a hit as a `SpectrumMatch` (modified cosine, shifted pairs, the shift named).

use super::*;

/// The analogue search of `p`: shifts from just outside the identity window up to `analog_max_delta`.
pub(super) fn analog_opts(p: &MatchParams, q: &Query, pol: i8, top: usize) -> AnalogOpts {
    AnalogOpts {
        pol,
        max_delta: p.analog_max_delta,
        min_delta: p.exact.window(q.prec).max(0.5),
        min_matched: p.min_matched,
        top,
        frag_da: p.frag.da,
        frag_ppm: p.frag.ppm,
        ..AnalogOpts::default()
    }
}

/// Tolerance (mDa) for naming the precursor shift of an analogue, the same as the Flow's default.
const DELTA_TOL_MDA: f64 = 5.0;

pub(super) fn analog_match(q: &Query, h: &AnalogHit, mut m: SpectrumMatch) -> SpectrumMatch {
    let mc = &h.mc;
    let (na, nb): (f64, f64) = (mc.a_top.it.iter().sum(), mc.b_top.it.iter().sum());
    let dot: f64 = mc
        .pairs
        .iter()
        .map(|&(i, j, _)| (mc.a_top.it[i] * mc.b_top.it[j]).sqrt())
        .sum();
    let na_m: f64 = mc.pairs.iter().map(|&(i, _, _)| mc.a_top.it[i]).sum();
    m.score = mc.cosine;
    m.entropy = h.hybrid;
    m.cosine = mc.cosine;
    m.measured = h.measured;
    m.library_prec = h.prec;
    m.library_mz = h.spec.mz.clone();
    m.library_it = h.spec.it.clone();
    m.score_kind = "modified_cosine";
    m.reverse = if na_m > 0.0 && nb > 0.0 {
        dot / (na_m * nb).sqrt()
    } else {
        0.0
    };
    m.explained = if na > 0.0 { na_m / na } else { 0.0 };
    m.matched = mc.matched;
    m.of = mc.a_top.mz.len();
    m.shifted = mc.shifted;
    m.direct = mc.matched - mc.shifted;
    m.delta_mz = q.prec - h.prec;
    m.delta_ppm = m.delta_mz / h.prec * 1e6;
    m.delta_formula =
        delta::annotate_delta(m.delta_mz, DELTA_TOL_MDA).map_or_else(String::new, |d| d.formula);
    m.pairs = mc
        .pairs
        .iter()
        .map(|&(i, j, sh)| PeakPair {
            query_mz: mc.a_top.mz[i],
            library_mz: mc.b_top.mz[j],
            kind: if sh {
                PairKind::Shifted
            } else {
                PairKind::Direct
            },
            frag_df: None,
        })
        .collect();
    m
}
