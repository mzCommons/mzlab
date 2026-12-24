//! Names and plain-words columns of the Tabui table (Dig): the words of `product_names` for the entries of a search.
//! Pure functions on formulas, rule names and rows; the tests hold the cases of the former Python engine.

use super::Entry;
use crate::product_names::{modification, net_change, product_names, Named};

/// `"net_change"` and `"modification"` of a row (`—` for the parent, empty for an unexpected ion).
pub fn words_json(o: &mut mzlab_core::json::Out, e: &Entry, parent: &str) {
    let net = if e.unexpected {
        String::new()
    } else {
        net_change(&e.formula, parent)
    };
    o.raw(",\"net_change\":")
        .str(&net)
        .raw(",\"modification\":")
        .str(&modification(&e.name, e.unexpected));
}

/// The `tp_name` of every entry, in the order of `es`: the ones of `product_names`. The parent is `Parent`; a candidate searched but not detected gets no TP
/// name (`Candidate`) and does not count in the groups.
pub fn tp_names(es: &[Entry], detected: &[bool]) -> Vec<String> {
    let named = |i: usize| es[i].label != "parent" && detected[i];
    let found: Vec<usize> = (0..es.len()).filter(|&i| named(i)).collect();
    let keys: Vec<Named> = found
        .iter()
        .map(|&i| Named {
            mz: es[i].mz,
            formula: &es[i].formula,
            rt: es[i].ref_rt,
            id: es[i].id,
        })
        .collect();
    let mut out: Vec<String> = es
        .iter()
        .map(|e| {
            if e.label == "parent" {
                "Parent"
            } else {
                "Candidate"
            }
            .to_string()
        })
        .collect();
    for (i, name) in found.into_iter().zip(product_names(&keys)) {
        out[i] = name;
    }
    out
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
