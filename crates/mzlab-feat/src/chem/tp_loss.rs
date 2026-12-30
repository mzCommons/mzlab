//! The `loss_groups` object of `tp-structures/1` on its own: what the rules say about the losses of a product MS2 if its formula is the one asked.
//! It needs no structure, so the `msngrafo` .wasm serves it (it carries the rules) and the molkit .wasm does not (`docs/agenti/wasm-caps-log.md`).

use mzlab_core::elements::{self, Formula};
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};

/// The object for `product` seen as `[M+H]+` or `[M-H]-`, or `{"skipped": ...}` when there is no MS2 or the resolution is unit.
pub fn object(product: &Formula, positive: bool, unit: bool, ms2: &[(f64, f64)]) -> String {
    let reason = if ms2.is_empty() {
        "no_ms2"
    } else if unit {
        "unit"
    } else {
        ""
    };
    if !reason.is_empty() {
        return format!(r#"{{"skipped":"{reason}","arcs":[]}}"#);
    }
    let sign = if positive { 1.0 } else { -1.0 };
    super::loss_report::spectrum_groups(
        &elements::fmt(product),
        positive,
        elements::mass(product) + sign * elements::PROTON,
        ms2,
    )
}

fn bad() -> Error {
    Error::new("error.tpStructures.request")
}

/// `[[m/z, intensity], ...]`; a missing list is no spectrum.
fn peaks(v: Option<&Value>) -> Result<Vec<(f64, f64)>> {
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(vec![]);
    };
    let Value::Arr(list) = v else {
        return Err(bad());
    };
    list.iter()
        .map(|p| match p.arr() {
            [mz, i] => mz.f64().zip(i.f64()).ok_or_else(bad),
            _ => Err(bad()),
        })
        .collect()
}

/// The object of a request `{"product": formula, "ms2", "positive", "resolution": "high"|"unit"}`: the same bytes as the key `loss_groups` of
/// `mzlab-cli mol product --loss-groups` for that product.
pub fn loss_groups_json(request: &str) -> Result<String> {
    let v = json::parse(request.as_bytes()).map_err(|_| bad())?;
    let product = match v.get("product").and_then(Value::str).map(str::trim) {
        Some(f) if !f.is_empty() => elements::parse_formula(f)?,
        _ => return Err(bad()),
    };
    let positive = match v.get("positive") {
        None | Some(Value::Null) => true,
        Some(x) => x.bool().ok_or_else(bad)?,
    };
    let unit = match v.get("resolution").and_then(Value::str) {
        None | Some("high") => false,
        Some("unit") => true,
        Some(_) => return Err(bad()),
    };
    Ok(object(&product, positive, unit, &peaks(v.get("ms2"))?))
}
