//! The structures a transformation product can have: the parent with one change, once per position that can take it. Each structure is a new record
//! (`mzlab-mol`), so it has a SMILES, and knows per atom the mass the change added: a piece of it that kept the parent's atoms adds up to zero.
//! Which change is asked for comes from the two formulas. Stereochemistry is not carried: the change can touch it and the MS2 does not see it.

use std::collections::BTreeMap;

use mzlab_core::elements::Formula;
use mzlab_mol::Mol as Record;

use super::fragment_tree::MAX_ATOMS;
use super::graph::Mol;

mod draft;
mod look;
mod rules;
mod short;

use draft::Finished;
use look::weak_groups;
use rules::drafts;

/// One structure of the product. Atoms are numbered as in the parent for `atoms`, as in the product for `gain`.
#[derive(Debug, Clone)]
pub struct Product {
    pub smiles: String,
    pub graph: Mol,
    /// The kinds of change that give this structure (`aromatic_oh`, `dehydro`, ...).
    pub kinds: Vec<&'static str>,
    /// The atoms of the parent the change can sit on; more than one when they are equivalent.
    pub atoms: Vec<usize>,
    /// Mass each atom gained over the atom of the parent it comes from, its hydrogens included.
    pub gain: Vec<f64>,
    /// The same by element, as `(element, atoms gained or lost)`.
    pub gained: Vec<Vec<(String, i64)>>,
    /// The atoms of the product in the order `smiles` writes them.
    pub written: Vec<u32>,
    /// The change makes a group that falls apart or rearranges on its own (`weak_groups`).
    pub unstable: bool,
}

/// Atoms gained and lost, by element.
type Change = &'static [(&'static str, i64)];

/// The net changes this module writes, as `[(element, count)]` in the order of the symbols, with their kinds.
const CHANGES: &[(Change, &[&str])] = &[
    (
        &[("O", 1)],
        &[
            "aromatic_oh",
            "aliphatic_oh",
            "n_oxide",
            "s_oxide",
            "sulfone",
            "epoxide",
            "n_hydroxy",
        ],
    ),
    (&[("C", -1), ("H", -2)], &["demethyl"]),
    (&[("H", -2)], &["dehydro", "alcohol_ox"]),
    (&[("H", -2), ("O", 1)], &["carbonyl"]),
    (&[("Cl", 1), ("H", -1)], &["aromatic_cl"]),
    (&[("Br", 1), ("H", -1)], &["aromatic_br"]),
    (&[("C", -2), ("H", -4)], &["deethyl"]),
    (&[("Cl", -1), ("H", 1), ("O", 1)], &["dechloro_oh"]),
    (&[("H", -1), ("N", -1), ("O", 1)], &["amino_oh"]),
    (&[("H", -2), ("O", 2)], &["methyl_cooh"]),
    (&[("C", 1), ("H", 2)], &["methyl_x"]),
    (
        &[("H", 2), ("O", 1)],
        &[
            "hydration",
            "nitrile_hydration",
            "epoxide_opening",
            "acyl_hydrolysis",
        ],
    ),
    (&[("H", -2), ("O", -1)], &["dehydration"]),
    (&[("H", 2)], &["ketone_red", "alkene_red"]),
    (&[("C", -3), ("H", -6)], &["deisopropyl"]),
    (&[("C", -4), ("H", -8)], &["detertbutyl"]),
    (&[("C", -1), ("O", -2)], &["decarboxylation"]),
    (&[("Cl", -1), ("H", 1)], &["dechloro_h"]),
    (&[("Br", -1), ("H", 1)], &["debromo_h"]),
    (&[("F", -1), ("H", 1), ("O", 1)], &["defluoro_oh"]),
    (&[("Br", -1), ("H", 1), ("O", 1)], &["debromo_oh"]),
    (&[("H", -3), ("N", -1), ("O", 1)], &["deamination"]),
    (&[("C", 2), ("H", 2), ("O", 1)], &["acetyl"]),
    (&[("O", 3), ("S", 1)], &["sulfate"]),
    (&[("C", 6), ("H", 8), ("O", 6)], &["glucuronide"]),
];

/// Every change of the table, as a delta of formula, with its kinds.
pub(super) fn changes() -> impl Iterator<Item = (Vec<(i64, Formula)>, &'static [&'static str])> {
    let side = |d: Change, sign: i64| -> Option<(i64, Formula)> {
        let of = |x: &&(&str, i64)| x.1.signum() == sign;
        let f: Formula = (d.iter().filter(of))
            .map(|(e, n)| (e.to_string(), n.unsigned_abs()))
            .collect();
        (!f.is_empty()).then_some((sign, f))
    };
    let both = move |d: Change| [side(d, 1), side(d, -1)].into_iter().flatten().collect();
    CHANGES.iter().map(move |c| (both(c.0), c.1))
}

/// The kinds of change that turn `parent` into `product`, or nothing when this module does not write that change.
pub fn kinds_of(parent: &Formula, product: &Formula) -> Option<&'static [&'static str]> {
    let mut d: BTreeMap<&str, i64> = BTreeMap::new();
    for (f, sign) in [(product, 1), (parent, -1)] {
        for (el, n) in f {
            *d.entry(el.as_str()).or_default() += sign * *n as i64;
        }
    }
    d.retain(|_, n| *n != 0);
    let d: Vec<(&str, i64)> = d.into_iter().collect();
    CHANGES.iter().find(|c| c.0 == d.as_slice()).map(|c| c.1)
}

/// Every distinct structure that `kinds` give from `parent`, in the order of the parent's atoms. A parent that is several molecules, or a product above
/// the atoms a fragment tree can hold, gives none.
pub fn products(parent: &Record, kinds: &[&'static str]) -> Vec<Product> {
    let mut plain = parent.clone();
    plain.stereo.clear();
    plain.groups.clear();
    let Ok(graph) = Mol::from_record(&plain, true) else {
        return vec![];
    };
    if !connected(&graph) {
        return vec![];
    }
    let base = weak_groups(&graph);
    let mut out: Vec<Product> = vec![];
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for &kind in kinds {
        for (atom, draft) in drafts(&plain, &graph, kind) {
            let Some(Finished { rec, gain, gained }) = draft.finish(&plain) else {
                continue;
            };
            let key = rec.can();
            if let Some(&i) = seen.get(&key) {
                let p = &mut out[i];
                if !p.atoms.contains(&atom) {
                    p.atoms.push(atom);
                }
                if !p.kinds.contains(&kind) {
                    p.kinds.push(kind);
                }
                continue;
            }
            let (Ok(graph), Some((smiles, written))) =
                (Mol::from_record(&rec, true), short::smiles(&rec))
            else {
                continue;
            };
            if graph.atoms.len() > MAX_ATOMS || !connected(&graph) {
                continue;
            }
            seen.insert(key, out.len());
            out.push(Product {
                unstable: weak_groups(&graph) > base,
                smiles,
                graph,
                kinds: vec![kind],
                atoms: vec![atom],
                gain,
                gained,
                written,
            });
        }
    }
    out
}

fn connected(m: &Mol) -> bool {
    let mut seen = vec![false; m.atoms.len()];
    let mut todo = vec![0];
    while let Some(i) = todo.pop() {
        if i < seen.len() && !std::mem::replace(&mut seen[i], true) {
            todo.extend(m.adj[i].iter().map(|x| x.0));
        }
    }
    !seen.is_empty() && seen.iter().all(|x| *x)
}

#[cfg(test)]
#[path = "tp_products_tests.rs"]
mod tests;
