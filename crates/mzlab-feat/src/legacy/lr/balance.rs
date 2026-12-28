//! What the formula of a row says against the formula of the parent, atom by atom (`rows[].balance`): the hydrogens apart from the other elements, so that a loss with a
//! hydrogen transfer reads as a loss, and the elements the parent does not have. Both formulas are neutral, so the charge and the adduct never count as atoms.
//! A balance that closes says that the formula is possible, never where the molecule broke.

use super::Entry;
use mzlab_core::elements::{fmt, parse_formula, Formula};
use mzlab_core::json::{round, Out};

#[derive(Debug, Clone, PartialEq)]
pub struct Balance {
    /// `isomer`, `hydrogen` (only H changes), `loss` (every heavy atom comes from the parent), `gain` or `exchange`.
    pub kind: &'static str,
    /// Heavy atoms the parent loses and the ones it takes, as formulas; empty when there are none.
    pub lost: String,
    pub gained: String,
    /// Hydrogens of the product minus those of the parent.
    pub hydrogen: i64,
    /// Elements of the product the parent does not have: only a reagent or the matrix can bring them.
    pub new_elements: Vec<String>,
}

/// The balance of two neutral formulas; `None` when one is missing or cannot be read.
pub fn balance(formula: &str, parent: &str) -> Option<Balance> {
    if formula.is_empty() || parent.is_empty() {
        return None;
    }
    let (f, p) = (parse_formula(formula).ok()?, parse_formula(parent).ok()?);
    let count = |g: &Formula, e: &str| g.iter().find(|x| x.0 == e).map_or(0, |x| x.1);
    let heavy = |a: &Formula, b: &Formula| -> Formula {
        a.iter()
            .filter(|x| x.0 != "H" && x.1 > count(b, &x.0))
            .map(|x| (x.0.clone(), x.1 - count(b, &x.0)))
            .collect()
    };
    let (lost, gained) = (heavy(&p, &f), heavy(&f, &p));
    let hydrogen = count(&f, "H") as i64 - count(&p, "H") as i64;
    let kind = match (lost.is_empty(), gained.is_empty()) {
        (true, true) if hydrogen == 0 => "isomer",
        (true, true) => "hydrogen",
        (false, true) => "loss",
        (true, false) => "gain",
        (false, false) => "exchange",
    };
    let new_elements = gained
        .iter()
        .filter(|x| count(&p, &x.0) == 0)
        .map(|x| x.0.clone())
        .collect();
    let text = |g: &Formula| if g.is_empty() { String::new() } else { fmt(g) };
    Some(Balance {
        kind,
        lost: text(&lost),
        gained: text(&gained),
        hydrogen,
        new_elements,
    })
}

/// `"observed_mz"` and `"observed_delta_mz"` (the centroid of the row and its distance from the one of the parent, `seen`: what was measured, not the masses of the
/// formulas), then `"formula_basis"` and `"balance"`: the parent's formula was given by the user, the one of a candidate is a hypothesis of the rules or the lists (at
/// unit resolution the mass does not prove it), an unexpected ion has none.
pub fn json(o: &mut Out, e: &Entry, parent: &str, seen: Option<f64>) {
    let given = e.id == 0;
    o.raw(",\"observed_mz\":")
        .opt(e.observed.map(|v| round(v, 4)))
        .raw(",\"observed_delta_mz\":")
        .opt(e.observed.zip(seen).map(|(v, p)| round(v - p, 2)));
    o.raw(",\"formula_basis\":");
    match (e.formula.is_empty(), given) {
        (true, _) => o.raw("null"),
        (false, true) => o.str("given"),
        (false, false) => o.str("hypothesis"),
    };
    o.raw(",\"balance\":");
    let Some(b) = (!given).then(|| balance(&e.formula, parent)).flatten() else {
        o.raw("null");
        return;
    };
    o.raw("{\"kind\":")
        .str(b.kind)
        .raw(",\"lost\":")
        .str(&b.lost)
        .raw(",\"gained\":")
        .str(&b.gained)
        .raw(",\"hydrogen\":")
        .int(b.hydrogen)
        .raw(",\"new_elements\":");
    o.strs(&b.new_elements);
    o.raw("}");
}

#[cfg(test)]
#[path = "balance_tests.rs"]
mod tests;
