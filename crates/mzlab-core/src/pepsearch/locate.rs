//! How sure the site of each variable modification is.
//! Every way to put the same modifications on the same peptide is compared with the spectrum. The probability to find as many ions by chance is
//! binomial, with the `depth` tallest peaks of each 100 m/z window; its inverse, over the sum of all the ways, is the chance of a way (Olsen et al. 2006,
//! 10.1016/j.cell.2006.09.026; Taus et al. 2011, 10.1021/pr200611n).

use super::database::Database;
use super::matching::{fragment_charge, ions, ln_factorials, tallest, Hit, Peaks, Spectrum};
use super::place::{placements, Spot};
use crate::peptide::Site;

/// One modification on one site it can have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SiteChance {
    /// Index in `Settings::variable`.
    pub rule: usize,
    pub site: Site,
    /// From 0 to 1. The chances of the sites of one modification add up to its copies.
    pub chance: f64,
}

const WINDOW: f64 = 100.0;
const DEPTHS: std::ops::RangeInclusive<usize> = 1..=10;

/// ln of the probability to find `k` or more of `n` ions when each is found with probability `p`.
fn ln_tail(n: usize, k: usize, p: f64, factorials: &[f64]) -> f64 {
    if k == 0 {
        return 0.0;
    }
    let term = |i: usize| {
        factorials[n] - factorials[i] - factorials[n - i]
            + i as f64 * libm::log(p)
            + (n - i) as f64 * libm::log1p(-p)
    };
    let top = (k..=n).map(term).fold(f64::NEG_INFINITY, f64::max);
    let sum: f64 = (k..=n).map(|i| libm::exp(term(i) - top)).sum();
    (top + libm::log(sum)).min(0.0)
}

/// The `depth` tallest peaks of each window. `points` come from the tallest.
fn thinned(points: &[(f64, f64)], depth: usize) -> Vec<(f64, f64)> {
    let mut used = std::collections::BTreeMap::new();
    let mut keep = |mz: f64| {
        let n = used.entry((mz / WINDOW) as u32).or_insert(0usize);
        *n += 1;
        *n <= depth
    };
    points.iter().copied().filter(|p| keep(p.0)).collect()
}

impl Database {
    /// The chance of each site of the variable modifications of a target match. Empty for a decoy and for a match without them.
    pub fn site_chances(&self, spectrum: &Spectrum, hit: &Hit) -> Vec<SiteChance> {
        if hit.decoy || hit.spots.is_empty() {
            return vec![];
        }
        let rules: Vec<usize> = hit.spots.iter().map(|s| s.rule).collect();
        let Some(load) = self.loads.iter().find(|l| l.rules == rules) else {
            return vec![];
        };
        let Some(sites) = self.sites_for(hit.peptide, load) else {
            return vec![];
        };
        let mut ways: Vec<Vec<Spot>> = vec![];
        placements(&rules, &sites, |s| ways.push(s.to_vec()));
        let chances = self.way_chances(spectrum, hit, &ways);
        let mut out: Vec<SiteChance> = vec![];
        for (rule, sites) in sites.iter().enumerate() {
            out.extend(sites.iter().map(|site| {
                let spot = Spot { rule, site: *site };
                let holds = ways.iter().zip(&chances).filter(|(w, _)| w.contains(&spot));
                SiteChance {
                    rule,
                    site: *site,
                    chance: holds.map(|(_, c)| c).sum::<f64>().min(1.0),
                }
            }));
        }
        out
    }

    fn way_chances(&self, spectrum: &Spectrum, hit: &Hit, ways: &[Vec<Spot>]) -> Vec<f64> {
        if ways.len() == 1 {
            return vec![1.0];
        }
        let c = self.candidate(hit.peptide);
        let added = self.added();
        let z = fragment_charge(hit.charge);
        let mut mzs: Vec<Vec<f64>> = Vec::with_capacity(ways.len());
        for w in ways {
            let (chain, letters) = c.chain(w, &added, false);
            let mut all = vec![];
            ions(&self.masses, (&chain, &letters), z, |_, _, mz| {
                all.extend(mz)
            });
            mzs.push(all);
        }
        let points = tallest(spectrum);
        let top = points.iter().map(|p| p.0).fold(0.0, f64::max);
        let factorials = ln_factorials(mzs[0].len());
        // the depth that separates the best way most
        let mut chosen: (f64, Vec<f64>) = (f64::NEG_INFINITY, vec![]);
        for depth in DEPTHS {
            let peaks = Peaks::new(thinned(&points, depth), self.settings().fragment);
            let width = 2.0 * self.settings().fragment.at(top / 2.0);
            let p = (depth as f64 * width / WINDOW).clamp(1e-6, 0.5);
            let lns: Vec<f64> = mzs
                .iter()
                .map(|m| {
                    let k = m.iter().filter(|mz| peaks.find(**mz).is_some()).count();
                    -ln_tail(m.len(), k, p, &factorials)
                })
                .collect();
            let best = lns.iter().copied().fold(0.0, f64::max);
            if best > chosen.0 {
                chosen = (best, lns);
            }
        }
        let (best, lns) = chosen;
        let weights: Vec<f64> = lns.iter().map(|l| libm::exp(l - best)).collect();
        let sum: f64 = weights.iter().sum();
        weights.iter().map(|w| w / sum).collect()
    }
}
