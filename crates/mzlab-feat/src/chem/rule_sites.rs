//! Where on the parent a generation rule acts, when the rule names a group: evidence from the reaction, not from the spectrum. A rule that can act on any
//! carbon (hydroxylation, dehydrogenation, ring opening, substitution on a ring) has no place, and nothing is said for it.

use super::graph::Mol;

/// Sets of atoms of the parent that `label` (rule ids joined by `+`) can act on: each set is one candidate place. Empty when any step has no place, or
/// when the steps leave more than one way to combine them.
pub(super) fn of_label(mol: &Mol, label: &str) -> Vec<Vec<usize>> {
    let steps: Vec<&str> = label.split('+').collect();
    let mut union: Vec<usize> = Vec::new();
    for (n, id) in steps.iter().enumerate() {
        if steps[..n].contains(id) {
            continue;
        }
        let sites = mol.rule_sites(id);
        let times = steps.iter().filter(|s| *s == id).count();
        if steps.len() == 1 {
            return sites;
        }
        // Two or more steps: a place is certain only when each step uses every site it has.
        if sites.len() != times {
            return Vec::new();
        }
        union.extend(sites.into_iter().flatten());
    }
    union.sort_unstable();
    union.dedup();
    if union.is_empty() {
        Vec::new()
    } else {
        vec![union]
    }
}

impl Mol {
    fn rule_sites(&self, id: &str) -> Vec<Vec<usize>> {
        let all = 0..self.atoms.len();
        let one = |keep: &dyn Fn(usize) -> bool| -> Vec<Vec<usize>> {
            all.clone().filter(|&i| keep(i)).map(|i| vec![i]).collect()
        };
        match id {
            "n_demethylation" => self.alkyls(&["N"], 1, 0),
            "n_deisopropylation" | "loss_of_propene_n_deisopropylation" => {
                self.alkyls(&["N"], 3, 2)
            }
            "n_detertbutylation" => self.alkyls(&["N"], 4, 3),
            "demethylation" | "dealkylation_ch2" => self.alkyls(&["N", "O"], 1, 0),
            "dealkylation_c2h4" | "loss_of_c2h4" => self.alkyls(&["N", "O"], 2, 1),
            "dealkylation_c3h6" => self.alkyls(&["N", "O"], 3, 0),
            "dealkylation_c4h8" | "loss_of_c4h8" => self.alkyls(&["N", "O"], 4, 0),
            "o_demethylenation" => one(&|i| {
                self.el(i) == "C"
                    && self.atoms[i].h == 2
                    && self.adj[i].len() == 2
                    && self.adj[i].iter().all(|(j, _)| self.el(*j) == "O")
            }),
            "reductive_dechlorination" | "hydrolytic_dechlorination" => {
                one(&|i| self.el(i) == "Cl")
            }
            "reductive_debromination" | "hydrolytic_debromination" => one(&|i| self.el(i) == "Br"),
            "hydrolytic_defluorination" => one(&|i| self.el(i) == "F"),
            "reductive_deiodination" => one(&|i| self.el(i) == "I"),
            "photo_kolbe" | "photo_kolbe_oxidised" | "decarboxylation" | "glycine_conjugation" => {
                all.filter(|&i| self.acid_oxygens(i).len() == 2)
                    .map(|i| {
                        let mut set = self.acid_oxygens(i);
                        set.push(i);
                        set.sort_unstable();
                        set
                    })
                    .collect()
            }
            "s_oxidation_sulfoxide" | "s_oxidation_sulfone" => one(&|i| self.el(i) == "S"),
            "n_oxidation" => one(&|i| self.el(i) == "N" && self.atoms[i].charge == 0),
            "tertiary_amine_n_oxide" => one(&|i| self.n_amine(i) && self.atoms[i].h == 0),
            "denitration_h" | "denitration_oh" => all
                .filter(|&i| self.el(i) == "N" && self.oxygens(i, 1).len() == 2)
                .map(|i| {
                    let mut set = self.oxygens(i, 1);
                    set.push(i);
                    set.sort_unstable();
                    set
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Oxygens on `i` with one heavy neighbour, when `i` has at least `min` of them.
    fn oxygens(&self, i: usize, min: usize) -> Vec<usize> {
        let o: Vec<usize> = self.adj[i]
            .iter()
            .map(|(j, _)| *j)
            .filter(|&j| self.el(j) == "O" && self.adj[j].len() == 1)
            .collect();
        if o.len() < min {
            Vec::new()
        } else {
            o
        }
    }

    /// The two oxygens of a carboxylic acid on carbon `i`; empty for any other carbon.
    fn acid_oxygens(&self, i: usize) -> Vec<usize> {
        let o = self.oxygens(i, 2);
        let acid = self.el(i) == "C"
            && o.iter()
                .any(|&j| self.atoms[j].h > 0 || self.atoms[j].charge < 0);
        if acid {
            o
        } else {
            Vec::new()
        }
    }

    /// Saturated, acyclic alkyls of `carbons` atoms on one of `hetero`; with `branches` > 0 the first carbon has that many neighbours in the chain.
    fn alkyls(&self, hetero: &[&str], carbons: usize, branches: usize) -> Vec<Vec<usize>> {
        let mut out = Vec::new();
        for x in 0..self.atoms.len() {
            if !hetero.contains(&self.el(x)) || self.atoms[x].arom {
                continue;
            }
            for &(c, _) in &self.adj[x] {
                let mut set = vec![c];
                let mut at = 0;
                let mut pure = true;
                while at < set.len() && set.len() <= carbons {
                    let a = set[at];
                    pure &= self.sp3_c(a);
                    for &(b, _) in &self.adj[a] {
                        if b != x && !set.contains(&b) {
                            set.push(b);
                        }
                    }
                    at += 1;
                }
                let first = self.adj[c].iter().filter(|(b, _)| *b != x).count();
                if pure
                    && at == set.len()
                    && set.len() == carbons
                    && (branches == 0 || first == branches)
                {
                    set.sort_unstable();
                    out.push(set);
                }
            }
        }
        out
    }
}

#[cfg(all(test, feature = "record"))]
mod tests {
    use super::{of_label, Mol};

    fn places(smiles: &str, label: &str) -> Vec<Vec<usize>> {
        let record = mzlab_mol::Mol::from_smiles(smiles).unwrap();
        of_label(&Mol::from_record(&record, true).unwrap(), label)
    }

    #[test]
    fn a_reaction_claims_atoms_only_when_it_names_a_group() {
        // The ethyl on O of CCOc1ccccc1 is atoms 0 and 1.
        assert_eq!(places("CCOc1ccccc1", "dealkylation_c2h4"), [[0, 1]]);
        // Two methyls on N: two candidate places for one loss, both for two losses.
        assert_eq!(places("CN(C)c1ccccc1", "n_demethylation"), [[0], [2]]);
        let twice = "n_demethylation+n_demethylation";
        assert_eq!(places("CN(C)c1ccccc1", twice), [[0, 2]]);
        assert_eq!(places("OC(=O)c1ccccc1", "decarboxylation"), [[0, 1, 2]]);
        assert_eq!(places("Clc1ccccc1", "hydrolytic_dechlorination"), [[0]]);
        // Any carbon can be hydroxylated, alone or as one step of two.
        assert!(places("CCOc1ccccc1", "hydroxylation").is_empty());
        assert!(places("CCOc1ccccc1", "dealkylation_c2h4+hydroxylation").is_empty());
    }
}
