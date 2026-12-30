//! `detail` of `tp-structures/1` (#8984): one record per product that says only what the evidence supports, in this order: the observed change of mass, the
//! composition (with where it comes from), the level (`answer`, `hypothesis` or `none`), the zone, a structure only when the answer is one, and every
//! alternative with the reason it is kept or left out. It adds nothing to the answer and no word of probability: the same spectra give the same level here,
//! in the table of the hypotheses and in the page of the compound. A structure is never put first when the answer is not one.
//!
//! Reasons written are only those the engine computes: `unstable_by_rule` (a fixed prior, not a measurement), `contradicted_by_ion` (a peak of the product
//! that a piece of the structure kept explains and no piece of this one does, with the ion), `no_separating_ion` (below the answer, no ion sets it apart)
//! and, for a structure kept, `not_separable`. The absence of an ion is never a reason, nor the loss of water, ammonia or carbon dioxide.

use mzlab_core::elements::{self, Formula};
use mzlab_core::json::{round, Out};

use super::graph::Mol;
use super::tp_hypothesis::{leading_zones, no_order};
use super::tp_products::Product;
use super::tp_rank::{Answer, Reading, Spectra};
use super::tp_structures::atoms;
use crate::sortc::SortC;

/// Alternatives left out that are listed with their reason; the rest are counted in `more`.
const LEFT_OUT: usize = 12;
/// A peak says against a structure from this many log odds (`LEAST` of `tp_structures`).
const AGAINST: f64 = 0.1;

pub(super) struct Detail<'a> {
    pub list: &'a [Product],
    pub graph: &'a Mol,
    pub reading: &'a Reading,
    /// The answer, or the reason there is none (`change`, `site`).
    pub said: std::result::Result<&'a Answer, &'a str>,
    pub spectra: &'a Spectra<'a>,
    pub product: &'a Formula,
    /// The product came from a change («+O»), not from a formula given with it.
    pub from_change: bool,
}

/// The ion that most says against structure `i` and that the structure kept first explains: `(of product, m/z)`.
fn contrary(d: &Detail, a: &Answer, i: usize) -> Option<f64> {
    let (r, says) = (d.reading, d.reading.over_the_rest(i));
    (0..r.own)
        .filter(|k| says[*k] <= -AGAINST)
        .filter(|k| r.piece(d.list, d.spectra, a.best, *k).is_some())
        .filter(|k| r.piece(d.list, d.spectra, i, *k).is_none())
        .max_by(|x, y| says[*y].total_cmp(&says[*x]).then(y.cmp(x)))
        .map(|k| r.peaks[k].0)
}

fn strings(o: &mut Out, list: &[&str]) {
    o.raw("[");
    for (n, s) in list.iter().enumerate() {
        o.raw(if n > 0 { "," } else { "" }).str(s);
    }
    o.raw("]");
}

/// One alternative: its structure, whether it is kept and why.
fn alternative(o: &mut Out, d: &Detail, a: &Answer, i: usize) {
    let x = &d.list[i];
    let decided = a.says == "structure";
    let (status, mut why, mut ion) = if a.kept[i] {
        let leading = decided && i == a.best;
        (
            if leading { "leading" } else { "kept" },
            if leading {
                vec![]
            } else {
                vec!["not_separable"]
            },
            None,
        )
    } else {
        let ion = contrary(d, a, i);
        let why = if ion.is_some() {
            "contradicted_by_ion"
        } else {
            "no_separating_ion"
        };
        ("excluded", vec![why], ion)
    };
    if x.unstable {
        why.push("unstable_by_rule");
    }
    o.raw("{\"smiles\":").str(&x.smiles).raw(",\"atoms\":");
    atoms(o, &x.atoms);
    o.raw(",\"status\":").str(status).raw(",\"reasons\":");
    strings(o, &why);
    if let Some(mz) = ion.take() {
        o.raw(",\"ion\":{\"of\":\"product\",\"mz\":")
            .num(round(mz, 4))
            .raw("}");
    }
    o.raw("}");
}

/// `,"detail":{...}`.
pub(super) fn write(o: &mut Out, d: &Detail, delta: f64) {
    o.raw(",\"detail\":{\"delta\":")
        .num(round(delta, 4))
        .raw(",\"composition\":{\"formula\":")
        .str(&elements::fmt(d.product))
        .raw(",\"from\":")
        .str(if d.from_change { "change" } else { "formula" })
        .raw("},\"level\":");
    let Ok(a) = d.said else {
        let why = d.said.err().unwrap_or("site");
        o.str("none")
            .raw(",\"reason\":")
            .str(why)
            .raw(",\"zone\":null,\"structure\":null,\"alternatives\":[],\"more\":0}");
        return;
    };
    let why = if a.says == "open" {
        no_order(d.graph, d.reading, a, d.product)
    } else {
        None
    };
    let level = if a.says != "open" {
        "answer"
    } else if why.is_none() {
        "hypothesis"
    } else {
        "none"
    };
    o.str(level);
    if let Some(w) = why {
        o.raw(",\"reason\":").str(w);
    }
    zone(o, d, a, level);
    o.raw(",\"structure\":");
    if a.says == "structure" {
        o.str(&d.list[a.best].smiles);
    } else {
        o.raw("null");
    }
    alternatives(o, d, a);
}

/// `,"zone":...` by level: the atoms of the answer, the zones that tie for first under a hypothesis, null for none.
fn zone(o: &mut Out, d: &Detail, a: &Answer, level: &str) {
    o.raw(",\"zone\":");
    match level {
        "answer" => {
            atoms(o, &a.zone);
        }
        "hypothesis" => {
            // zones that tie for first place: nothing is put above the others
            let zones = leading_zones(d.list, d.graph, d.reading, a);
            o.raw("[");
            for (n, z) in zones.iter().enumerate() {
                o.raw(if n > 0 { "," } else { "" });
                atoms(o, z);
            }
            o.raw("]");
        }
        _ => {
            o.raw("null");
        }
    }
}

/// `,"alternatives":[...]` and `,"more"`: the structures kept first, then those left out, as many as `LEFT_OUT` of them.
fn alternatives(o: &mut Out, d: &Detail, a: &Answer) {
    o.raw(",\"alternatives\":[");
    // the order says nothing unless the answer is a structure: then it is the one of the probabilities
    let mut all: Vec<usize> = (0..d.list.len()).collect();
    all.sortc_by(|x, y| {
        a.kept[*y]
            .cmp(&a.kept[*x])
            .then_with(|| {
                if a.says == "structure" {
                    d.reading.p[*y].total_cmp(&d.reading.p[*x])
                } else {
                    x.cmp(y)
                }
            })
            .then(x.cmp(y))
    });
    let kept = all.iter().filter(|i| a.kept[**i]).count();
    for (n, &i) in all.iter().take(kept + LEFT_OUT).enumerate() {
        o.raw(if n > 0 { "," } else { "" });
        alternative(o, d, a, i);
    }
    o.raw("],\"more\":")
        .int(all.len().saturating_sub(kept + LEFT_OUT) as i64)
        .raw("}");
}

#[cfg(test)]
#[path = "tp_detail_tests.rs"]
mod tests;
