//! A decoy structure for the validation of the fragmentation rules: the same atoms (so the same formula) with the bonds rewired by swaps that keep
//! the order and the number of bonds of every atom, with a fixed seed. Used by `mzlab-cli msn rules`; a decoy is not a molecule anyone drew.

use super::graph::{Bond, Mol};
use mzlab_core::rng::SplitMix64;

impl Mol {
    /// The same atoms, hydrogens and charges with the bonds rewired (`(a,b),(c,d)` become `(a,d),(c,b)` between bonds of equal order): the formula is
    /// the same, the groups are not. Deterministic for a `seme`.
    pub fn rimescola(&self, seme: u64) -> Mol {
        let mut s = SplitMix64(seme);
        let mut bonds: Vec<Bond> = self.bonds.clone();
        let n = bonds.len();
        if n >= 2 {
            for _ in 0..(10 * n) {
                let (i, j) = (s.below(n), s.below(n));
                let capovolto = s.below(2) == 1;
                swap(&mut bonds, i, j, capovolto);
            }
        }
        let mut adj = vec![Vec::new(); self.atoms.len()];
        for (k, b) in bonds.iter().enumerate() {
            adj[b.a].push((b.b, k));
            adj[b.b].push((b.a, k));
        }
        Mol {
            atoms: self.atoms.clone(),
            bonds,
            adj,
        }
    }
}

/// One swap of the ends of bonds `i` and `j`, only when it makes no loop and no second bond between two atoms.
fn swap(bonds: &mut [Bond], i: usize, j: usize, capovolto: bool) {
    if i == j || bonds[i].order != bonds[j].order {
        return;
    }
    let (a, b) = (bonds[i].a, bonds[i].b);
    let (c, d) = if capovolto {
        (bonds[j].b, bonds[j].a)
    } else {
        (bonds[j].a, bonds[j].b)
    };
    let exists = |x: usize, y: usize| {
        bonds
            .iter()
            .any(|k| (k.a == x && k.b == y) || (k.a == y && k.b == x))
    };
    if a == d || c == b || exists(a, d) || exists(c, b) {
        return;
    }
    bonds[i].b = d;
    bonds[j].a = c;
    bonds[j].b = b;
}
