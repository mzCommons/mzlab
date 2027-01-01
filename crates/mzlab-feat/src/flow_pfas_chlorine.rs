//! The chlorine part of the `pfas/1` text (`flow_pfas`): the row a file writes for the M+2 of a feature, and the formula searched again with the chlorines it says.

use crate::flow_pfas::{candidates, round, Params, ELEMENTS};
use crate::pfas::{atoms, chlorine, mdc, pick_formula, Candidate};
use mzlab_core::error::Result;
use mzlab_core::json::{self, Out, Value};

/// The second field of the rows of `pfas_ms2_rows` that carry an M+2 ratio and no scan.
pub(crate) const TAG: &str = "cl";

/// The row of feature `at` of one file: the M summed over the scans of its peak and the M+2 / M ratio.
pub(crate) fn row(at: usize, m: f64, ratio: f64) -> String {
    format!("{at}\t{TAG}\t{m},{ratio}")
}

/// Keeps of the rows of feature `n` the ratio of the file where its ion is strongest (`m2` holds (M, ratio) per feature; `text` is the third field of the row).
pub(crate) fn keep(m2: &mut [Option<(f64, f64)>], n: usize, text: &str) {
    let num = |x: &str| x.parse::<f64>().ok();
    let pair = text.split_once(',').and_then(|x| num(x.0).zip(num(x.1)));
    if let (Some((m, ratio)), Some(best)) = (pair, m2.get_mut(n))
        && best.is_none_or(|b| m > b.0)
    {
        *best = Some((m, ratio));
    }
}

/// The formula of a feature with what comes from it, or `null` when no candidate passes.
pub(crate) fn formula_fields(o: &mut Out, mz: f64, pick: Option<(Candidate, usize)>) {
    let Some((c, k)) = pick else {
        o.raw(",\"formula\":null,\"candidates\":").int(0);
        return;
    };
    let m = mdc(mz, atoms(&c.formula, "C"));
    o.raw(",\"formula\":")
        .str(&c.formula)
        .raw(",\"formula_ppm\":")
        .num(c.ppm)
        .raw(",\"rdb\":")
        .num(c.rdb);
    o.raw(",\"candidates\":")
        .int(k as i64)
        .raw(",\"carbons\":")
        .int(i64::from(atoms(&c.formula, "C")));
    for (key, v) in [
        ("mc", m.map(|m| m.0)),
        ("mdc", m.map(|m| m.1)),
        ("md", m.map(|m| m.2)),
    ] {
        o.raw(",\"").raw(key).raw("\":").opt(v.map(|x| round(x, 6)));
    }
}

/// The object of a feature whose M+2 says `n` chlorines (`ratio`): with the default elements the formula is searched again with exactly that many; the one it replaces
/// stays in `chlorine.instead_of`. A labelled standard or a failed search is left as it is.
pub(crate) fn apply(p: &Params, f: &str, ratio: f64) -> Result<String> {
    let v = json::parse(f.as_bytes())?;
    let found = chlorine::count(ratio).filter(|_| v.get("labelled").is_none());
    let (Some(n), Some((head, _)), Some(mz)) = (
        found,
        f.split_once(",\"formula\":"),
        v.get("mz").and_then(Value::f64),
    ) else {
        return Ok(f.to_string());
    };
    if v.get("error").is_some() {
        return Ok(f.to_string());
    }
    let mut pick = None;
    if p.elements == ELEMENTS {
        let with = Params {
            elements: format!("{ELEMENTS},Cl:{n}-{n}"),
            ion: p.ion.clone(),
            ..*p
        };
        pick = pick_formula(&candidates(&with, mz)?, p.min_f, p.tol_ppm);
    }
    let applied = pick.is_some();
    let mut o = Out::default();
    if applied {
        o.raw(head);
        formula_fields(&mut o, mz, pick);
    } else {
        o.raw(f.strip_suffix('}').unwrap_or(f));
    }
    o.raw(",\"chlorine\":{\"atoms\":")
        .int(i64::from(n))
        .raw(",\"m2_ratio\":")
        .num(round(ratio, 2))
        .raw(",\"applied\":")
        .raw(if applied { "true" } else { "false" })
        .raw(",\"instead_of\":");
    match v.get("formula").and_then(Value::str).filter(|_| applied) {
        Some(old) => o.str(old),
        None => o.raw("null"),
    };
    o.raw("}}");
    Ok(o.0)
}
