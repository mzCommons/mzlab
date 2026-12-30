//! The hypothesis of `tp-structures/1`: when the spectra do not settle one structure or one zone, the zones the change could sit in, in order, each with the
//! peaks for and against it. It stands beside the answer and changes nothing of it. Nothing here was fitted: the order is the one of the probabilities that
//! `tp_rank` already gives, and no probability is written. Without an MS2 of the product, or when no peak sets the structures kept apart, no order is made up.

use crate::sortc::SortC;
use mzlab_core::elements::{self, Formula};
use mzlab_core::json::{round, Out};

use super::fragments::{apply_delta, parse_delta};
use super::graph::Mol;
use super::tp_products::Product;
use super::tp_rank::{zones, Answer, Reading, Resolution};

/// The least a peak must say, in log odds, to be named or to set structures apart; the peaks named for and against one zone.
const LEAST: f64 = 0.1;
const SIDE: usize = 3;
/// Zones listed at most, the best first. Two masses this close are one place in the order.
const ZONES: usize = 8;
const TIE: f64 = 0.999;
/// Changes whose order was no better than chance on the development pairs (hydration and acetylation: top place 28% and 46% against 44% and 49%), so no order
/// is told for them. Decided after the first measure, not before: `validazione/tp/attribuzione/RISULTATI.md`.
const NO_ORDER: [&str; 2] = ["+H2O", "+C2H2O"];

/// The change from the parent to the product is one of `NO_ORDER`.
fn unordered(parent: &Mol, product: &Formula) -> bool {
    let is = |d: &str| {
        parse_delta(d)
            .and_then(|d| apply_delta(&parent.formula(), &d))
            .is_ok_and(|f| elements::fmt(&f) == elements::fmt(product))
    };
    NO_ORDER.iter().any(|d| is(d))
}

/// Why the zones are not put in order when the spectra do not decide: no MS2 of the product, a change whose order was no better than chance, or no
/// peak that sets the structures kept apart. `None`: the zones are ordered.
pub(super) fn no_order(
    parent: &Mol,
    r: &Reading,
    a: &Answer,
    product: &Formula,
) -> Option<&'static str> {
    if r.own == 0 {
        Some("no_ms2")
    } else if unordered(parent, product) {
        Some("change_not_ordered")
    } else if r.spread(&a.kept) < LEAST {
        Some("nothing_separates")
    } else {
        None
    }
}

/// The zones the change could sit in that rank first (several when they tie), or none when no order is told; used by `tp_detail`.
pub(super) fn leading_zones(
    list: &[Product],
    parent: &Mol,
    r: &Reading,
    a: &Answer,
) -> Vec<Vec<usize>> {
    let found = gather(list, &zones(parent, list), r, a, true);
    // the same rule as the ranks written above: a zone ties with the one before it
    let mut first = vec![];
    for (n, f) in found.iter().enumerate() {
        if n > 0 && f.mass < found[n - 1].mass * TIE {
            break;
        }
        first.push(f.atoms.clone());
    }
    first
}

/// A zone of the parent that holds structures kept, with its structures from the most to the least probable.
struct Zone {
    atoms: Vec<usize>,
    mass: f64,
    structures: Vec<usize>,
}

/// The tier of the answer (`answer` when the spectra decide, `hypothesis` when they only order, `none`) and the zones with the evidence.
pub fn write_hypothesis(
    o: &mut Out,
    list: &[Product],
    parent: &Mol,
    r: &Reading,
    a: &Answer,
    res: Resolution,
    product: &Formula,
) {
    o.raw("{\"tier\":");
    if a.says != "open" {
        o.str("answer").raw(",\"zone\":");
        super::tp_structures::atoms(o, &a.zone);
        o.raw("}");
        return;
    }
    let zone_of = zones(parent, list);
    let why = no_order(parent, r, a, product);
    let found = gather(list, &zone_of, r, a, why.is_none());
    o.str(if why.is_none() { "hypothesis" } else { "none" });
    if let Some(w) = why {
        o.raw(",\"reason\":").str(w);
    }
    o.raw(",\"ordered\":")
        .raw(if why.is_none() { "true" } else { "false" })
        .raw(",\"zones\":[");
    let mut rank = 0;
    for (n, f) in found.iter().take(ZONES).enumerate() {
        if n == 0 || f.mass < found[n - 1].mass * TIE {
            rank = n + 1;
        }
        o.raw(if n > 0 { ",{" } else { "{" });
        if why.is_none() {
            o.raw("\"rank\":").int(rank as i64).raw(",");
        }
        o.raw("\"atoms\":");
        super::tp_structures::atoms(o, &f.atoms);
        if res == Resolution::High {
            o.raw(",\"structures\":[");
            for (k, &i) in f.structures.iter().enumerate() {
                o.raw(if k > 0 { "," } else { "" }).str(&list[i].smiles);
            }
            o.raw("]");
        }
        if why.is_none() && found.len() > 1 {
            let group: Vec<bool> = (0..list.len())
                .map(|i| zone_of[list[i].atoms[0]] == zone_of[f.atoms[0]])
                .collect();
            let says = r.speaks_for(&group);
            side(o, "for", r, &says, 1.0);
            side(o, "against", r, &says, -1.0);
        }
        o.raw("}");
    }
    o.raw("],\"more\":")
        .int(found.len().saturating_sub(ZONES) as i64);
    o.raw("}");
}

/// The zones that hold structures kept. With an order they go from the most to the least probable, each with its structures in the same way; without
/// one, by atom, so that the list says nothing of the probabilities.
fn gather(
    list: &[Product],
    zone_of: &[usize],
    r: &Reading,
    a: &Answer,
    ordered: bool,
) -> Vec<Zone> {
    let mut found: Vec<Zone> = vec![];
    for i in (0..list.len()).filter(|i| a.kept[*i]) {
        let z = zone_of[list[i].atoms[0]];
        match found.iter_mut().find(|f| f.atoms.first() == Some(&z)) {
            Some(f) => f.structures.push(i),
            None => found.push(Zone {
                atoms: vec![z],
                mass: 0.0,
                structures: vec![i],
            }),
        }
    }
    for f in &mut found {
        let z = f.atoms[0];
        f.atoms = (0..zone_of.len()).filter(|i| zone_of[*i] == z).collect();
        f.mass = (0..list.len())
            .filter(|i| zone_of[list[*i].atoms[0]] == z)
            .map(|i| r.p[i])
            .sum();
        if ordered {
            f.structures
                .sortc_by(|x, y| r.p[*y].total_cmp(&r.p[*x]).then(x.cmp(y)));
        }
    }
    if ordered {
        found.sortc_by(|x, y| y.mass.total_cmp(&x.mass).then(x.atoms.cmp(&y.atoms)));
    } else {
        found.sortc_by(|x, y| x.atoms.cmp(&y.atoms));
    }
    found
}

/// The peaks that speak most for (`sign` 1) or against (-1) one zone.
fn side(o: &mut Out, name: &str, r: &Reading, says: &[f64], sign: f64) {
    let mut top: Vec<usize> = (0..says.len())
        .filter(|k| says[*k] * sign >= LEAST)
        .collect();
    top.sortc_by(|x, y| says[*y].abs().total_cmp(&says[*x].abs()).then(x.cmp(y)));
    o.raw(",\"").raw(name).raw("\":[");
    for (n, &k) in top.iter().take(SIDE).enumerate() {
        o.raw(if n > 0 { ",{\"of\":" } else { "{\"of\":" })
            .str(if k < r.own { "product" } else { "parent" })
            .raw(",\"mz\":")
            .num(round(r.peaks[k].0, 4))
            .raw(",\"height\":")
            .num(round(r.peaks[k].1 * 100.0, 1))
            .raw(",\"log_odds\":")
            .num(round(says[k], 2))
            .raw("}");
    }
    o.raw("]");
}
