//! A formula as counts by element: read from text, written in Hill order, and the difference of two.

use super::Formula;

/// A formula from its elements, one insert at a time: `collect` would put a copy of the sort in the .wasm for every call site.
pub fn gather(items: impl Iterator<Item = (String, i64)>) -> Formula {
    let mut f = Formula::new();
    f.extend(items);
    f
}

/// What an ion loses to give a fragment, over the elements of the ion.
pub(super) fn loss_of(ion: &Formula, fragment: &Formula) -> Formula {
    let left = |(e, v): (&String, &i64)| (e.clone(), v - fragment.get(e).copied().unwrap_or(0));
    gather(ion.iter().map(left))
}

/// `C10H22O6` → `{C: 10, H: 22, O: 6}` (see `elements::parse_formula_lenient`).
pub fn parse_formula(s: &str) -> Formula {
    let counts = mzlab_core::elements::parse_formula_lenient(s).into_iter();
    gather(counts.map(|(e, n)| (e, i64::try_from(n).unwrap_or(i64::MAX))))
}

/// Hill order (C, H, then alphabetical), plain ASCII: `{C: 10, H: 22, O: 6}` → `C10H22O6`. Elements with a count of 0 or less are left out.
pub fn fmt_formula(d: &Formula) -> String {
    let mut order: Vec<&str> = ["C", "H"]
        .into_iter()
        .filter(|e| d.get(*e).is_some_and(|n| *n > 0))
        .collect();
    order.extend(
        d.iter()
            .filter(|(e, n)| **n > 0 && *e != "C" && *e != "H")
            .map(|(e, _)| e.as_str()),
    );
    let mut s = String::new();
    for e in order {
        s.push_str(e);
        if d[e] > 1 {
            s.push_str(&d[e].to_string());
        }
    }
    s
}

/// Signed difference: `{C: 1, H: 2}` → `+CH2`; `{H: -2, O: 1}` → `+O-H2`; empty → `0`.
pub fn fmt_delta(d: &Formula) -> String {
    let side = |sign: i64| {
        let of = d.iter().filter(|(_, n)| n.signum() == sign);
        fmt_formula(&gather(of.map(|(e, n)| (e.clone(), sign * n))))
    };
    let (p, n) = (side(1), side(-1));
    let s = format!(
        "{}{}",
        if p.is_empty() {
            String::new()
        } else {
            format!("+{p}")
        },
        if n.is_empty() {
            String::new()
        } else {
            format!("-{n}")
        }
    );
    if s.is_empty() {
        "0".into()
    } else {
        s
    }
}
