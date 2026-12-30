//! The reactions of an arc of the transformation scheme (`flow_scheme`): the rules, one or two in a row, whose change of formula takes one formula to another,
//! and their names in words.

use crate::hypo::{Counts, Rule, Rules};
use crate::netarcs::same_change;
use crate::sortc::SortC;

/// The rules that explain a change.
pub(crate) struct Found {
    /// In words, the likeliest first.
    pub names: Vec<String>,
    /// Reactions in a row: 2 when only pairs of rules give the change.
    pub steps: u32,
    pub scope: &'static str,
}

pub(crate) struct Reactions<'a> {
    rules: &'a Rules,
    /// The functional groups of the parent when its structure is known (`grafo/1`): the rules from the parent are then the ones `Rules::applies` accepts.
    groups: Option<Vec<String>>,
}

fn scope(level: u8) -> &'static str {
    match level {
        0..=2 => "literature",
        3 => "class",
        _ => "generic",
    }
}

/// `s_oxidation_sulfoxide` -> `S-oxidation sulfoxide`, `loss_of_c2h4` -> `loss of C2H4`.
pub(crate) fn words(id: &str) -> String {
    let parts: Vec<&str> = id.split('_').filter(|p| !p.is_empty()).collect();
    let mut out = String::new();
    let mut joined = true;
    for (i, p) in parts.iter().enumerate() {
        if !joined {
            out.push(' ');
        }
        joined = false;
        let atom = matches!(*p, "n" | "s" | "o") && i + 1 < parts.len();
        let formula = matches!(*p, "co" | "oh" | "h")
            || (p.bytes().any(|b| b.is_ascii_digit())
                && p.bytes()
                    .all(|b| b.is_ascii_digit() || b"chnos".contains(&b)));
        match *p {
            "kolbe" => out.push_str("Kolbe"),
            _ if atom => {
                out.push_str(&p.to_uppercase());
                out.push('-');
                joined = true;
            }
            _ if formula => out.push_str(&p.to_uppercase()),
            _ => out.push_str(p),
        }
    }
    out
}

/// Does the formula allow the functional group? Its elements only: a group of a name this does not know is allowed.
fn group_fits(group: &str, n: &dyn Fn(&str) -> i64) -> bool {
    let any = |els: &[&str]| els.iter().any(|e| n(e) > 0);
    match group {
        "sulfide" => n("S") > 0,
        "sulfoxide" => n("S") > 0 && n("O") > 0,
        "sulfonyl" => n("S") > 0 && n("O") > 1,
        "sulfonamide" => n("S") > 0 && n("N") > 0 && n("O") > 1,
        "n_methyl" | "n_isopropyl" | "n_tbutyl" | "n_alkyl" | "amine_primary"
        | "amine_tertiary" | "amine_aromatic" => n("N") > 0,
        "nitro" => n("N") > 0 && n("O") > 1,
        "o_alkyl" | "aldehyde" | "ketone" | "ether" | "alcohol" | "phenol" => n("O") > 0,
        "carboxylic_acid" | "methylenedioxy" => n("O") > 1,
        "alpha_ch_hetero" => any(&["N", "O"]),
        "ring_hetero_saturated" => any(&["N", "O", "S"]),
        "halogen" => any(&["F", "Cl", "Br", "I"]),
        "fluoro" => n("F") > 0,
        "chloro" | "chloro_beta_h" => n("Cl") > 0,
        "bromo" => n("Br") > 0,
        "iodo" => n("I") > 0,
        _ => true,
    }
}

impl<'a> Reactions<'a> {
    /// `groups`: the functional groups of the parent, or `None` when its structure is not known.
    pub fn new(rules: &'a Rules, groups: Option<Vec<String>>) -> Self {
        Reactions { rules, groups }
    }

    /// Can `from` undergo the rule, by its formula? The elements of the rule and the elements its functional groups need: the structure of a product is not
    /// known, so what its formula allows stays.
    fn possible(r: &Rule, from: &Counts) -> bool {
        let n = |e: &str| from.get(e).copied().unwrap_or(0);
        r.all.iter().all(|(e, k)| n(e) >= *k)
            && (r.any.is_empty() || r.any.iter().any(|e| n(e) > 0))
            && r.groups_all.iter().all(|g| group_fits(g, &n))
            && (r.groups_any.is_empty() || r.groups_any.iter().any(|g| group_fits(g, &n)))
    }

    /// Can the parent undergo the rule, as the generation of the products judges it (`Rules::applies`)? Right after `after`, a rule that came before in the row,
    /// the groups it creates are there too.
    fn applies(&self, r: &Rule, from: &Counts, after: Option<&Rule>) -> bool {
        let Some(known) = &self.groups else {
            return Self::possible(r, from);
        };
        let mut groups = known.clone();
        if let Some(a) = after {
            groups.extend(a.creates.iter().cloned());
        }
        self.rules.applies(r, from, Some(&groups))
    }

    /// The reactions that take `from` to `to`; `first` (a rule id) goes before the others. `parent`: `from` is the parent, whose structure may be known.
    pub fn of(&self, from: &Counts, to: &Counts, first: &str, parent: bool) -> Found {
        let by_structure = parent && self.groups.is_some();
        let allowed =
            |r: &Rule, after: Option<&Rule>| !by_structure || self.applies(r, from, after);
        let usable: Vec<&Rule> = self
            .rules
            .rules
            .iter()
            .filter(|r| Self::possible(r, from))
            .collect();
        let mut one: Vec<&Rule> = usable
            .iter()
            .copied()
            .filter(|r| allowed(r, None) && same_change(from, to, &r.delta))
            .collect();
        one.sortc_by_key(|r| (r.id != first, r.level));
        let mut names: Vec<String> = Vec::new();
        let mut add = |n: String| {
            if !names.contains(&n) {
                names.push(n);
            }
        };
        if let Some(best) = one.first() {
            let scope = scope(best.level);
            one.iter().for_each(|r| add(words(&r.id)));
            return Found {
                names,
                steps: 1,
                scope,
            };
        }
        let mut two = Vec::new();
        for (i, a) in usable.iter().enumerate() {
            for b in &usable[i..] {
                let mut sum = a.delta.clone();
                for (e, n) in &b.delta {
                    *sum.entry(e.clone()).or_insert(0) += n;
                }
                // in a row either rule may come first; the second one has the groups the first created
                let in_order = (allowed(a, None) && allowed(b, Some(a)))
                    || (allowed(b, None) && allowed(a, Some(b)));
                if in_order && same_change(from, to, &sum) {
                    two.push((a.level.max(b.level), *a, *b));
                }
            }
        }
        two.sortc_by_key(|t| t.0);
        let best = two.first().map(|t| t.0);
        for (_, a, b) in &two {
            add(format!("{} + {}", words(&a.id), words(&b.id)));
        }
        Found {
            names,
            steps: if best.is_some() { 2 } else { 1 },
            scope: best.map_or("", scope),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chem::graph::Mol;
    use crate::netarcs::counts;

    const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

    /// The names of the reactions of a change of `from` into `to`, `parent` with the structure `smiles` (empty: not known).
    fn names(from: &str, to: &str, smiles: &str, parent: bool) -> Vec<String> {
        let rules = Rules::parse(RULES).unwrap();
        let groups = (!smiles.is_empty()).then(|| {
            Mol::parse(smiles)
                .unwrap()
                .groups()
                .iter()
                .map(|g| g.to_string())
                .collect()
        });
        Reactions::new(&rules, groups)
            .of(&counts(from), &counts(to), "", parent)
            .names
    }

    fn any(names: &[String], word: &str) -> bool {
        names.iter().any(|n| n.contains(word))
    }

    #[test]
    fn the_rules_read_as_words() {
        for (id, want) in [
            ("hydroxylation", "hydroxylation"),
            ("n_demethylation", "N-demethylation"),
            ("s_oxidation_sulfoxide", "S-oxidation sulfoxide"),
            ("loss_of_c2h4", "loss of C2H4"),
            ("ring_opening_minus_co", "ring opening minus CO"),
            (
                "loss_of_propene_n_deisopropylation",
                "loss of propene N-deisopropylation",
            ),
            ("denitration_oh", "denitration OH"),
            ("photo_kolbe_oxidised", "photo Kolbe oxidised"),
        ] {
            assert_eq!(words(id), want);
        }
    }

    #[test]
    fn a_rule_that_needs_sulfur_is_not_named_for_a_formula_without_it() {
        // an amide with no sulfur: no S-oxidation of a sulfide, a sulfoxide or a sulfone, with or without the structure
        for smiles in ["", "CCN(CC)C(=O)c1ccc(OC)cc1"] {
            for parent in [true, false] {
                let one = names("C12H17NO2", "C12H17NO3", smiles, parent);
                assert!(any(&one, "hydroxylation"), "{one:?}");
                assert!(!any(&one, "S-oxidation"), "{one:?}");
                let two = names("C12H17NO2", "C12H17NO4", smiles, parent);
                assert!(!any(&two, "S-oxidation"), "{two:?}");
            }
        }
        // with sulfur and no structure the rule stays: the formula allows it
        let with = names("C13H24N4O3S", "C13H24N4O4S", "", true);
        assert!(any(&with, "S-oxidation sulfoxide"), "{with:?}");
    }

    #[test]
    fn from_the_parent_with_its_structure_only_the_rules_the_generation_accepts_are_named() {
        let (from, to, smiles) = ("C12H17NO2", "C12H17NO3", "CCN(CC)C(=O)c1ccc(OC)cc1");
        let known = names(from, to, smiles, true);
        // an amide has no amine and no aldehyde: the formula alone cannot say it, the structure does
        assert!(
            !any(&known, "N-oxidation") && !any(&known, "aldehyde oxidation"),
            "{known:?}"
        );
        assert!(any(&known, "hydroxylation"), "{known:?}");
        // a product has no structure: its formula keeps what it allows
        let product = names(from, to, smiles, false);
        assert!(any(&product, "N-oxidation"), "{product:?}");
        assert!(product.len() > known.len());
    }
}
