//! Fragments shared across the study (#9481): a formula gains when the sub-formulas it gives to its peaks are also expected under other features (the
//! idea of ZODIAC, doi:10.1038/s42256-020-00234-6, one pass instead of Gibbs sampling; own code).

use std::collections::HashMap;

use crate::sortc::SortC;

/// Features of another m/z expected to hold a fragment for it to count in full.
const FULL: f64 = 3.0;
/// Features this close in m/z (relative) are one compound seen twice: they do not support each other.
const SAME_MZ: f64 = 5e-6;

/// One feature: its m/z and, per candidate, the share of the score and the fragments (sub-formula, share of the intensity).
pub(super) struct Seen {
    pub mz: f64,
    pub cands: Vec<(f64, Vec<(String, f64)>)>,
}

/// Fragment to the expected number of candidates of one feature that hold it: the sum of their shares.
fn expected(f: &Seen) -> HashMap<&str, f64> {
    let mut m = HashMap::new();
    for (share, frags) in &f.cands {
        let mut seen: Vec<&str> = frags.iter().map(|x| x.0.as_str()).collect();
        seen.sortc_by(|a, b| a.cmp(b));
        seen.dedup();
        for x in seen {
            *m.entry(x).or_insert(0.0) += share;
        }
    }
    m
}

/// The bonus of every candidate of every feature, from 0 (nothing shared) to 1 (every peak explained by a fragment three other features have).
pub(super) fn bonus(all: &[Seen]) -> Vec<Vec<f64>> {
    let own: Vec<HashMap<&str, f64>> = all.iter().map(expected).collect();
    let mut total: HashMap<&str, f64> = HashMap::new();
    for m in &own {
        for (&x, v) in m {
            *total.entry(x).or_insert(0.0) += v;
        }
    }
    let mut by_mz: Vec<usize> = (0..all.len()).collect();
    by_mz.sortc_by(|&a, &b| all[a].mz.total_cmp(&all[b].mz).then(a.cmp(&b)));
    all.iter()
        .map(|f| {
            let lo = by_mz.partition_point(|&k| all[k].mz < f.mz * (1.0 - SAME_MZ));
            let twins: Vec<usize> = by_mz[lo..]
                .iter()
                .copied()
                .take_while(|&k| all[k].mz <= f.mz * (1.0 + SAME_MZ))
                .collect();
            let others = |x: &str| {
                let here: f64 = twins.iter().filter_map(|&k| own[k].get(x)).sum();
                (total.get(x).copied().unwrap_or(0.0) - here).max(0.0)
            };
            f.cands
                .iter()
                .map(|(_, frags)| {
                    frags
                        .iter()
                        .map(|(x, w)| w * (others(x) / FULL).min(1.0))
                        .sum()
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
