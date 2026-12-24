//! Names and plain-words columns of the Tabui table (Dig): net change against the parent, readable modification and the TP names from the m/z.
//! Pure functions on formulas, rule names and rows; the tests hold the cases of the former Python engine.

use crate::sortc::SortC;
use std::collections::BTreeMap;

use mzlab_core::elements::parse_formula;

use super::Entry;
use crate::tp_name::{names, Named};

const MINUS: char = '\u{2212}';
const NONE: &str = "\u{2014}";

fn rank(el: &str) -> (u8, &str) {
    match el {
        "C" => (0, ""),
        "H" => (1, ""),
        _ => (2, el),
    }
}

/// `−C2H3 +O3`: what the neutral formula loses and gains against the parent (C, H, then alphabetical); `—` when equal, empty when unknown.
pub fn net_change(formula: &str, parent: &str) -> String {
    let (Ok(f), Ok(p)) = (parse_formula(formula), parse_formula(parent)) else {
        return String::new();
    };
    if formula.is_empty() || parent.is_empty() {
        return String::new();
    }
    let mut d: BTreeMap<&str, i64> = BTreeMap::new();
    for (e, n) in &f {
        *d.entry(e.as_str()).or_default() += *n as i64;
    }
    for (e, n) in &p {
        *d.entry(e.as_str()).or_default() -= *n as i64;
    }
    let part = |sign: char, pos: bool| -> Option<String> {
        let mut els: Vec<(&str, i64)> = d
            .iter()
            .filter(|(_, n)| if pos { **n > 0 } else { **n < 0 })
            .map(|(e, n)| (*e, n.abs()))
            .collect();
        els.sortc_by(|a, b| rank(a.0).cmp(&rank(b.0)));
        (!els.is_empty()).then(|| {
            let mut s = sign.to_string();
            for (e, n) in els {
                s.push_str(e);
                if n != 1 {
                    s.push_str(&n.to_string());
                }
            }
            s
        })
    };
    let out: Vec<String> = [part(MINUS, false), part('+', true)]
        .into_iter()
        .flatten()
        .collect();
    if out.is_empty() {
        NONE.to_string()
    } else {
        out.join(" ")
    }
}

/// `oxidation_to_carbonyl` -> `Oxidation to carbonyl`; `loss of C4H8 + loss of SO2` -> `Loss of C4H8 and SO2`; the parent gives `—`,
/// an unexpected ion an empty text. The ` @ 13.57 min` of an isomer is not part of the rule.
pub fn modification(name: &str, unexpected: bool) -> String {
    if name == "parent" {
        return NONE.to_string();
    }
    if unexpected || name.is_empty() {
        return String::new();
    }
    let name = match name.rfind(" @ ") {
        Some(i) if name[i + 3..].ends_with(" min") => &name[..i],
        _ => name,
    };
    let steps: Vec<String> = name
        .split(" + ")
        .map(|s| {
            s.replace('_', " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|s| !s.is_empty())
        .collect();
    let mut out: Vec<String> = Vec::new();
    for s in steps {
        let loss = |t: &str| t.to_lowercase().starts_with("loss of ");
        match out.last_mut() {
            Some(last) if loss(&s) && loss(last) && !last.contains(" + ") => {
                last.push_str(" and ");
                last.push_str(&s[8..]);
            }
            Some(_) => {
                let acronym = s.chars().take(2).all(char::is_uppercase);
                let mut c = s.chars();
                let t = if acronym {
                    s.clone()
                } else {
                    c.next()
                        .map(|f| f.to_lowercase().collect::<String>() + c.as_str())
                        .unwrap_or_default()
                };
                out.push(t);
            }
            None => out.push(s),
        }
    }
    let txt = out.join(" + ");
    let mut c = txt.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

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

/// The `tp_name` of every entry, in the order of `es` (`crate::tp_name`). The parent is `Parent`; a candidate searched but not detected gets no TP name
/// (`Candidate`) and does not count in the groups.
pub fn tp_names(es: &[Entry], detected: &[bool]) -> Vec<String> {
    let found: Vec<usize> = (0..es.len())
        .filter(|&i| es[i].label != "parent" && detected[i])
        .collect();
    let named: Vec<Named> = found
        .iter()
        .map(|&i| Named {
            id: es[i].id,
            mz: es[i].mz,
            formula: &es[i].formula,
            rt: es[i].ref_rt,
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
    for (i, n) in found.into_iter().zip(names(&named)) {
        out[i] = n;
    }
    out
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
