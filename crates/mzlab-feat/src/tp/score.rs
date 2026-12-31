//! The score of a product (`tp.link`, parameter `min_score`): how much the best formula of a row that formed looks like a product of the parent. Every row that
//! passed gates 1 and 2 is read, explained by a rule or not: its formulas are those within the elements of the parent (`candidates::formulas_near`), those of
//! the hypotheses on its ion, and those of a product that took a conjugation group (`GROUPS`), which brings elements the parent has not. A row whose best score reaches the threshold is a product (`VIA_FORMULA`), a row below it goes with the unexplained ones, and its
//! formulas stay on it with every part of the score. A row found by an imported list is the choice of the user: it is scored and never taken out.
//!
//! The score is a sum of parts (the logarithm of the odds of a logistic regression, `Scale`): the bonds of the parent to cut to get the heavy atoms of the
//! formula, the oxygens and hydrogens that piece gained or lost, the mass error, the fragments and the neutral losses the MS2 of the row has in common with the
//! one of the parent, the share of that MS2 the formula explains and the M+1/M. Never the retention time: where a product elutes depends on the method.
//! The weights were fitted on public series of one laboratory and checked on a series of another one; how is in `docs/agenti/mzfeat-tp.md`.

use std::collections::{BTreeMap, BTreeSet};

use mzlab_core::composition::isotope_ratios;
use mzlab_core::elements::{parse_formula, Formula};
use mzlab_core::peakq::local_evidence::Support;

use super::candidates::{element_fit, formula_text, formulas_near, limits_of, sub_masses, KEPT};
use super::{
    FitCandidate, LocalTrace, Ranked, TpBlock, ST_CONTROL, ST_TP, ST_UNEXPLAINED, VIA_FORMULA,
    VIA_IMPORTED,
};
use crate::aligned::Aligned;
use crate::evid::producers::Peaks;
use crate::hypo::Hypothesis;

/// The threshold of `flow auto`. On the development series it keeps the number of rows shown of the version before the score and more than doubles the
/// products of the lists of the authors among them; `-2` shows twice as many rows for about a third more of them (`docs/agenti/mzfeat-tp.md`).
pub const SCORE_MIN: f64 = -1.0;
/// The best rows of a run are shown even below the threshold: the share of the scored rows they must stand above, and how many of them at most. Measured on
/// the two public series with the shape of the peak in the score: the best 1 % (at most 20) gave 233 right products in 504 rows on the development series and
/// 10 in 16 on the metabolites, the best 5 % (at most 50) gives 296 in 1,607 and 20 in 56 (#7853, #7810).
const TOP_SHARE: f64 = 0.95;
const TOP_ROWS: usize = 50;
/// Fewest scored rows for that second arm: under this many there is no distribution to stand out from, and a rule alone must not become a product.
const TOP_MIN: usize = 50;
/// Window of a hypothesis on the ion of a row, ppm.
const HYP_PPM: f64 = 5.0;
/// Fragments: tolerance (Da and ppm, the wider), lowest peak over the base peak, distance from the precursor of the last peak read (Da).
const FRAG_DA: f64 = 1.2e-3;
const FRAG_PPM: f64 = 6.0;
/// The groups whose neutral loss the page shows as evidence (no weight in the score).
const LOST: [&str; 2] = ["glucuronide", "sulfate"];
const FRAG_REL: f64 = 0.01;
const FRAG_PREC: f64 = 0.02;

/// What the ranking reads.
pub struct Rank<'a> {
    pub aligned: &'a Aligned,
    pub hyps: &'a [Hypothesis],
    /// Neutral formula of the parent, m/z of its ion and its MS2.
    pub formula: &'a str,
    pub mz: f64,
    pub spec: Option<&'a Peaks>,
    pub polarity: i8,
    /// The formulas of the pieces of the parent by bonds cut (`chem::graph::Mol::pieces`); empty without a structure.
    pub pieces: &'a [Vec<String>],
    /// The MS2 of a row and its observed M+1/M.
    pub spectra: &'a dyn Fn(usize) -> Option<&'a Peaks>,
    pub m1: &'a [Option<f64>],
    pub min_score: f64,
    /// The rows that were members of the family of another row (`Aligned::append_family_ions`), by row; empty = none. They are products only from `min_score`
    /// up: the best of the run is chosen among the other rows alone, so that they never take the place of one of them.
    pub family: &'a [bool],
}

#[path = "score_adducts.rs"]
mod adducts;
#[path = "score_groups.rs"]
mod groups;
#[path = "nitrogen_loss.rs"]
mod nitrogen_loss;
#[path = "score_scale.rs"]
mod weights;

use adducts::Adduct;
use groups::{mass_of_counts, minus, plus, GROUPS, REST_DA, REST_SHARE};
use weights::scale;
pub use weights::Scale;

type Counts = Vec<(String, i64)>;

/// Where a formula of a row comes from: the elements of the parent, a hypothesis alone, or the elements of the parent plus the group `GROUPS[i]`.
#[derive(Clone, Copy, PartialEq)]
enum Via {
    Envelope,
    Hypothesis,
    Group(usize),
}
/// Heavy atoms without oxygen, sorted.
type Skeleton = Vec<(String, i64)>;

fn at(c: &Counts, el: &str) -> i64 {
    c.iter().find(|x| x.0 == el).map_or(0, |x| x.1)
}

fn counts_of(f: &Formula) -> Counts {
    f.iter().map(|(e, n)| (e.clone(), *n as i64)).collect()
}

fn skeleton(c: &Counts) -> Skeleton {
    let mut s: Skeleton = c
        .iter()
        .filter(|x| x.0 != "O" && x.0 != "H" && x.1 > 0)
        .cloned()
        .collect();
    crate::sortc::slice_by(&mut s, |a, b| a.0.cmp(&b.0));
    s
}

/// The pieces of the parent by skeleton: bonds cut, oxygens, hydrogens.
struct Pieces(BTreeMap<Skeleton, Vec<(u8, i64, i64)>>);

impl Pieces {
    fn of(by_cuts: &[Vec<String>]) -> Self {
        let mut m: BTreeMap<Skeleton, Vec<(u8, i64, i64)>> = BTreeMap::new();
        for (k, list) in by_cuts.iter().enumerate() {
            for f in list.iter().filter_map(|t| parse_formula(t).ok()) {
                let c = counts_of(&f);
                m.entry(skeleton(&c))
                    .or_default()
                    .push((k as u8, at(&c, "O"), at(&c, "H")));
            }
        }
        Pieces(m)
    }

    /// The nearest piece with the heavy atoms of `c`: bonds cut, oxygens and hydrogens of `c` minus its own.
    fn nearest(&self, c: &Counts) -> Option<(u8, i32, i32)> {
        let cost = |&(k, o, h): &(u8, i64, i64)| {
            f64::from(k) + (at(c, "O") - o).abs() as f64 + 0.35 * (at(c, "H") - h).abs() as f64
        };
        let near = self.0.get(&skeleton(c))?;
        let best = near.iter().min_by(|a, b| cost(a).total_cmp(&cost(b)))?;
        Some((
            best.0,
            (at(c, "O") - best.1) as i32,
            (at(c, "H") - best.2) as i32,
        ))
    }
}

/// The peaks of an MS2 that count: below the precursor `prec` and above `FRAG_REL` of the base peak, the intensity as its square root.
fn peaks_of(p: &Peaks, prec: f64) -> Vec<(f64, f64)> {
    let top = p.it.iter().copied().fold(0.0, f64::max);
    let mut v: Vec<(f64, f64)> = (p.mz.iter().zip(&p.it))
        .filter(|(m, i)| **m < prec - FRAG_PREC && **i > 0.0 && **i >= FRAG_REL * top)
        .map(|(m, i)| (*m, i.sqrt()))
        .collect();
    crate::sortc::slice_by(&mut v, |a, b| a.0.total_cmp(&b.0));
    v
}

fn near(sorted: &[f64], m: f64) -> bool {
    let tol = FRAG_DA.max(m * FRAG_PPM * 1e-6);
    let k = sorted.partition_point(|&s| s < m - tol);
    sorted.get(k).is_some_and(|&s| s <= m + tol)
}

/// Share of the peaks whose m/z plus `shift` is in `sorted`; `None` without peaks.
fn share(peaks: &[(f64, f64)], sorted: &[f64], shift: f64) -> Option<f64> {
    let all: f64 = peaks.iter().map(|p| p.1).sum();
    let hit: f64 = (peaks.iter().filter(|p| near(sorted, p.0 + shift)))
        .map(|p| p.1)
        .sum();
    (all > 0.0).then(|| hit / all)
}

/// The parts of the score that do not depend on the formula: the MS2 of the row against the one of the parent.
struct Row {
    mz: f64,
    peaks: Vec<(f64, f64)>,
    shared: Option<f64>,
    losses: Option<f64>,
    m1: Option<f64>,
    shape: Option<f64>,
    lost: Option<&'static str>,
}

struct Ranker<'r, 'a> {
    inp: &'r Rank<'a>,
    parent: Formula,
    limits: Counts,
    pieces: Option<Pieces>,
    /// Fragments of the parent, sorted.
    fragments: Vec<f64>,
    /// `GROUPS` read once: name, what it adds, its mass.
    groups: Vec<(&'static str, Counts, f64)>,
    scale: Scale,
    /// The adducts a row is read as: the primary one first (that of the parent), then the others the parent shows (`adducts::shown`).
    adducts: Vec<Adduct>,
}

impl<'r, 'a> Ranker<'r, 'a> {
    fn new(inp: &'r Rank<'a>, adducts: Vec<Adduct>) -> Option<Self> {
        let parent = parse_formula(inp.formula).ok()?;
        let fragments: Vec<f64> = inp
            .spec
            .map(|s| peaks_of(s, inp.mz).into_iter().map(|p| p.0).collect())
            .unwrap_or_default();
        Some(Ranker {
            limits: limits_of(&parent),
            pieces: (!inp.pieces.is_empty()).then(|| Pieces::of(inp.pieces)),
            scale: scale(!inp.pieces.is_empty(), !fragments.is_empty()),
            groups: GROUPS
                .iter()
                .filter_map(|(name, f)| {
                    let c = counts_of(&parse_formula(f).ok()?);
                    let m = mass_of_counts(&c)?;
                    Some((*name, c, m))
                })
                .collect(),
            parent,
            fragments,
            adducts,
            inp,
        })
    }

    /// The shape quality of the peak of a row, when the table carries the quality of its peaks.
    fn shape_of(&self, r: usize) -> Option<f64> {
        let (a, m) = (self.inp.aligned, &self.inp.aligned.meta);
        (m.len() == a.len())
            .then(|| f64::from(m.q_shape[r]))
            .filter(|v| v.is_finite())
    }

    fn row(&self, r: usize) -> Row {
        let mz = self.inp.aligned.mz[r];
        let peaks = (self.inp.spectra)(r).map_or_else(Vec::new, |p| peaks_of(p, mz));
        let of = |shift: f64| {
            (!self.fragments.is_empty())
                .then(|| share(&peaks, &self.fragments, shift))
                .flatten()
        };
        Row {
            shared: of(0.0),
            losses: of(self.inp.mz - mz),
            m1: self.inp.m1.get(r).copied().flatten(),
            shape: self.shape_of(r),
            lost: self.lost(mz, &peaks),
            mz,
            peaks,
        }
    }

    /// What picked the weights: the parent has a structure, the parent has an MS2.
    fn scale_key(&self) -> (bool, bool) {
        (self.pieces.is_some(), !self.fragments.is_empty())
    }

    /// The conjugation group the MS2 of the row loses from its precursor, when one of the groups named in `LOST` does. Evidence only.
    fn lost(&self, mz: f64, peaks: &[(f64, f64)]) -> Option<&'static str> {
        let sorted: Vec<f64> = peaks.iter().map(|p| p.0).collect();
        let seen = |m: f64| near(&sorted, mz - m);
        (LOST.iter().copied()).find(|n| self.groups.iter().any(|(g, _, m)| g == n && seen(*m)))
    }

    /// The formulas a product that took one group of `GROUPS` can have: the rest of the formula within the elements of the parent, the group put back.
    fn conjugates(
        &self,
        neutral: f64,
        mz: f64,
        known: &mut Vec<String>,
        out: &mut Vec<(Counts, f64, Via)>,
    ) {
        let least =
            REST_DA.max(REST_SHARE * mass_of_counts(&counts_of(&self.parent)).unwrap_or(0.0));
        for (i, (_, gc, gm)) in self.groups.iter().enumerate() {
            if neutral - gm < least {
                continue;
            }
            for (c, ppm) in formulas_near(neutral - gm, &self.limits, mz) {
                let full = plus(&c, gc);
                let text = formula_text(&full);
                if !known.contains(&text) {
                    known.push(text);
                    out.push((full, ppm, Via::Group(i)));
                }
            }
        }
    }

    /// The parts of a formula on a row, the share it explains left out. A formula only a hypothesis gives counts as one change of the whole parent; a
    /// conjugate is compared without its group, and the conjugation itself counts as one more change.
    fn parts(&self, c: &Counts, row: &Row, via: Via, k: usize) -> Ranked {
        let group = match via {
            Via::Group(i) => self.groups.get(i),
            _ => None,
        };
        let rest = group.map(|(_, gc, _)| minus(c, gc));
        let own = rest.as_ref().unwrap_or(c);
        let piece = match &self.pieces {
            _ if via == Via::Hypothesis => Some((1, 0, 0)),
            Some(p) => p.nearest(own),
            None => (skeleton(own) == skeleton(&counts_of(&self.parent))).then_some((0, 0, 0)),
        }
        .map(|p| (p.0 + u8::from(group.is_some()), p.1, p.2));
        let expected = isotope_ratios(c).0;
        let seen = |m: f64| row.peaks.iter().any(|p| near(&[p.0], row.mz - m));
        let oxide = nitrogen_loss::of(c, &self.parent, seen);
        // the MS2 of a row seen as another adduct than the parent's is not compared with the one of the parent
        let same = k == 0;
        Ranked {
            score: 0.0,
            cuts: piece.map(|p| p.0),
            d_o: piece.map_or(0, |p| p.1),
            d_h: piece.map_or(0, |p| p.2),
            shared: row.shared.filter(|_| same),
            losses: row.losses.filter(|_| same),
            explained: None,
            m1: row.m1.filter(|_| expected > 0.0).map(|r| r / expected),
            shape: row.shape,
            group: group.map(|(name, _, _)| (*name).to_string()),
            loss: row.lost.or(oxide).map(str::to_string),
            adduct: self.adduct_name(k),
        }
    }

    /// The adduct of a row's formula when it is not the plain ion of the polarity (evidence of the row), else None.
    fn adduct_name(&self, k: usize) -> Option<String> {
        let a = self.adducts.get(k)?;
        (a.name != adducts::plain(self.inp.polarity)).then(|| a.name.to_string())
    }

    fn explained(&self, c: &Counts, row: &Row, adduct: Option<&str>) -> Option<f64> {
        let z = i32::from(self.inp.polarity.signum());
        if row.peaks.is_empty() || adduct.is_some() {
            return None;
        }
        share(&row.peaks, &sub_masses(&ion_text(c, z), z)?, 0.0)
    }

    /// The best `KEPT` formulas of a row by score, then by mass error.
    fn best(&self, r: usize) -> Vec<FitCandidate> {
        let row = self.row(r);
        let z = i32::from(self.inp.polarity.signum());
        let mut all: Vec<(f64, Counts, f64, Ranked)> = Vec::new();
        for (c, ppm, via, a) in self.formulas(row.mz) {
            let k = self.parts(&c, &row, via, a);
            all.push((self.scale.before(&k, ppm), c, ppm, k));
        }
        let order = |a: &(f64, Counts, f64, Ranked), b: &(f64, Counts, f64, Ranked)| {
            b.0.total_cmp(&a.0).then(a.2.abs().total_cmp(&b.2.abs()))
        };
        crate::sortc::slice_by(&mut all, order);
        // the share explained adds between -0.6 and 0.4 of its weight: a formula this far behind the best cannot come back
        let first = all.first().map_or(0.0, |x| x.0);
        all.retain(|x| x.0 >= first - self.scale.explained.abs());
        for x in &mut all {
            x.3.explained = self.explained(&x.1, &row, x.3.adduct.as_deref());
            x.0 = self.scale.with_explained(x.0, x.3.explained);
            x.3.score = x.0;
        }
        crate::sortc::slice_by(&mut all, order);
        all.truncate(KEPT);
        all.into_iter()
            .map(|(_, c, ppm, k)| {
                let neutral_formula = formula_text(&c);
                let fit = element_fit(
                    &self.parent,
                    &parse_formula(&neutral_formula).unwrap_or_default(),
                );
                let ion_formula = k
                    .adduct
                    .as_deref()
                    .and_then(|n| self.adducts.iter().find(|a| a.name == n))
                    .and_then(|a| a.ion_text(&c))
                    .unwrap_or_else(|| ion_text(&c, z));
                FitCandidate {
                    ion_formula,
                    neutral_formula,
                    ppm,
                    element_fit: fit,
                    ms2_explained: k.explained,
                    isotope_fit: None,
                    total: fit + k.explained.unwrap_or(0.0),
                    ranked: Some(k),
                }
            })
            .collect()
    }
}

/// The formula of the ion with `z` hydrogens more.
fn ion_text(c: &Counts, z: i32) -> String {
    let with = |x: &(String, i64)| {
        (
            x.0.clone(),
            if x.0 == "H" { x.1 + i64::from(z) } else { x.1 },
        )
    };
    formula_text(&c.iter().map(with).collect::<Vec<_>>())
}

/// The rows shown as products: those from `min_score` up, plus the best of the run when they stand out from the rest of it (`TOP_SHARE` of the scored rows,
/// at most `TOP_ROWS`). The second arm is what carries the threshold from one kind of study to another: a series whose evidence is weaker everywhere, such as
/// metabolites without an MS2 of the parent, still gives its shortlist instead of an empty table. `hidden` are the scores of rows that only the flat-signal cells
/// of the references took out (`RoleCounts::flat_rows`): they stand in the distribution the share is taken from and are never shown, so that reading a flat
/// signal in the blank and the t0 (#9380) takes background out of the table without shortening the list of the best rows (#10146).
fn shown_rows(scores: &[(usize, f64)], min_score: f64, hidden: &[f64]) -> BTreeSet<usize> {
    let mut out: BTreeSet<usize> = scores
        .iter()
        .filter(|(_, s)| *s >= min_score)
        .map(|(r, _)| *r)
        .collect();
    if scores.len() + hidden.len() < TOP_MIN {
        return out;
    }
    let mut sorted: Vec<f64> = scores
        .iter()
        .map(|(_, s)| *s)
        .chain(hidden.iter().copied())
        .collect();
    crate::sortc::slice_by(&mut sorted, |a, b| a.total_cmp(b));
    let Some(cut) = quantile(&sorted, TOP_SHARE) else {
        return out;
    };
    let mut top: Vec<&(usize, f64)> = scores.iter().filter(|(_, s)| *s >= cut).collect();
    crate::sortc::slice_by(&mut top, |a, b| b.1.total_cmp(&a.1));
    out.extend(top.iter().take(TOP_ROWS).map(|(r, _)| *r));
    out
}

/// The value at the share `q` of `sorted` (ascending), `None` when it is empty.
fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    let last = sorted.len().checked_sub(1)?;
    Some(sorted[((last as f64) * q).round() as usize])
}

impl TpBlock {
    /// Scores the rows that formed and says which are products (see the module header). Nothing is done for a parent whose formula cannot be read or whose
    /// products are not searched as the protonated or deprotonated ion.
    pub fn rank(&mut self, inp: &Rank) {
        self.rank_with_support(inp, &[]);
    }

    /// Keep candidate scores for inspection, including rows ineligible for
    /// automatic promotion. Missing evidence does not change eligibility.
    pub fn rank_with_support(&mut self, inp: &Rank, support: &[Support]) {
        let plain = adducts::plain(inp.polarity);
        // the adduct the hypotheses were made as; a parent that is an ion keeps no ranking
        let primary = inp.hyps.first().map_or(plain, |h| h.adduct);
        if mzlab_core::adduct_table::BARE_IONS.contains(&primary) {
            return;
        }
        let Some(parent) = parse_formula(inp.formula).ok() else {
            return;
        };
        let adducts = adducts::shown(
            inp.aligned,
            self.parent_row as usize,
            &parent,
            primary,
            (inp.polarity, self.params.isf_rt),
        );
        if adducts.is_empty() {
            return;
        }
        let Some(ranker) = Ranker::new(inp, adducts) else {
            return;
        };
        self.clear_review();
        self.fit_candidates.clear();
        self.scale = Some(ranker.scale_key());
        let mut scores: Vec<(usize, f64)> = Vec::new();
        let mut best: Vec<(usize, String, Option<String>)> = Vec::new();
        for r in 0..self.status.len() {
            if self.status[r] != ST_TP && self.status[r] != ST_UNEXPLAINED {
                continue;
            }
            let c = ranker.best(r);
            if let Some(k) = c.first().and_then(|x| x.ranked.as_ref()) {
                scores.push((r, k.score));
            }
            if let Some(x) = c.first() {
                let adduct = x.ranked.as_ref().and_then(|k| k.adduct.clone());
                best.push((r, x.neutral_formula.clone(), adduct));
            }
            if !c.is_empty() {
                self.fit_candidates.push((r as u32, c));
            }
        }
        // one compound seen as two adducts is one product: the strongest row counts, the other keeps its formula as evidence
        let one = adducts::merged(&best, inp.aligned, self.params.isf_rt, |r| {
            self.via[r] & !VIA_FORMULA == 0
        });
        scores.retain(|(r, _)| !one.contains(r));
        scores.retain(|(r, _)| support.get(*r) != Some(&Support::NoProminence));
        let own = |r: usize| !inp.family.get(r).copied().unwrap_or(false);
        let alone: Vec<(usize, f64)> = scores.iter().copied().filter(|x| own(x.0)).collect();
        let hidden: Vec<f64> = self.roles.as_ref().map_or_else(Vec::new, |c| {
            let rows = c.flat_rows.iter().map(|&r| r as usize);
            let ranked = rows.filter(|&r| r < self.status.len() && self.status[r] == ST_CONTROL);
            ranked
                .filter_map(|r| ranker.best(r).first()?.ranked.as_ref().map(|k| k.score))
                .collect()
        });
        let mut shown = shown_rows(&alone, inp.min_score, &hidden);
        shown.extend(
            scores
                .iter()
                .filter(|(r, s)| !own(*r) && *s >= inp.min_score)
                .map(|(r, _)| *r),
        );
        for r in 0..self.status.len() {
            if self.status[r] != ST_TP && self.status[r] != ST_UNEXPLAINED {
                continue;
            }
            if shown.contains(&r) {
                self.status[r] = ST_TP;
                self.via[r] |= VIA_FORMULA;
            } else if self.via[r] & VIA_IMPORTED == 0 {
                self.status[r] = ST_UNEXPLAINED;
                if support.get(r) == Some(&Support::NoProminence) {
                    self.via[r] = (self.via[r] & !VIA_FORMULA) | crate::tp_block::VIA_NO_PROMINENCE;
                }
            }
        }
    }

    /// The score of a row, when it was ranked.
    pub fn score_of(&self, row: usize) -> Option<f64> {
        Some(self.fit_of(row).first()?.ranked.as_ref()?.score)
    }
}

#[path = "score_traces.rs"]
mod traces;

#[cfg(test)]
#[path = "score_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "score_adducts_tests.rs"]
mod adduct_tests;
