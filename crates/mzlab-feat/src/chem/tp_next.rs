//! What else an answer of `tp-structures/1` should say: at unit resolution, the other changes with the same nominal mass; and, while more than one structure
//! is left, the measurements that could separate them. Levels are words, never a probability: nothing here was fitted.

use std::collections::BTreeMap;

use crate::sortc::SortC;
use mzlab_core::elements::{self, Formula};
use mzlab_core::json::{round, Out};
use mzlab_mol::Mol as Record;

use super::fragments::{apply_delta, fmt_delta};
use super::graph::Mol;
use super::tp_products::{changes, products, Product};
use super::tp_rank::{telling_ions, Answer, Reading, Resolution, Spectra};

/// A change with the nominal mass of the one asked for: one step this parent can take, or two.
struct Same {
    change: String,
    formula: Formula,
    steps: usize,
}

/// Sum of mass numbers: rounding the exact mass would part two heavy isobars at a half.
fn nominal(f: &Formula) -> i64 {
    let one = |e: &str| libm::round(elements::mass_of(e).unwrap_or(0.0)) as i64;
    f.iter().map(|(e, n)| one(e) * *n as i64).sum()
}

/// The other products of one or two changes with the nominal mass of `product`, one step first; each formula once.
fn same_mass(parent: &Record, graph: &Mol, product: &Formula) -> Vec<Same> {
    let from = graph.formula();
    let key = elements::fmt;
    let mut seen = vec![key(product), key(&from)];
    let steps: Vec<_> = changes()
        .filter(|(_, kinds)| !products(parent, kinds).is_empty())
        .map(|(d, _)| d)
        .collect();
    let two = steps.iter().enumerate().flat_map(|(i, a)| {
        steps[i..]
            .iter()
            .map(move |b| [a.clone(), b.clone()].concat())
    });
    let mut out: Vec<Same> = vec![];
    for (n, d) in steps
        .iter()
        .cloned()
        .map(|d| (1, d))
        .chain(two.map(|d| (2, d)))
    {
        let Ok(formula) = apply_delta(&from, &d) else {
            continue;
        };
        if nominal(&formula) != nominal(product) || seen.contains(&key(&formula)) {
            continue;
        }
        seen.push(key(&formula));
        out.push(Same {
            change: fmt_delta(&d),
            formula,
            steps: n,
        });
    }
    out
}

/// Hydrogens on oxygen, nitrogen and sulfur: those that deuterated water exchanges.
fn exchangeable(m: &Mol) -> usize {
    let on = |a: &&super::graph::Atom| matches!(a.el.as_str(), "O" | "N" | "S");
    m.atoms.iter().filter(on).map(|a| a.h as usize).sum()
}

/// `,"same_mass":[...]` (`null` at high resolution, where the mass tells them apart).
pub(super) fn write_same_mass(
    o: &mut Out,
    parent: &Record,
    graph: &Mol,
    product: &Formula,
    s: &Spectra,
) {
    o.raw(",\"same_mass\":");
    if s.resolution == Resolution::High {
        o.raw("null");
        return;
    }
    o.raw("[");
    for (n, x) in same_mass(parent, graph, product).iter().enumerate() {
        o.raw(if n > 0 { ",{" } else { "{" })
            .raw("\"change\":")
            .str(&x.change)
            .raw(",\"formula\":")
            .str(&elements::fmt(&x.formula))
            .raw(",\"mz\":")
            .num(round(ion(elements::mass(&x.formula), s.positive), 4))
            .raw(",\"steps\":")
            .int(x.steps as i64)
            .raw("}");
    }
    o.raw("]");
}

fn ion(mass: f64, positive: bool) -> f64 {
    mass + if positive { 1.0 } else { -1.0 } * elements::PROTON
}

/// `,"next":[...]`: what to measure while more than one structure is kept. `place` gives the position of a structure in the answer.
pub(super) fn write_next(
    o: &mut Out,
    list: &[Product],
    r: &Reading,
    a: &Answer,
    s: &Spectra,
    mass: f64,
    place: &[usize],
) {
    o.raw(",\"next\":[");
    let left: Vec<usize> = (0..list.len()).filter(|i| a.kept[*i]).collect();
    let mut first = true;
    let mut open = |o: &mut Out, what: &str, decisive: bool, here: bool| {
        o.raw(if first { "{" } else { ",{" })
            .raw("\"do\":")
            .str(what)
            .raw(",\"level\":")
            .str(if decisive { "decisive" } else { "useful" })
            .raw(",\"same_instrument\":")
            .raw(if here { "true" } else { "false" });
        first = false;
    };
    let places = |o: &mut Out, of: &[usize]| {
        let mut p: Vec<usize> = of.iter().map(|i| place[*i]).collect();
        p.sortc_by(|a, b| a.cmp(b));
        for (n, x) in p.iter().enumerate() {
            o.raw(if n > 0 { "," } else { "[" }).int(*x as i64);
        }
        o.raw("]");
    };
    if s.resolution == Resolution::Unit {
        open(o, "accurate_mass", false, false);
        o.raw("}");
    }
    if left.len() > 1 {
        if r.own == 0 {
            open(o, "product_ms2", false, true);
            o.raw("}");
        }
        if r.peaks.len() == r.own {
            open(o, "parent_ms2", false, true);
            o.raw("}");
        }
        let ions = telling_ions(list, r, s, &a.kept, ion(mass, s.positive));
        if !ions.is_empty() {
            open(o, "look_for_ions", false, true);
            for (n, x) in ions.iter().enumerate() {
                o.raw(if n > 0 {
                    ",{\"mz\":"
                } else {
                    ",\"ions\":[{\"mz\":"
                })
                .num(round(x.mz, 4))
                .raw(",\"structures\":");
                places(o, &x.speaks_for);
                o.raw("}");
            }
            o.raw("]}");
        }
        let mut by: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for &i in &left {
            by.entry(exchangeable(&list[i].graph)).or_default().push(i);
        }
        if by.len() > 1 {
            open(o, "deuterium_exchange", by.len() == left.len(), true);
            for (n, (count, of)) in by.iter().enumerate() {
                o.raw(if n > 0 { ",{" } else { ",\"groups\":[{" })
                    .raw("\"hydrogens\":")
                    .int(*count as i64)
                    .raw(",\"structures\":");
                places(o, of);
                o.raw("}");
            }
            o.raw("]}");
        }
        open(o, "standard", true, true);
        o.raw("}");
    }
    o.raw("]");
}
