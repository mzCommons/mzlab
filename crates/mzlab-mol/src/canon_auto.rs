//! Automorphisms of a record: the permutations of its atoms that leave its core JSON as it is. The canonical order of a molecule with a
//! real symmetry is one of several equally good orders, so anything written on that order (the map of a transformation) is unique only up
//! to this group; `transform_chain` uses it to keep one writing. The group is a function of the record alone, so two writings of one
//! molecule, whose canonical records are the same bytes, get the same group.

use crate::canon::{Search, Units};
use crate::model::Mol;
use crate::sortm::SortM;
use std::collections::HashSet;

/// Elements kept at most: past it the group is cut (only a record with a huge symmetry gets there) and some writings stay apart.
const AUTO_LIMIT: usize = 512;

impl Mol {
    /// Every permutation of the atoms that leaves the record unchanged (new index of every atom), sorted and deduplicated, at most
    /// `AUTO_LIMIT` of them. An aromatic ring is read as a ring, not as the Kekule form of the writing: the permutation is kept when the
    /// record renumbered by it and kekulized again from that order is the same bytes, which is what a user of a canonical order writes.
    pub(crate) fn automorphisms(&self) -> Vec<Vec<u32>> {
        let n = self.atoms.len();
        let identity: Vec<u32> = (0..n as u32).collect();
        let gens = self.auto_generators();
        let same = self.core_json();
        let mut group = vec![identity.clone()];
        let mut seen: HashSet<Vec<u32>> = HashSet::new();
        seen.insert(identity);
        let mut at = 0;
        while at < group.len() && group.len() < AUTO_LIMIT {
            for g in &gens {
                let next: Vec<u32> = group[at].iter().map(|&x| g[x as usize]).collect();
                if seen.insert(next.clone()) {
                    group.push(next);
                }
                if group.len() >= AUTO_LIMIT {
                    break;
                }
            }
            at += 1;
        }
        group.retain(|g| self.in_order(g).core_json() == same);
        group.sortm();
        group
    }

    /// Generators of the group: the automorphisms the canonical search meets while it prunes with them, on the record whose aromatic
    /// bonds all carry one label, so a ring is not cut by the Kekule form the writing happens to have.
    fn auto_generators(&self) -> Vec<Vec<u32>> {
        let flat = crate::canon_kekule::flat(self);
        let mut s = Search::new(&flat);
        let start = s.refine(s.initial());
        let Units::Autos(autos) = s.by_units(&start) else {
            // the units were ordered one by one, so the search never ran: no symmetry is known
            return Vec::new();
        };
        s.autos = autos;
        s.explore(start, &mut Vec::new());
        s.autos
            .iter()
            .map(|g| g.iter().map(|&x| x as u32).collect())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::model::Mol;

    fn mol(smiles: &str) -> Mol {
        Mol::from_smiles(smiles).expect("smiles")
    }

    #[test]
    fn a_symmetric_molecule_has_more_than_one_order_and_an_asymmetric_one_only_itself() {
        // benzyl alcohol: the two ring atoms next to the group trade places, and so do the two next to those
        assert_eq!(mol("c1ccc(CO)cc1").canonical().automorphisms().len(), 2);
        assert_eq!(mol("CCO").canonical().automorphisms().len(), 1);
        // benzene: six rotations and six reflections
        assert_eq!(mol("c1ccccc1").canonical().automorphisms().len(), 12);
    }

    #[test]
    fn every_automorphism_leaves_the_record_as_it_is() {
        // the record renumbered by the permutation and kekulized again from that order, which is what `in_order` gives
        for s in [
            "c1ccc(CO)cc1",
            "c1ccccc1",
            "CC(C)C",
            "OC(=O)CCC(=O)O",
            "CCO",
        ] {
            let m = mol(s).canonical();
            let same = m.core_json();
            for g in m.automorphisms() {
                assert_eq!(m.in_order(&g).core_json(), same, "{s}");
            }
        }
    }
}
