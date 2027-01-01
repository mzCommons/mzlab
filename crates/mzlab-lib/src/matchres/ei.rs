//! The match of a spectrum with no precursor (electron ionisation, GC-MS) against the EI entries of the libraries: Stein composite cosine (`stein_cosine`)
//! times the retention-index weight, a scan of the entries with precursor 0 (`Library::ei_ranges`). Same `libmatch/1` result as the LC match; the score kind is
//! `stein_cosine`. Called by `libmatch_req` with `"ei": true`, so the site, the app and the CLI share it.

use super::*;
use crate::libset::SetHit;
use crate::read::Library;
use crate::scores::{pair_scores, Spec};
use crate::stein::{ri_weight, stein_cosine, SteinOpts};

/// What an EI search asks: fragment window, libraries, how many compounds, the query's retention index and an optional window around it.
#[derive(Debug, Clone)]
pub struct EiParams {
    pub frag: FragTol,
    pub mask: u16,
    pub top_compounds: usize,
    /// Retention index of the query; it multiplies the score by `ri_weight`.
    pub ri: Option<f64>,
    /// Width of that weight in RI units (default `stein::RI_SIGMA`; 0 = the index does not change the score).
    pub ri_sigma: f64,
    /// Entries whose RI differs by more than this are left out (0 = no window; entries without an RI always stay).
    pub ri_window: f64,
    pub pol: i8,
    pub lib_names: Vec<String>,
}

/// The retention index behind the score of an EI hit: the entry's, the query's minus it (when both state one) and the score of the spectrum alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RiEvidence {
    pub library: Option<f64>,
    pub delta: Option<f64>,
    pub spectrum_score: f64,
}

struct Cand {
    score: f64,
    lib: u16,
    index: u32,
}

/// Best `top_compounds * 3` entries by score over the EI entries of the libraries of `p.mask`, plus the best ones of the compounds they leave out
/// (`group::missing`), grouped by compound; `q` must have been made with precursor 0.
pub fn match_ei<S: Source>(set: &LibSet<S>, q: &Query, p: &EiParams) -> Result<MatchResult> {
    without_damaged(set, p.mask, &|mask| {
        ei_once(set, q, &EiParams { mask, ..p.clone() })
    })
}

fn ei_once<S: Source>(set: &LibSet<S>, q: &Query, p: &EiParams) -> Result<MatchResult> {
    let top = p.top_compounds.max(1);
    let opts = SteinOpts {
        ri_sigma: p.ri_sigma,
        ..SteinOpts::default()
    };
    let mut found = Vec::new();
    let (cands, skipped) = scan(set, q, p, top * 3 * group::WIDER, &opts)?;
    let hits = cands.into_iter().map(|c| SetHit {
        lib: c.lib,
        index: c.index,
        libs: 1 << c.lib,
        group: None,
        hit: c,
    });
    for h in group::missing(set, hits.collect(), top * 3, top)? {
        let c = h.hit;
        let lib = set
            .lib(c.lib as usize)
            .ok_or_else(|| crate::error::Error::corrupt("library"))?;
        let meta = in_lib(c.lib, lib.meta(c.index))?;
        let m = in_lib(c.lib, describe(lib, &c, q, p, &opts, &meta))?;
        let badge = if lib_kind(set, c.lib) == Kind::InSilico {
            Badge::InSilico
        } else {
            Badge::Exact
        };
        found.push((badge, m, meta));
    }
    let mut compounds = group_by_compound(set, found);
    compounds.truncate(top);
    let mp = MatchParams {
        lib_names: p.lib_names.clone(),
        ..MatchParams::new(Tol::Da(0.0), p.frag, p.mask)
    };
    Ok(MatchResult {
        hr: false,
        mask: p.mask,
        top_compounds: top,
        libraries: lib_refs(set, &mp),
        skipped,
        compounds,
        query_mz: q.spec.mz.clone(),
        query_it: q.spec.it.clone(),
        isotopes: None,
        polymer: None,
        compare: None,
        flags: None,
    })
}

/// The `per` best entries by score over the EI entries (precursor 0) of the libraries of the mask, with the retention-index window applied. A damaged
/// library or entry (`Error::is_corrupt`) is dropped and counted in the `Skipped` returned; when nothing at all could be read the first error is returned.
fn scan<S: Source>(
    set: &LibSet<S>,
    q: &Query,
    p: &EiParams,
    per: usize,
    opts: &SteinOpts,
) -> Result<(Vec<Cand>, Skipped)> {
    let mut keep: Vec<Cand> = Vec::new();
    let order = |a: &Cand, b: &Cand| {
        b.score
            .total_cmp(&a.score)
            .then(a.lib.cmp(&b.lib))
            .then(a.index.cmp(&b.index))
    };
    let mut s = Spec::default();
    let (mut skipped, mut read, mut first) = (Skipped::default(), 0usize, None);
    for k in (0..set.len()).filter(|k| p.mask & (1 << k) != 0) {
        let Some(lib) = set.lib(k) else { continue };
        let ranges = match lib.ei_ranges(p.pol) {
            Err(e) if e.is_corrupt() => {
                skipped.libraries.push(k as u16);
                first.get_or_insert(e);
                continue;
            }
            r => r?,
        };
        for r in ranges {
            for i in r {
                let entry = lib.rec(i).and_then(|rec| {
                    lib.peaks_into(i, &mut s.mz, &mut s.it)
                        .map(|_| rec.ri_val())
                });
                let l_ri = match entry {
                    Err(e) if e.is_corrupt() => {
                        skipped.entries += 1;
                        first.get_or_insert(e);
                        continue;
                    }
                    r => r?,
                };
                read += 1;
                if p.ri_window > 0.0
                    && p.ri
                        .zip(l_ri)
                        .is_some_and(|(a, b)| (a - b).abs() > p.ri_window)
                {
                    continue;
                }
                let sc = stein_cosine(&q.spec, &s, p.frag, opts, p.ri, l_ri);
                if sc.score > 0.0 {
                    keep.push(Cand {
                        score: sc.score,
                        lib: k as u16,
                        index: i,
                    });
                }
                if keep.len() >= per.saturating_mul(2).saturating_add(64) {
                    keep.sortc_by(order);
                    keep.truncate(per);
                }
            }
        }
    }
    if let Some(e) = first.filter(|_| read == 0) {
        return Err(e);
    }
    keep.sortc_by(order);
    keep.truncate(per);
    Ok((keep, skipped))
}

/// The `SpectrumMatch` of one kept entry: the Stein score and its pairs, plus entropy and cosine for the table.
fn describe<S: Source>(
    lib: &Library<S>,
    c: &Cand,
    q: &Query,
    p: &EiParams,
    opts: &SteinOpts,
    meta: &Meta,
) -> Result<SpectrumMatch> {
    let (mz, it) = lib.peaks(c.index)?;
    let spec = Spec { mz, it, prec: 0.0 };
    let st = stein_cosine(&q.spec, &spec, p.frag, opts, None, None);
    let l_ri = lib.rec(c.index)?.ri_val();
    let delta = p.ri.zip(l_ri).map(|(a, b)| a - b);
    let ps = pair_scores(&q.spec, &spec, p.frag);
    let mut m = spectrum_of(c.lib, c.index, 1 << c.lib, meta);
    m.score = st.score * ri_weight(p.ri, l_ri, opts.ri_sigma);
    m.ri = Some(RiEvidence {
        library: l_ri,
        delta,
        spectrum_score: st.score,
    });
    m.score_kind = "stein_cosine";
    m.reverse = st.reverse;
    m.entropy = ps.entropy;
    m.cosine = ps.cosine;
    m.explained = ps.explained;
    m.matched = st.pairs.len();
    m.direct = st.pairs.len();
    m.of = q.spec.mz.len();
    m.pairs = st
        .pairs
        .iter()
        .map(|&(i, j)| PeakPair {
            query_mz: q.spec.mz[i],
            library_mz: spec.mz[j],
            kind: PairKind::Direct,
            frag_df: None,
        })
        .collect();
    m.library_mz = spec.mz;
    m.library_it = spec.it;
    Ok(m)
}
