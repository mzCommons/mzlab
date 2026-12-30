//! Which of the possible structures of a product (`tp_products`) its MS2 speaks for. Every structure is cut into pieces (`fragment_tree`); a peak costs the
//! cheapest piece that explains it, by the kinds of the bonds cut and the hydrogens moved. The spectrum of the parent is read both ways: a piece of the
//! product costs less when the parent shows it without the change, and each peak of the parent asks the structure where the same piece of the product went.
//! The scores become probabilities. The costs (`tp_rank_weights`) were fitted by conditional likelihood on pairs of standards of MassBank one change apart.

use std::collections::BTreeMap;

use crate::sortc::SortC;
use mzlab_core::elements;

use super::fragment_tree::FragmentTree;
use super::graph::Mol;
use super::tp_products::Product;

#[path = "tp_rank_weights.rs"]
mod weights;
use weights::Weights;

const SHIFT: i32 = 4;
/// Peaks used of each spectrum, and the least height, % of the base peak.
const MAX_PEAKS: usize = 60;
const MIN_REL: f64 = 1.0;
/// Log odds against a structure with a group that does not last. Set by hand: a library of standards holds only stable compounds and would teach more.
const UNSTABLE: f64 = 2.0;
/// Probability that gives an answer, and the share of probability the structures kept hold together.
pub const SURE: f64 = 0.9;
pub const KEPT: f64 = 0.95;
/// Two probabilities this close are one.
const TIE: f64 = 0.999;

/// What the peaks were measured with: accurate mass, or unit resolution, where only the zone is ever told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    High,
    Unit,
}

impl Resolution {
    fn window(self, mz: f64) -> f64 {
        match self {
            Resolution::High => 0.002 + mz * 5e-6,
            Resolution::Unit => 0.3,
        }
    }
    /// Two measured masses compared: twice the window, but a unit window is wide enough as it is.
    fn between(self, mz: f64) -> f64 {
        match self {
            Resolution::High => 2.0 * self.window(mz),
            Resolution::Unit => self.window(mz),
        }
    }
    fn weights(self) -> &'static Weights {
        match self {
            Resolution::High => &weights::HIGH,
            Resolution::Unit => &weights::UNIT,
        }
    }
    /// Peaks this close in one spectrum are one, and nothing this near below the precursor counts.
    fn merge(self, mz: f64) -> (f64, f64) {
        match self {
            Resolution::High => (f64::max(0.002, mz * 5e-6), 0.5),
            Resolution::Unit => (0.3, 1.5),
        }
    }
}

/// The two spectra as `(m/z, intensity)`; `parent` may be empty.
pub struct Spectra<'a> {
    pub product: &'a [(f64, f64)],
    pub parent: &'a [(f64, f64)],
    pub positive: bool,
    pub resolution: Resolution,
}

/// The peaks that count, by m/z, with their height as a share of the highest.
fn used(peaks: &[(f64, f64)], precursor: f64, res: Resolution) -> Vec<(f64, f64)> {
    let mut all: Vec<(f64, f64)> = peaks
        .iter()
        .copied()
        .filter(|p| p.0.is_finite() && p.1.is_finite() && p.0 > 0.0 && p.1 > 0.0)
        .collect();
    all.sortc_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let top = all.iter().map(|p| p.1).fold(0.0, f64::max);
    // sum of m/z times height, sum of heights, highest, last m/z
    let mut joined: Vec<[f64; 4]> = vec![];
    for (mz, i) in all {
        match joined.last_mut().filter(|j| mz - j[3] <= res.merge(mz).0) {
            Some(j) => *j = [j[0] + mz * i, j[1] + i, j[2].max(i), mz],
            None => joined.push([mz * i, i, i, mz]),
        }
    }
    let below = precursor - res.merge(precursor).1;
    let mut out: Vec<(f64, f64)> = joined
        .iter()
        .map(|j| (j[0] / j[1], j[2] / top))
        .filter(|p| p.1 * 100.0 >= MIN_REL && p.0 < below)
        .collect();
    out.sortc_by(|a, b| b.1.total_cmp(&a.1).then(a.0.total_cmp(&b.0)));
    out.truncate(MAX_PEAKS);
    out.sortc_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// The peaks of `sorted` within `w` of `mz`, as a range of indices.
fn within(sorted: &[(f64, f64)], mz: f64, w: f64) -> std::ops::Range<usize> {
    let from = sorted.partition_point(|p| p.0 < mz - w);
    let more = sorted[from..].partition_point(|p| p.0 <= mz + w);
    from..from + more
}

/// The probability of each structure, in the order of `products`; equal shares when the spectrum has nothing to say.
pub fn probabilities(products: &[Product], parent: &Mol, spectra: &Spectra) -> Vec<f64> {
    read(products, parent, spectra).p
}

/// The spectra read against every structure.
pub struct Reading {
    /// The probability of each structure.
    pub p: Vec<f64>,
    /// The peaks used, `(m/z, share of the highest)`: those of the product first, then those of the parent.
    pub peaks: Vec<(f64, f64)>,
    /// How many of `peaks` are of the product.
    pub own: usize,
    /// Per structure, what each of `peaks` adds to its log odds.
    says: Vec<Vec<f64>>,
    /// Per structure, the cheapest piece for each of `peaks`, when it is likelier than a peak nobody explains.
    pieces: Vec<Vec<Option<Best>>>,
}

impl Reading {
    /// What each peak says for the structures of `group` against the others, in log odds, each side averaged by its probabilities; zeros when there are no others.
    pub fn speaks_for(&self, group: &[bool]) -> Vec<f64> {
        let mean = |side: bool| {
            let of = |i: &usize| group[*i] == side;
            let all: f64 = (0..self.p.len()).filter(of).map(|i| self.p[i]).sum();
            let at = |k: usize| -> f64 {
                let one = |i: usize| self.p[i] / all * self.says[i][k];
                (0..self.p.len()).filter(of).map(one).sum()
            };
            (all > 0.0).then(|| (0..self.peaks.len()).map(at).collect::<Vec<f64>>())
        };
        match (mean(true), mean(false)) {
            (Some(a), Some(b)) => a.iter().zip(&b).map(|(x, y)| x - y).collect(),
            _ => vec![0.0; self.peaks.len()],
        }
    }

    /// The most any one peak sets two of the structures of `group` apart, in log odds: 0 when no peak tells them.
    pub fn spread(&self, group: &[bool]) -> f64 {
        let kept: Vec<&Vec<f64>> = (0..self.p.len())
            .filter(|i| group[*i])
            .map(|i| &self.says[i])
            .collect();
        (0..self.peaks.len())
            .map(|k| {
                let at = kept.iter().map(|s| s[k]);
                at.clone().fold(f64::NEG_INFINITY, f64::max) - at.fold(f64::INFINITY, f64::min)
            })
            .fold(0.0, |a, d| if d.is_finite() { a.max(d) } else { a })
    }
}

/// `probabilities`, with what each peak said.
pub fn read(products: &[Product], parent: &Mol, spectra: &Spectra) -> Reading {
    let res = spectra.resolution;
    let ion = |m: &Mol| {
        let one = |a: &super::graph::Atom| elements::mass_of(&a.el).unwrap_or(0.0);
        let h = elements::mass_of("H").unwrap_or(0.0);
        m.atoms
            .iter()
            .map(|a| one(a) + f64::from(a.h) * h)
            .sum::<f64>()
            + if spectra.positive { 1.0 } else { -1.0 } * elements::PROTON
    };
    let first = products.first().map_or(0.0, |p| ion(&p.graph));
    let sheet = Sheet {
        own: used(spectra.product, first, res),
        parent: used(spectra.parent, ion(parent), res),
        positive: spectra.positive,
        res,
        w: res.weights(),
    };
    let (says, pieces): (Vec<Vec<f64>>, Vec<_>) = products.iter().map(|p| sheet.says(p)).unzip();
    let own = sheet.own.len();
    let scores: Vec<f64> = products
        .iter()
        .zip(&says)
        .map(|(p, s)| {
            let of = |x: &[f64]| x.iter().sum::<f64>();
            of(&s[..own]) + of(&s[own..]) - if p.unstable { UNSTABLE } else { 0.0 }
        })
        .collect();
    let top = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let p: Vec<f64> = scores.iter().map(|s| libm::exp(s - top)).collect();
    let sum: f64 = p.iter().sum();
    Reading {
        p: p.iter().map(|x| x / sum).collect(),
        peaks: [sheet.own, sheet.parent].concat(),
        own,
        says,
        pieces,
    }
}

#[path = "tp_rank_pieces.rs"]
mod pieces;
use pieces::Best;
pub use pieces::Piece;

#[path = "tp_next_ions.rs"]
mod next_ions;
pub use next_ions::{telling_ions, Ion};

/// The two cleaned spectra and the costs to read them with.
struct Sheet {
    own: Vec<(f64, f64)>,
    parent: Vec<(f64, f64)>,
    positive: bool,
    res: Resolution,
    w: &'static Weights,
}

impl Sheet {
    /// What each peak adds to the log odds of `p`, and the piece that explains it: those of the product, then those of the parent.
    fn says(&self, p: &Product) -> (Vec<f64>, Vec<Option<Best>>) {
        let Some((own, theirs)) = self.costs(p, |_, _| {}) else {
            let n = self.own.len() + self.parent.len();
            return (vec![0.0; n], vec![None; n]);
        };
        let mut out = self.weigh(&self.own, &own, &self.w.product);
        out.extend(self.weigh(&self.parent, &theirs, &self.w.parent));
        let held = |list: Vec<Best>, floor| list.into_iter().map(move |b| b.likely(floor));
        let named = held(own, self.w.product.floor).chain(held(theirs, self.w.parent.floor));
        (out, named.collect())
    }

    /// The cheapest piece of `p` for each peak of the product and of the parent; `ion` gets the m/z and the cost of every ion `p` can give.
    fn costs(&self, p: &Product, mut ion: impl FnMut(f64, f64)) -> Option<(Vec<Best>, Vec<Best>)> {
        let kinds: Vec<u8> = (0..p.graph.bonds.len())
            .map(|k| kind(&p.graph, k))
            .collect();
        let tree = FragmentTree::of(&p.graph, |k| weights::PRIOR[kinds[k] as usize])?;
        let w = self.w;
        let h = elements::mass_of("H").unwrap_or(0.0);
        let proton = if self.positive { 1.0 } else { -1.0 } * elements::PROTON;
        let mut own = vec![Best::NONE; self.own.len()];
        let mut theirs = vec![Best::NONE; self.parent.len()];
        tree.each_piece(|piece| {
            let gain: f64 = (0..p.gain.len())
                .filter(|i| (piece.atoms >> i) & 1 == 1)
                .map(|i| p.gain[i])
                .sum();
            let changed = gain.abs() > 0.01;
            let cuts = piece
                .cut
                .iter()
                .map(|b| w.cut[kinds[*b as usize] as usize])
                .sum::<f64>()
                + f64::from(piece.rings) * w.ring;
            for moved in -SHIFT..=SHIFT {
                let mz = piece.mass + proton + f64::from(moved) * h;
                let window = self.res.window(mz);
                let radical = piece.odd ^ (moved.rem_euclid(2) == 1);
                let cost = cuts
                    + w.hydrogens[(moved + SHIFT) as usize]
                    + if radical { w.radical } else { 0.0 };
                ion(mz, cost);
                for i in within(&self.own, mz, window) {
                    let c =
                        cost + self.met(&w.product, self.own[i].0, -gain, changed, &self.parent);
                    own[i].meet(c, piece, moved, self.own[i].0 - mz);
                }
                for i in within(&self.parent, mz - gain, window) {
                    let c = cost + self.met(&w.parent, self.parent[i].0, gain, changed, &self.own);
                    theirs[i].meet(c, piece, moved, self.parent[i].0 - (mz - gain));
                }
            }
        });
        Some((own, theirs))
    }

    /// The cost of what the other spectrum shows at the mass of the same piece there (`mz + shift`) and at the same mass.
    fn met(
        &self,
        r: &weights::Role,
        mz: f64,
        shift: f64,
        changed: bool,
        other: &[(f64, f64)],
    ) -> f64 {
        if self.parent.is_empty() {
            return self.w.no_parent;
        }
        let at = |m: f64| !within(other, m, self.res.between(m)).is_empty();
        match (changed, at(mz + shift)) {
            (false, true) => 0.0,
            (false, false) => r.absent,
            (true, there) => match (there, at(mz)) {
                (true, false) => 0.0,
                (true, true) => r.changed_both,
                (false, true) => r.changed_same_only,
                (false, false) => r.changed_absent,
            },
        }
    }

    /// The log likelihood ratio of the peaks: what a cost says over a peak nobody explains, by height, mass and number of peaks.
    fn weigh(&self, peaks: &[(f64, f64)], costs: &[Best], r: &weights::Role) -> Vec<f64> {
        let floor = 1.0 / (1.0 + libm::exp(-r.floor));
        let count = self.w.count_exp * libm::log(peaks.len().max(1) as f64 / 20.0);
        peaks
            .iter()
            .zip(costs)
            .map(|(&(mz, rel), best)| {
                let c = best.cost;
                if !c.is_finite() {
                    return 0.0;
                }
                let explained = floor + (1.0 - floor) * libm::exp(-c.max(0.0));
                let weight = r.weight
                    + r.height_exp * libm::log(rel.max(1e-3))
                    + r.mass_exp * libm::log(mz / 200.0)
                    + count;
                libm::exp(weight) * (libm::log(explained) - libm::log(floor))
            })
            .collect()
    }
}

/// The kind of a bond, an index of `weights::PRIOR`.
fn kind(m: &Mol, k: usize) -> u8 {
    let b = &m.bonds[k];
    let rank = |i: usize| {
        let els = ["C", "N", "O", "S", "P"];
        els.iter()
            .position(|e| *e == m.atoms[i].el)
            .unwrap_or(els.len())
    };
    let (x, y) = if rank(b.a) > rank(b.b) {
        (b.b, b.a)
    } else {
        (b.a, b.b)
    };
    let (ex, ey) = (m.atoms[x].el.as_str(), m.atoms[y].el.as_str());
    let orders = |i: usize| m.adj[i].iter().map(|&(j, k)| (j, m.bonds[k].order));
    let flat = |i: usize| orders(i).any(|x| x.1 > 1.25);
    let acyl =
        |i: usize| !m.atoms[i].arom && orders(i).any(|(j, o)| o > 1.75 && m.atoms[j].el != "C");
    let side = |i: usize| match (acyl(i), flat(i)) {
        (true, _) => 1,
        (_, true) => 2,
        _ => 0,
    };
    if b.order > 2.5 {
        return 25;
    }
    if b.order > 1.75 {
        return match (ex, ey) {
            ("C", "C") => 22,
            ("C", "O") => 23,
            ("O", "S" | "P") => 26,
            _ => 24,
        };
    }
    if b.order > 1.25 {
        return if ex == "C" && ey == "C" { 20 } else { 21 };
    }
    match (ex, ey) {
        ("C", "C") => u8::from(flat(x)) + u8::from(flat(y)),
        ("C", "N") => 3 + side(x),
        ("C", "O") => 6 + side(x),
        ("C", "S") => 9 + u8::from(flat(x)),
        ("C", "F") => 11,
        ("C", "Cl") => 12,
        ("C", "Br" | "I") => 13,
        ("N", "N") => 14,
        ("N", "O") => 15,
        ("O" | "N", "S") => 16,
        ("O", "P") => 17,
        (_, "P") | ("P", _) => 18,
        _ => 19,
    }
}

/// What the probabilities allow to say.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// `structure` (one structure), `zone` (one part of the molecule) or `open`.
    pub says: &'static str,
    /// The structure it speaks for, the most probable one.
    pub best: usize,
    /// The atoms of the parent in the zone, and its probability; the zone of the best structure also when nothing is said.
    pub zone: Vec<usize>,
    pub zone_probability: f64,
    /// The zones the change could sit in: with one alone the zone says nothing.
    pub zones: usize,
    /// The structures in the zone.
    pub in_zone: Vec<bool>,
    /// Structures that together hold `KEPT` of the probability, ties included: the others are excluded.
    pub kept: Vec<bool>,
}

/// The answer: a structure at `SURE` or more (never at unit resolution), else a zone at `SURE` or more when the change could sit in another one.
pub fn answer(products: &[Product], parent: &Mol, p: &[f64], res: Resolution) -> Option<Answer> {
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sortc_by(|a, b| p[*b].total_cmp(&p[*a]).then(a.cmp(b)));
    let best = *order.first()?;
    let (mut held, mut least) = (0.0, 0.0);
    for &i in &order {
        if held >= KEPT {
            break;
        }
        held += p[i];
        least = p[i];
    }
    let zone_of = zones(parent, products);
    let mut mass: BTreeMap<usize, f64> = BTreeMap::new();
    for (x, q) in products.iter().zip(p) {
        *mass.entry(zone_of[x.atoms[0]]).or_default() += q;
    }
    let (&top, &sum) = mass
        .iter()
        .max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0)))?;
    let says = if res == Resolution::High && p[best] >= SURE {
        "structure"
    } else if mass.len() > 1 && sum >= SURE {
        "zone"
    } else {
        "open"
    };
    let zone = (0..zone_of.len()).filter(|i| zone_of[*i] == top).collect();
    Some(Answer {
        says,
        best,
        zone,
        zone_probability: sum,
        zones: mass.len(),
        in_zone: products
            .iter()
            .map(|x| zone_of[x.atoms[0]] == top)
            .collect(),
        kept: p.iter().map(|x| *x >= least * TIE).collect(),
    })
}

/// The zone of each atom of the parent: a ring system with its substituents of one atom, or a chain between rings. Zones that share a structure are one.
pub(super) fn zones(m: &Mol, products: &[Product]) -> Vec<usize> {
    fn root(g: &[usize], mut i: usize) -> usize {
        while g[i] != i {
            i = g[i];
        }
        i
    }
    let ring = m.ring_bonds();
    let mut in_ring = vec![false; m.atoms.len()];
    for (b, _) in m.bonds.iter().zip(&ring).filter(|x| *x.1) {
        in_ring[b.a] = true;
        in_ring[b.b] = true;
    }
    let mut g: Vec<usize> = (0..m.atoms.len()).collect();
    let mut join = |a: usize, b: usize| {
        let (a, b) = (root(&g, a), root(&g, b));
        g[a.max(b)] = a.min(b);
    };
    for (b, r) in m.bonds.iter().zip(&ring) {
        let end = m.adj[b.a].len().min(m.adj[b.b].len()) == 1;
        if *r || end || !(in_ring[b.a] || in_ring[b.b]) {
            join(b.a, b.b);
        }
    }
    for p in products {
        for a in &p.atoms[1..] {
            join(p.atoms[0], *a);
        }
    }
    (0..g.len()).map(|i| root(&g, i)).collect()
}

#[cfg(test)]
#[path = "tp_rank_tests.rs"]
mod tests;
