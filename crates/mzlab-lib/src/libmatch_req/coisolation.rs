//! Optional survey evidence for one isolation event. The caller resolves precursor
//! identities upstream. Raw survey points and fragment matches cannot supply them.
//! Input contract in docs/schemi/libmatch-coisolation-1.json.

use serde_json::{json, Value};
use std::collections::BTreeSet;

const VERSION: &str = "libmatch-coisolation/1";

/// Absence of the option preserves the original document, including field order.
pub(super) fn report(request: &Value, isolation: Option<&Value>) -> Option<Value> {
    let evidence = request.get("coisolation")?;
    let result = evaluate(request, isolation, evidence);
    Some(
        result.unwrap_or_else(
            |reason| json!({"schema": VERSION, "status": "unknown", "reason": reason}),
        ),
    )
}

fn id(v: &Value) -> Result<&str, &'static str> {
    v.as_str()
        .filter(|s| !s.is_empty() && s.trim() == *s)
        .ok_or("missing_identity")
}

fn positive(v: &Value) -> Result<f64, &'static str> {
    v.as_f64()
        .filter(|n| n.is_finite() && *n > 0.0)
        .ok_or("invalid_measurement")
}

fn evaluate(r: &Value, isolation: Option<&Value>, e: &Value) -> Result<Value, &'static str> {
    if e["schema"] != VERSION {
        return Err("unsupported_contract");
    }
    let w = isolation.ok_or("missing_window")?;
    if w["source"] == "window_center" || r["ei"] == true {
        return Err("no_explicit_target");
    }
    let source = id(&r["source_id"])?;
    let scan = id(&r["scan_id"])?;
    let survey = id(&e["survey_scan_id"])?;
    if source != id(&e["source_id"])? || scan != id(&e["scan_id"])? || scan == survey {
        return Err("scan_mismatch");
    }
    let provenance = id(&e["provenance"])?;
    let pol = r["pol"].as_f64().ok_or("polarity")?;
    if !matches!(pol, -1.0 | 1.0) || e["polarity"].as_f64() != Some(pol) {
        return Err("polarity");
    }
    let (lo, hi) = (positive(&w["lo"])?, positive(&w["hi"])?);
    if positive(&e["window_lo"])? != lo || positive(&e["window_hi"])? != hi {
        return Err("window_mismatch");
    }
    let coverage = &e["coverage"];
    if coverage["complete"] != true
        || positive(&coverage["lo"])? > lo
        || positive(&coverage["hi"])? < hi
    {
        return Err("incomplete_coverage");
    }
    let target = id(&e["target_id"])?;
    let position = positive(&w["search_mz"])?;
    if !(lo..=hi).contains(&position) {
        return Err("target_outside_window");
    }
    let others = companions(e, target, position, pol, lo, hi)?;
    // Emit validated numbers consistently across JSON and browser round trips.
    let bounds = (positive(&coverage["lo"])?, positive(&coverage["hi"])?);
    Ok(json!({
        "schema": VERSION, "status": if others.is_empty() { "clean" } else { "mixed" },
        "source_id": source, "scan_id": scan, "survey_scan_id": survey,
        "target_id": target, "polarity": pol as i8, "provenance": provenance,
        "coverage": {"lo": bounds.0, "hi": bounds.1, "complete": true},
        "other_ids": others
    }))
}

/// Equal positions cannot establish independent identities. Validate the whole
/// survey before reporting even a single companion. Window bounds are inclusive.
fn companions<'a>(
    e: &'a Value,
    target: &str,
    position: f64,
    pol: f64,
    lo: f64,
    hi: f64,
) -> Result<BTreeSet<&'a str>, &'static str> {
    let rows = e["precursors"].as_array().ok_or("missing_observations")?;
    let covered = positive(&e["coverage"]["lo"])?..=positive(&e["coverage"]["hi"])?;
    let mut ids = BTreeSet::new();
    let mut positions = BTreeSet::new();
    let mut others = BTreeSet::new();
    for row in rows {
        if row["independent"] != true {
            return Err("unresolved");
        }
        if row["polarity"].as_f64() != Some(pol) {
            return Err("polarity");
        }
        let name = id(&row["id"])?;
        let x = positive(&row["mz"])?;
        if !covered.contains(&x) {
            return Err("incomplete_coverage");
        }
        if !ids.insert(name) || !positions.insert(x.to_bits()) {
            return Err("ambiguous");
        }
        if name == target {
            if x != position {
                return Err("target_mismatch");
            }
        } else if (lo..=hi).contains(&x) {
            others.insert(name);
        }
    }
    if !ids.contains(target) {
        return Err("missing_target");
    }
    Ok(others)
}
