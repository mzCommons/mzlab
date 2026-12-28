//! Which piece of a structure explains a peak: the cheapest one, kept while `Sheet::costs` runs over them, and named only when it is likelier than a
//! peak that nobody explains. The piece speaks of the product; for a peak of the parent it is the same piece before the change.

use std::collections::BTreeMap;

use mzlab_core::elements::Formula;

use super::super::fragment_tree;
use super::super::tp_products::Product;
use super::{Reading, Spectra};

/// The cheapest piece found so far for one peak.
#[derive(Debug, Clone, Copy)]
pub(super) struct Best {
    pub cost: f64,
    atoms: u128,
    moved: i32,
    cuts: usize,
    /// Measured minus expected m/z.
    error: f64,
}

impl Best {
    pub(super) const NONE: Best = Best {
        cost: f64::INFINITY,
        atoms: 0,
        moved: 0,
        cuts: 0,
        error: 0.0,
    };

    pub(super) fn meet(&mut self, cost: f64, piece: &fragment_tree::Piece, moved: i32, error: f64) {
        if cost < self.cost {
            *self = Best {
                cost,
                atoms: piece.atoms,
                moved,
                cuts: piece.cut.len(),
                error,
            };
        }
    }

    /// The piece when the peak more likely comes from it than from nothing: `floor` is the log odds of a peak nobody explains.
    pub(super) fn likely(self, floor: f64) -> Option<Best> {
        let noise = 1.0 / (1.0 + libm::exp(-floor));
        ((1.0 - noise) * libm::exp(-self.cost.max(0.0)) >= noise).then_some(self)
    }
}

/// The piece of a structure that explains one peak.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Positions of its atoms in the SMILES of the structure, in order.
    pub atoms: Vec<usize>,
    /// The formula of the ion, its charge left out.
    pub formula: Formula,
    /// Hydrogens gained (or lost, below zero) when the bonds were cut, the proton of the charge left out.
    pub hydrogens: i32,
    /// Bonds cut.
    pub cuts: usize,
    /// Measured minus expected m/z.
    pub error: f64,
}

impl Reading {
    /// What each peak says for structure `i` against the plain average of all the others, in log odds. The average is not weighted by the probabilities:
    /// a peak that ruled the others out must show, also when what is left cannot be told apart.
    pub fn over_the_rest(&self, i: usize) -> Vec<f64> {
        let rest = self.p.len().saturating_sub(1);
        let mean = |k: usize| -> f64 {
            let all: f64 = (0..self.p.len()).map(|j| self.says[j][k]).sum();
            (all - self.says[i][k]) / rest as f64
        };
        let one = |k: usize| {
            if rest == 0 {
                0.0
            } else {
                self.says[i][k] - mean(k)
            }
        };
        (0..self.peaks.len()).map(one).collect()
    }

    /// The piece of structure `i` that explains peak `k`, when one does.
    pub fn piece(&self, products: &[Product], s: &Spectra, i: usize, k: usize) -> Option<Piece> {
        let (p, best) = (&products[i], self.pieces[i][k]?);
        let inside = |a: usize| (best.atoms >> a) & 1 == 1;
        let mut count: BTreeMap<String, i64> = BTreeMap::new();
        *count.entry("H".into()).or_default() +=
            i64::from(best.moved) + if s.positive { 1 } else { -1 };
        for (a, atom) in p.graph.atoms.iter().enumerate().filter(|x| inside(x.0)) {
            *count.entry(atom.el.clone()).or_default() += 1;
            *count.entry("H".into()).or_default() += i64::from(atom.h);
            // the same piece of the parent lacks what the change added
            for (el, n) in p.gained[a].iter().filter(|_| k >= self.own) {
                *count.entry(el.clone()).or_default() -= n;
            }
        }
        let formula: Option<Formula> = count
            .into_iter()
            .filter(|x| x.1 != 0)
            .map(|(el, n)| u64::try_from(n).ok().map(|n| (el, n)))
            .collect();
        Some(Piece {
            atoms: (0..p.written.len())
                .filter(|at| inside(p.written[*at] as usize))
                .collect(),
            formula: formula?,
            hydrogens: best.moved,
            cuts: best.cuts,
            error: best.error,
        })
    }
}
