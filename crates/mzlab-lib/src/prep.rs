//! Query-side preparation and reusable buffers for the pair scores: `Scorer` holds what one query derives alone (entropy weights, sum) and the
//! scratch vectors, so a library scan scores every spectrum without allocating; `scores::pair_scores` and `scores::entropy_from_pairs` are the
//! one-shot forms of the same code (same arithmetic, same order: the numbers are identical bit for bit).

use crate::clean::{weighted, weighted_into};
use crate::frag_tol::FragTol;
use crate::scores::{cosine_from_pairs, match_peaks_into, MatchScratch, PairScores, Spec};
use mzlab_core::entropy::entropy;

/// The buffers of the entropy of the pairs.
#[derive(Default)]
struct EntropyScratch {
    pb: Vec<f64>,
    ia: Vec<bool>,
    ib: Vec<bool>,
    m: Vec<f64>,
}

/// Entropy similarity for given pairs: `1 - (2 S_AB - S_A - S_B) / ln 4`, clipped to [0, 1]; 0 when a spectrum has no intensity.
pub fn entropy_from_pairs(a_it: &[f64], b_it: &[f64], pairs: &[(usize, usize)]) -> f64 {
    if pairs.is_empty() {
        return 0.0;
    }
    let pa = weighted(a_it);
    let ha = entropy(&pa);
    entropy_with_query(
        &pa,
        ha,
        pa.iter().all(|&v| v == 0.0),
        b_it,
        pairs,
        &mut EntropyScratch::default(),
    )
}

/// A query peak below this share of the base peak that no library peak matches counts as noise in `entropy_denoised` (`noise_peak_max` of livelli-1.json).
pub const NOISE_SHARE: f64 = 0.10;

/// The entropy similarity without the weak unmatched peaks of the query (below `NOISE_SHARE` of its base peak): many small random peaks lower the plain
/// score of the right compound. Matched peaks, strong unmatched peaks and the whole library spectrum still count. Evidence for the levels, never the ranking score.
pub fn entropy_denoised(q_it: &[f64], lib_it: &[f64], pairs: &[(usize, usize)]) -> f64 {
    let floor = NOISE_SHARE * q_it.iter().copied().fold(0.0, f64::max);
    let mut matched = vec![None; q_it.len()];
    for &(i, j) in pairs {
        matched[i] = Some(j);
    }
    let mut it = Vec::new();
    let mut kept = Vec::new();
    for (v, m) in q_it.iter().zip(matched) {
        if let Some(j) = m {
            kept.push((it.len(), j));
        } else if *v < floor {
            continue;
        }
        it.push(*v);
    }
    entropy_from_pairs(&it, lib_it, &kept)
}

fn entropy_with_query(
    pa: &[f64],
    ha: f64,
    a_zero: bool,
    b_it: &[f64],
    pairs: &[(usize, usize)],
    s: &mut EntropyScratch,
) -> f64 {
    if pairs.is_empty() || a_zero {
        return 0.0;
    }
    weighted_into(b_it, &mut s.pb);
    let pb = &s.pb;
    // a spectrum with no intensity, or no matched probability mass, shares nothing (the formula alone can give 0.5 or rounding dust)
    if pb.iter().all(|&v| v == 0.0) || pairs.iter().all(|&(i, j)| pa[i] == 0.0 || pb[j] == 0.0) {
        return 0.0;
    }
    s.ia.clear();
    s.ia.resize(pa.len(), false);
    s.ib.clear();
    s.ib.resize(pb.len(), false);
    s.m.clear();
    for &(i, j) in pairs {
        s.m.push((pa[i] + pb[j]) / 2.0);
        s.ia[i] = true;
        s.ib[j] = true;
    }
    s.m.extend(
        pa.iter()
            .enumerate()
            .filter(|(i, _)| !s.ia[*i])
            .map(|(_, v)| v / 2.0),
    );
    s.m.extend(
        pb.iter()
            .enumerate()
            .filter(|(j, _)| !s.ib[*j])
            .map(|(_, v)| v / 2.0),
    );
    (1.0 - (2.0 * entropy(&s.m) - ha - entropy(pb)) / libm::log(4f64)).clamp(0.0, 1.0)
}

/// Scores one query `a` against many library spectra.
pub struct Scorer {
    pa: Vec<f64>,
    ha: f64,
    a_zero: bool,
    sum: f64,
    m: MatchScratch,
    e: EntropyScratch,
}

impl Scorer {
    pub fn new(a: &Spec) -> Scorer {
        let pa = weighted(&a.it);
        let ha = entropy(&pa);
        let a_zero = pa.iter().all(|&v| v == 0.0);
        Scorer {
            pa,
            ha,
            a_zero,
            sum: a.it.iter().sum(),
            m: MatchScratch::default(),
            e: EntropyScratch::default(),
        }
    }

    /// The pairs of the last `score` call.
    pub fn pairs(&self) -> &[(usize, usize)] {
        &self.m.out
    }

    /// All the scores of `a` (the spectrum this scorer was made from) against `b`; `pairs` of the result is empty, read them with `pairs()`.
    pub fn score(&mut self, a: &Spec, b: &Spec, tol: impl Into<FragTol>) -> PairScores {
        match_peaks_into(&a.mz, &a.it, &b.mz, &b.it, tol, &mut self.m);
        let pairs = &self.m.out;
        let entropy = entropy_with_query(&self.pa, self.ha, self.a_zero, &b.it, pairs, &mut self.e);
        let cosine = cosine_from_pairs(&a.it, &b.it, pairs);
        let dot: f64 = pairs.iter().map(|&(i, j)| (a.it[i] * b.it[j]).sqrt()).sum();
        let na = self.sum;
        let nb: f64 = b.it.iter().sum();
        let na_m: f64 = pairs.iter().map(|&(i, _)| a.it[i]).sum();
        let nb_m: f64 = pairs.iter().map(|&(_, j)| b.it[j]).sum();
        let ratio = |d: f64, x: f64, y: f64| {
            if x > 0.0 && y > 0.0 {
                d / (x * y).sqrt()
            } else {
                0.0
            }
        };
        PairScores {
            entropy,
            cosine,
            // forward: all peaks of the query, only the matched ones of the library; reverse: the opposite (NIST naming)
            forward: ratio(dot, na, nb_m),
            reverse: ratio(dot, na_m, nb),
            shared: pairs.len(),
            explained: if na > 0.0 { na_m / na } else { 0.0 },
            pairs: Vec::new(),
        }
    }
}
