//! The changes of the parent that fit the nominal difference of a row that is not the parent (`rows[].nominal_changes`). At unit resolution a mass difference says only
//! an integer: the neutral loss, or the gain, may be several formulas. They are proposals, never an assignment: a loss is a part of the parent's atoms, a gain is
//! made of the elements of the parent (and oxygen), each with at most the count the parent has, and a formula must be able to exist as a neutral molecule.

use super::Entry;
use mzlab_core::elements::{fmt, mass, parse_formula, Formula};
use mzlab_core::json::Out;
use mzlab_core::nominal::nominal_mass;

/// How many formulas are written; `total` says how many fit.
const SHOWN: usize = 6;
/// The largest nominal difference searched, Da.
const LARGEST: f64 = 600.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Changes {
    /// `loss` (the row is lighter than the parent) or `gain`.
    pub kind: &'static str,
    pub total: usize,
    /// The first `SHOWN`, the closest to the measured difference first.
    pub formulas: Vec<String>,
}

fn count(f: &Formula, e: &str) -> u64 {
    f.iter().find(|x| x.0 == e).map_or(0, |x| x.1)
}

/// A neutral molecule needs at least as many bonds as its hydrogens and halogens: H + X <= 2C + N + P + 2.
fn possible(f: &Formula) -> bool {
    let halogens: u64 = ["F", "Cl", "Br", "I"].iter().map(|e| count(f, e)).sum();
    count(f, "H") + halogens <= 2 * count(f, "C") + count(f, "N") + count(f, "P") + 2
}

/// Every formula made of the atoms of `pool` (element, most atoms, nominal mass of one atom) whose nominal mass is `left`.
fn fit(pool: &[(String, u64, u64)], left: u64, now: &mut Formula, out: &mut Vec<Formula>) {
    let Some(((element, most, each), rest)) = pool.split_first() else {
        if left == 0 && !now.is_empty() && possible(now) {
            out.push(now.clone());
        }
        return;
    };
    for n in 0..=(*most).min(left / each) {
        if n > 0 {
            now.push((element.clone(), n));
        }
        fit(rest, left - n * each, now, out);
        if n > 0 {
            now.pop();
        }
    }
}

/// The changes of `parent` (a neutral formula) that fit `delta`, the measured difference in Da; `None` when the difference is under 1 Da, over the largest searched, the parent is missing or no formula fits.
pub fn changes(parent: &str, delta: f64) -> Option<Changes> {
    let nominal = libm::round(delta.abs());
    if !(1.0..=LARGEST).contains(&nominal) {
        return None;
    }
    let p = parse_formula(parent).ok().filter(|p| !p.is_empty())?;
    let loss = delta < 0.0;
    let mut pool: Vec<(String, u64, u64)> = p
        .iter()
        .map(|(e, n)| {
            let each = nominal_mass(&vec![(e.clone(), 1)]) as u64;
            (
                e.clone(),
                if loss || e != "O" { *n } else { (*n).max(2) },
                each,
            )
        })
        .filter(|x| x.2 > 0)
        .collect();
    if !loss && count(&p, "O") == 0 {
        pool.push(("O".to_string(), 2, 16));
    }
    let mut found = Vec::new();
    fit(&pool, nominal as u64, &mut Vec::new(), &mut found);
    if loss {
        // the whole parent is not a change of it
        found.retain(|f| {
            f.iter().any(|(e, n)| *n < count(&p, e)) || p.iter().any(|(e, _)| count(f, e) == 0)
        });
    }
    let seen = delta.abs();
    let mut keyed: Vec<(i64, u64, String)> = found
        .iter()
        .map(|f| {
            let off = libm::round((mass(f) - seen).abs() * 1000.0) as i64;
            (off, f.iter().map(|x| x.1).sum(), fmt(f))
        })
        .collect();
    keyed.sort();
    keyed.dedup();
    if keyed.is_empty() {
        return None;
    }
    Some(Changes {
        kind: if loss { "loss" } else { "gain" },
        total: keyed.len(),
        formulas: keyed.into_iter().take(SHOWN).map(|k| k.2).collect(),
    })
}

/// `"nominal_changes"`: the proposals for a row that is not the parent and has a measured difference from it, whatever hypothesis its formula is; `null` for any other row.
pub fn json(o: &mut Out, e: &Entry, parent: &str, seen: Option<f64>) {
    o.raw(",\"nominal_changes\":");
    let delta = e.observed.zip(seen).map(|(v, p)| v - p);
    let Some(c) = (e.id != 0)
        .then(|| delta.and_then(|d| changes(parent, d)))
        .flatten()
    else {
        o.raw("null");
        return;
    };
    o.raw("{\"kind\":")
        .str(c.kind)
        .raw(",\"total\":")
        .int(c.total as i64)
        .raw(",\"formulas\":");
    o.strs(&c.formulas);
    o.raw("}");
}

#[cfg(test)]
#[path = "nominal_changes_tests.rs"]
mod tests;
