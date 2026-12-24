//! Coverage grid. settings.sources.threshold identifies the local revision.
//! settings.thresholds[row_uid][method_version][matrix] gives version, unit,
//! value and optional rule {kind:"absolute", uncertainty} in threshold units.
//! Quantities are instrument-side. dilution multiplies limits, calibration
//! bounds and measured values exactly once. Only approved calibrated evidence
//! can support comparison. A list entry alone never establishes identity.
use super::{array, bad, field, key, Result, Value};
use mzlab_core::jsonb::{text, Obj};

fn label<'a>(v: &'a Value, k: &str) -> &'a str {
    key(v, k).unwrap_or("")
}
fn positive(v: &Value, k: &str) -> Option<f64> {
    v.get(k)?.f64().filter(|x| x.is_finite() && *x >= 0.)
}
fn scale(unit: &str) -> Option<(&str, f64)> {
    let (mass, base) = unit.split_once('/')?;
    if !matches!(base, "L" | "kg") {
        return None;
    }
    let factor = match mass {
        "ng" => 1.,
        "ug" | "µg" | "μg" => 1000.,
        "mg" => 1e6,
        "g" => 1e9,
        _ => return None,
    };
    Some((base, factor))
}

type Reason = &'static str;
pub(super) struct Eligible {
    pub(super) lod: f64,
    pub(super) loq: f64,
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) value: Option<f64>,
    pub(super) censor: Reason,
}

pub(super) fn eligibility(
    row: &Value,
    file: &Value,
    cell: &Value,
    q: &Value,
    unit: &str,
) -> std::result::Result<Eligible, Reason> {
    if !label(file, "sample_exclusion").is_empty() || label(file, "sample").is_empty() {
        return Err("excluded_sample");
    }
    if label(cell, "acquisition") != "acquired" || !label(cell, "detection_exclusion").is_empty() {
        return Err("unmeasured");
    }
    if label(row, "level") != "L1" {
        return Err("partial_identity");
    }
    if label(q, "validity") != "valid" {
        return Err("invalid_quantity");
    }
    if label(q, "kind") != "calibrated" {
        return Err("not_calibrated");
    }
    if q.get("approved").and_then(Value::bool) != Some(true) || label(q, "limit_source").is_empty()
    {
        return Err("unapproved_limits");
    }
    if label(q, "method_version").is_empty() || label(file, "matrix").is_empty() {
        return Err("missing_scope");
    }
    let (from, a) = scale(label(q, "unit")).ok_or("unit")?;
    let (to, b) = scale(unit).ok_or("unit")?;
    if from != to {
        return Err("unit");
    }
    let dilution = positive(q, "dilution")
        .filter(|d| *d > 0.)
        .ok_or("dilution")?;
    let convert = |k| {
        positive(q, k)
            .map(|x| x * dilution * a / b)
            .filter(|x| x.is_finite())
            .ok_or("missing_bound")
    };
    let (lod, loq, min, max) = (
        convert("lod")?,
        convert("loq")?,
        convert("cal_min")?,
        convert("cal_max")?,
    );
    if lod > loq || min >= max || loq > max {
        return Err("range");
    }
    let (censor, value) = match label(q, "censor") {
        "below_detection" => ("below_detection", None),
        "below_quantification" => ("below_quantification", None),
        "none" if label(cell, "signal") == "detected" => {
            let value = convert("value")?;
            if value < min.max(loq) || value > max {
                return Err("outside_calibration");
            }
            ("none", Some(value))
        }
        _ => return Err("inconsistent_signal"),
    };
    Ok(Eligible {
        lod,
        loq,
        min,
        max,
        value,
        censor,
    })
}

fn result(o: Obj, status: &str, reason: &str, decision: &str) -> Value {
    o.put("status", text(status))
        .put("reason", text(reason))
        .put("decision", text(decision))
        .done()
}
fn missing(o: Obj, reason: &str) -> Value {
    let status = match reason {
        "unit"
        | "matrix"
        | "method"
        | "range"
        | "outside_calibration"
        | "partial_identity"
        | "not_calibrated" => "incompatible",
        _ => "missing_data",
    };
    result(
        o.b("detect", false).b("quantify", false),
        status,
        reason,
        "inconclusive",
    )
}

fn compare(o: Obj, e: Eligible, t: &Value, x: f64) -> Value {
    let detect = e.lod <= x;
    let quantify = detect && e.loq.max(e.min) <= x && x <= e.max;
    let o = o
        .b("detect", detect)
        .b("quantify", quantify)
        .n("lod", e.lod)
        .n("loq", e.loq)
        .n("cal_min", e.min)
        .n("cal_max", e.max)
        .put("censor", text(e.censor))
        .put("value", mzlab_core::jsonb::opt(e.value));
    if x > e.max {
        return result(
            o,
            "incompatible",
            "threshold_above_calibration",
            "inconclusive",
        );
    }
    if !quantify {
        return result(
            o,
            "insufficient_sensitivity",
            if detect {
                "quantification_limit"
            } else {
                "detection_limit"
            },
            "inconclusive",
        );
    }
    let rule = t.get("rule").unwrap_or(&Value::Null);
    let Some(u) = positive(rule, "uncertainty").filter(|_| label(rule, "kind") == "absolute")
    else {
        return result(o, "comparable", "missing_rule", "inconclusive");
    };
    let (lo, hi) = match e.value {
        Some(y) => (y - u, y + u),
        None => (
            0.,
            if e.censor == "below_detection" {
                e.lod
            } else {
                e.loq
            } + u,
        ),
    };
    let (decision, reason) = if hi < x {
        ("below", "interval_below")
    } else if lo > x {
        ("above", "interval_above")
    } else {
        ("inconclusive", "interval_touches_threshold")
    };
    result(o, "comparable", reason, decision)
}

fn assess(o: Obj, row: &Value, file: &Value, cell: &Value, q: &Value, settings: &Value) -> Value {
    let method = label(q, "method_version");
    let matrix = label(file, "matrix");
    let o = o
        .put("method_version", text(method))
        .put("matrix", text(matrix))
        .put("limit_source", text(label(q, "limit_source")))
        .put("dilution", mzlab_core::jsonb::opt(positive(q, "dilution")));
    if method.is_empty() || matrix.is_empty() {
        return missing(o, "missing_scope");
    }
    let Some(scope) = settings
        .get("thresholds")
        .and_then(|v| v.get(label(row, "row_uid")))
    else {
        return missing(o, "threshold");
    };
    let Some(methods) = scope.get(method) else {
        return missing(o, "method");
    };
    let Some(t) = methods.get(matrix) else {
        return missing(o, "matrix");
    };
    let o = o.put("threshold", t.clone());
    let Some(x) = positive(t, "value") else {
        return missing(o, "threshold");
    };
    if label(t, "version").is_empty()
        || settings
            .get("sources")
            .is_none_or(|s| label(s, "threshold").is_empty())
    {
        return missing(o, "threshold_source");
    }
    match eligibility(row, file, cell, q, label(t, "unit")) {
        Ok(e) => compare(o, e, t, x),
        Err(reason) => missing(o, reason),
    }
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let files = array(inputs, "files")?;
    let quantities = field(inputs, "quantities")?;
    let mut grid = Vec::new();
    for row in array(inputs, "rows")? {
        let uid = key(row, "row_uid")?;
        let cells = array(row, "cells")?;
        if cells.len() != files.len() {
            return Err(bad());
        }
        let qs = quantities.get(uid);
        for (f, c) in files.iter().zip(cells) {
            let id = key(f, "file_uid")?;
            if key(c, "file_uid")? != id {
                return Err(bad());
            }
            let q = qs.and_then(|v| v.get(id)).unwrap_or(&Value::Null);
            let o = Obj::new()
                .put("row_uid", text(uid))
                .put("file_uid", text(id))
                .put("sample", text(label(f, "sample")))
                .put("evidence", text(label(row, "evidence")));
            grid.push(assess(o, row, f, c, q, settings));
        }
    }
    Ok(Obj::new()
        .put("schema", text("coverage/1"))
        .put("settings", settings.clone())
        .put(
            "provenance",
            inputs.get("provenance").cloned().unwrap_or(Value::Null),
        )
        .put("grid", Value::Arr(grid))
        .done())
}

#[cfg(test)]
use mzlab_core::json::parse;
#[cfg(test)]
const INPUT: &str = r#"{"files":[{"file_uid":"f","sample":"a","matrix":"water"}],
    "rows":[{"row_uid":"r","level":"L1","cells":[{"file_uid":"f","signal":"detected","acquisition":"acquired"}]}],
    "quantities":{"r":{"f":{"method_version":"v1","limit_source":"lab","validity":"valid","approved":true,
    "kind":"calibrated","unit":"ug/L","dilution":2,"lod":0.001,"loq":0.002,"cal_min":0.002,"cal_max":1,
    "censor":"none","value":0.004}}}}"#;
#[cfg(test)]
const SETTINGS: &str = r#"{"sources":{"threshold":"key"},"thresholds":{"r":{"v1":{"water":{
    "unit":"ng/L","version":"rev","value":10,"rule":{"kind":"absolute","uncertainty":1}}}}}}"#;
#[cfg(test)]
fn grid(input: &str, settings: &str) -> Value {
    let result = evaluate(
        &parse(input.as_bytes()).unwrap(),
        &parse(settings.as_bytes()).unwrap(),
    )
    .unwrap();
    array(&result, "grid").unwrap()[0].clone()
}
#[test]
fn units_dilution_and_boundary() {
    let g = grid(INPUT, SETTINGS);
    assert_eq!(g.get("value"), Some(&Value::Num(8.)));
    assert_eq!(label(&g, "decision"), "below");
    for (x, d) in [("0.005", "inconclusive"), ("0.006", "above")] {
        assert_eq!(
            label(&grid(&INPUT.replace("0.004", x), SETTINGS), "decision"),
            d
        );
    }
    let no_rule = grid(INPUT, &SETTINGS.replace("rule", "unused"));
    assert_eq!(label(&no_rule, "reason"), "missing_rule");
    assert_eq!(label(&no_rule, "decision"), "inconclusive");
}
#[test]
fn censored_is_an_interval() {
    let g = grid(
        &INPUT.replace("none", "below_quantification"),
        &SETTINGS.replace(":10,", ":3,"),
    );
    assert_eq!(label(&g, "status"), "insufficient_sensitivity");
    assert_eq!(label(&g, "decision"), "inconclusive");
    assert_eq!(g.get("detect"), Some(&Value::Bool(true)));
    assert_eq!(g.get("quantify"), Some(&Value::Bool(false)));
    assert_eq!(g.get("value"), Some(&Value::Null));
    let g = grid(
        &INPUT.replace("none", "below_quantification"),
        &SETTINGS.replace(":10,", ":5,"),
    );
    assert_eq!(label(&g, "decision"), "inconclusive");
}
#[test]
fn unsupported_evidence_never_decides() {
    for (from, to, reason) in [
        ("water", "air", "matrix"),
        ("ug/L", "ug/kg", "unit"),
        ("L1", "L2", "partial_identity"),
        ("true", "false", "unapproved_limits"),
        ("calibrated", "semi", "not_calibrated"),
        ("0.004", "2", "outside_calibration"),
        ("acquired", "missing", "unmeasured"),
    ] {
        let g = grid(&INPUT.replace(from, to), SETTINGS);
        assert_eq!(label(&g, "reason"), reason);
        assert_eq!(label(&g, "decision"), "inconclusive");
    }
    assert_eq!(label(&grid(INPUT, "{}"), "reason"), "threshold");
}
