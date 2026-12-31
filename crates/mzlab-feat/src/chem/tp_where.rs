//! `where` of `tp-structures/1` (#8984): which atoms of the parent are in a fragment that the product MS2 still holds («stays»), and which are in a fragment
//! that the product MS2 holds moved by the change of formula («changes here»). Both come from the strong ions of the parent MS2 (`ion_evidence`), each
//! placed on the piece of the parent that explains it best (`FragmentTree`): the pieces are an assignment of the ion, not a proof, so this says where and
//! never how. An ion that is not seen places nothing; the acquisition of the two scans is not needed to read an ion that is seen. A negative change also
//! says the formula that was lost, and nothing about where it sat beyond the `changes` zone. No probability and no structure come from here.

use super::fragment_tree::{FragmentTree, Tolerance};
use super::graph::Mol;
use crate::comparability::FragmentOutcome;
use mzlab_core::elements::{self, Formula};
use mzlab_core::json::{round, Out};
use std::collections::BTreeSet;

/// Ions that kept must hold an atom before it counts as staying. The rule (3 ions, at most 60% of the atoms staying, no zone above 80% of the atoms) was chosen on
/// development pairs and measured once on final pairs: `validazione/tp/zona-resta-cambia/` in the private data repository.
const LEAST_RETAINED: u32 = 3;
/// A stay zone over this share of the atoms is no place; the same for the zone of the change (that one over `LARGEST_CHANGE`).
const LARGEST_STAYS: f64 = 0.6;
const LARGEST_CHANGE: f64 = 0.8;
/// Rounds of cuts a piece may need.
const DEPTH: usize = 2;

/// The formula of what the product lost (`parent` − `product`, all counts non-negative), or `None` when the change is not a plain loss.
pub fn lost(parent: &Formula, product: &Formula) -> Option<String> {
    let count = |f: &Formula, el: &str| f.iter().find(|(e, _)| e == el).map_or(0, |(_, n)| *n);
    let mut gone: Formula = vec![];
    for (el, n) in parent {
        let left = count(product, el);
        if left > *n {
            return None;
        }
        if left < *n {
            gone.push((el.clone(), n - left));
        }
    }
    if product.iter().any(|(el, _)| count(parent, el) == 0) || gone.is_empty() {
        return None;
    }
    Some(elements::fmt(&gone))
}

/// The ions that are seen, as (parent m/z, kept in the product, competing ions of the product).
fn seen_ions(outcomes: &[FragmentOutcome]) -> Vec<(f64, bool, u32)> {
    outcomes
        .iter()
        .filter_map(|x| match x {
            FragmentOutcome::Retained {
                parent_mz,
                competing,
                ..
            } => Some((*parent_mz, true, *competing as u32)),
            FragmentOutcome::Shifted {
                parent_mz,
                competing,
                ..
            } => Some((*parent_mz, false, *competing as u32)),
            FragmentOutcome::Unobserved { .. } => None,
        })
        .collect()
}

/// The atoms an ion places: kept, only what every candidate piece holds; moved, the change lies in one of them. The whole molecule is no place: the
/// precursor ion itself says nothing about where. `None` when no piece or no atom is left.
fn place(
    tree: &FragmentTree,
    size: usize,
    pol: &str,
    mz: f64,
    kept: bool,
) -> Option<BTreeSet<usize>> {
    let sets: Vec<BTreeSet<usize>> = tree
        .candidates(DEPTH, pol, mz, Tolerance::default())
        .iter()
        .map(|f| f.atoms().into_iter().collect::<BTreeSet<usize>>())
        .filter(|a| a.len() < size)
        .collect();
    let first = sets.first()?;
    let atoms: BTreeSet<usize> = if kept {
        sets.iter().fold(first.clone(), |acc, s| {
            acc.intersection(s).copied().collect()
        })
    } else {
        sets.iter().flatten().copied().collect()
    };
    (!atoms.is_empty()).then_some(atoms)
}

/// The list `ions`: each placed ion with its outcome, competing count and atoms.
fn write_ions(o: &mut Out, placed: &[(f64, bool, u32, Vec<usize>)]) {
    for (i, (m, kept, competing, atoms)) in placed.iter().enumerate() {
        o.raw(if i > 0 { "," } else { "" })
            .raw("{\"parent_mz\":")
            .num(round(*m, 4))
            .raw(",\"outcome\":")
            .str(if *kept { "retained" } else { "shifted" })
            .raw(",\"competing\":")
            .int(i64::from(*competing))
            .raw(",\"atoms\":");
        super::tp_structures::atoms(o, atoms);
        o.raw("}");
    }
}

/// `,"where":{...}`. `skipped` says why there is nothing: `unit_resolution`, `no_parent_ms2`, `no_product_ms2`, `no_pieces` (the parent has no tree) or `no_ion`
/// (no ion of the parent is seen in the product). Else `stays` and `changes` are sorted atom positions in the SMILES of the parent (`changes` never holds an
/// atom of `stays`), `ions` lists each placed ion with its `outcome` (`retained` or `shifted`), its m/z in the parent and the atoms of its piece, and `lost`
/// is the formula the negative change took away (null when the change is not a plain loss or the mass went up).
pub fn write(
    o: &mut Out,
    graph: &Mol,
    outcomes: &[FragmentOutcome],
    parent: &Formula,
    product: &Formula,
    why: Option<&'static str>,
    positive: bool,
) {
    o.raw(",\"where\":{");
    if let Some(w) = why {
        o.raw("\"skipped\":")
            .str(w)
            .raw(",\"stays\":[],\"changes\":[],\"ions\":[],\"lost\":null}");
        return;
    }
    write_seen(o, graph, &seen_ions(outcomes), parent, product, positive);
}

/// `write` for ions already read as (parent m/z, kept, competing ions): the ions of a scan of a run that is not tied to one product (`ions` of the request).
pub(super) fn write_seen(
    o: &mut Out,
    graph: &Mol,
    seen: &[(f64, bool, u32)],
    parent: &Formula,
    product: &Formula,
    positive: bool,
) {
    let Some(tree) = FragmentTree::from_mol(graph) else {
        o.raw("\"skipped\":\"no_pieces\",\"stays\":[],\"changes\":[],\"ions\":[],\"lost\":null}");
        return;
    };
    let pol = if positive { "POS" } else { "NEG" };
    let mut votes = std::collections::BTreeMap::<usize, u32>::new();
    let (mut stays, mut moved): (BTreeSet<usize>, BTreeSet<usize>) =
        (BTreeSet::new(), BTreeSet::new());
    let mut placed = vec![];
    for &(m, kept, competing) in seen {
        // another ion of the product that fits as well: the ion may come from somewhere else, so it places nothing
        if kept && competing > 0 {
            continue;
        }
        let Some(atoms) = place(&tree, graph.atoms.len(), pol, m, kept) else {
            continue;
        };
        if kept {
            for a in &atoms {
                *votes.entry(*a).or_default() += 1;
            }
        } else {
            moved.extend(atoms.iter().copied())
        }
        placed.push((
            m,
            kept,
            competing,
            atoms.into_iter().collect::<Vec<usize>>(),
        ));
    }
    // what stays is held by enough kept ions and is not also a place of the change: an atom in both says nothing
    stays.extend(
        votes
            .iter()
            .filter(|v| *v.1 >= LEAST_RETAINED && !moved.contains(v.0))
            .map(|v| *v.0),
    );
    let atoms = graph.atoms.len() as f64;
    if stays.len() as f64 > LARGEST_STAYS * atoms {
        stays.clear();
    }
    if placed.is_empty() {
        o.raw("\"skipped\":\"no_ion\",\"stays\":[],\"changes\":[],\"ions\":[],\"lost\":null}");
        return;
    }
    let mut changes: Vec<usize> = moved.difference(&stays).copied().collect();
    if changes.len() as f64 > LARGEST_CHANGE * atoms {
        changes.clear();
    }
    o.raw("\"skipped\":null,\"stays\":");
    super::tp_structures::atoms(o, &stays.iter().copied().collect::<Vec<_>>());
    o.raw(",\"changes\":");
    super::tp_structures::atoms(o, &changes);
    o.raw(",\"ions\":[");
    write_ions(o, &placed);
    o.raw("],\"lost\":");
    match lost(parent, product) {
        Some(f) => o.str(&f),
        None => o.raw("null"),
    };
    o.raw("}");
}

#[cfg(test)]
#[path = "tp_where_tests.rs"]
mod tests;
