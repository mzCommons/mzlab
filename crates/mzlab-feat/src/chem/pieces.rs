//! The connected pieces of a structure left by none, one or two bond cuts, rings included, as formulas: how far a formula is from the parent it could come
//! from (`tp::score`). A piece keeps the hydrogens its atoms carry; it is not closed, so the hydrogens of a product are counted against it.

use std::collections::{BTreeMap, BTreeSet};

use mzlab_core::elements;

use super::graph::Mol;

/// Heavy atoms of the smallest piece worth a formula.
const MIN_ATOMS: usize = 3;
/// Most bonds of a structure whose pairs are cut; a larger one is cut once.
const MAX_PAIRS: usize = 130;

impl Mol {
    /// The formulas of the pieces by number of cuts (0, 1, 2), each formula at the fewest cuts that give it, sorted.
    pub fn pieces(&self) -> Vec<Vec<String>> {
        let n = self.bonds.len();
        let mut seen: BTreeSet<Vec<bool>> = BTreeSet::new();
        let mut cuts: BTreeMap<String, usize> = BTreeMap::new();
        let mut take = |k: usize, a: usize, b: usize| {
            for keep in self.left_by(a, b) {
                if keep.iter().filter(|x| **x).count() < MIN_ATOMS || seen.contains(&keep) {
                    continue;
                }
                cuts.entry(elements::fmt(&self.formula_of(&keep)))
                    .or_insert(k);
                seen.insert(keep);
            }
        };
        take(0, n, n);
        for a in 0..n {
            take(1, a, n);
        }
        if n <= MAX_PAIRS {
            for a in 0..n {
                for b in a + 1..n {
                    take(2, a, b);
                }
            }
        }
        let mut out = vec![Vec::new(); 3];
        for (f, k) in cuts {
            out[k].push(f);
        }
        out
    }

    /// The connected parts of the structure without the bonds `a` and `b` (a number past the last bond cuts nothing).
    fn left_by(&self, a: usize, b: usize) -> Vec<Vec<bool>> {
        let mut done = vec![false; self.atoms.len()];
        let mut out = Vec::new();
        for start in 0..self.atoms.len() {
            if done[start] {
                continue;
            }
            let mut keep = vec![false; self.atoms.len()];
            let mut stack = vec![start];
            keep[start] = true;
            while let Some(u) = stack.pop() {
                done[u] = true;
                for &(v, k) in &self.adj[u] {
                    if k != a && k != b && !keep[v] {
                        keep[v] = true;
                        stack.push(v);
                    }
                }
            }
            out.push(keep);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(smiles: &str) -> Vec<Vec<String>> {
        Mol::parse(smiles).unwrap().pieces()
    }

    #[test]
    fn a_chain_is_cut_once_and_twice() {
        let p = pieces("CCCCO");
        assert_eq!(p[0], ["C4H10O"]);
        assert_eq!(p[1], ["C2H5O", "C3H7", "C3H7O", "C4H9"]);
        assert_eq!(p[2], ["C3H6"]);
    }

    #[test]
    fn a_ring_opens_with_two_cuts_and_the_atoms_out_of_it_with_one() {
        let p = pieces("Oc1ccccc1");
        assert_eq!(p[0], ["C6H6O"]);
        assert_eq!(p[1], ["C6H5"]);
        assert!(p[2].contains(&"C3H3".to_string()), "{p:?}");
    }

    #[test]
    fn a_formula_stays_at_its_fewest_cuts() {
        let p = pieces("CCOC(=O)c1ccccc1N");
        for (k, list) in p.iter().enumerate() {
            for other in &p[k + 1..] {
                assert!(list.iter().all(|f| !other.contains(f)));
            }
        }
    }
}
