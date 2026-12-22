//! Per-ion quality evidence, never a change to the validity of an injection.
//! settings.ions[row_uid] supplies optional limits (version, max_gap, max_step_pct,
//! max_cv_pct, min_response, max_response, max_abs_ppm, max_abs_residual,
//! min_rt, max_rt) and evidence[file_uid] (corrected, rt, ppm, residual).
//! Response is the measured area. Corrections never replace that observation.
use mzlab_core::{
    json::Value,
    jsonb::{num, opt, text, Obj},
    Error, Result,
};
use std::collections::BTreeMap;

fn bad() -> Error {
    Error::new("error.badView")
}
fn label<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("").trim()
}
fn metric(v: &Value, k: &str) -> Option<f64> {
    v.get(k)?.f64().filter(|x| x.is_finite())
}
fn object<'a>(v: &'a Value, k: &str) -> Result<&'a Value> {
    match v.get(k) {
        Some(a @ Value::Obj(_)) => Ok(a),
        None => Ok(&Value::Null),
        _ => Err(bad()),
    }
}
fn validate(l: &Value) -> Result<()> {
    if matches!(l, Value::Null) {
        return Ok(());
    }
    if label(l, "version").is_empty() {
        return Err(bad());
    }
    for (name, _) in l.entries() {
        if name == "version" {
            continue;
        }
        let x = metric(l, name).ok_or_else(bad)?;
        if !matches!(
            name.as_str(),
            "max_gap"
                | "max_step_pct"
                | "max_cv_pct"
                | "min_response"
                | "max_response"
                | "max_abs_ppm"
                | "max_abs_residual"
                | "min_rt"
                | "max_rt"
        ) || x < 0.
            || (name == "max_gap" && x.fract() != 0.)
        {
            return Err(bad());
        }
    }
    for (lo, hi) in [("min_response", "max_response"), ("min_rt", "max_rt")] {
        if matches!((metric(l,lo),metric(l,hi)),(Some(a),Some(b)) if a>b) {
            return Err(bad());
        }
    }
    Ok(())
}

type Group<'a> = [&'a str; 4];
fn group(f: &Value) -> Group<'_> {
    ["method", "matrix", "instrument", "batch"].map(|k| label(f, k))
}
fn control(f: &Value) -> bool {
    matches!(label(f, "role"), "qc" | "pool")
}
fn kind(f: &Value) -> &str {
    match label(f, "qc_kind") {
        "" => label(f, "role"),
        s => s,
    }
}
fn order(f: &Value) -> f64 {
    metric(f, "order").unwrap_or(0.)
}
fn link(f: &Value) -> Value {
    Obj::new()
        .put("file_uid", text(label(f, "file_uid")))
        .put("injection", text(label(f, "injection")))
        .put("order", num(order(f)))
        .done()
}
fn over(l: &Value, k: &str, v: Option<f64>) -> bool {
    matches!((metric(l,k),v),(Some(limit),Some(x)) if x>limit)
}
fn outside(l: &Value, k: &str, v: Option<f64>) -> bool {
    matches!((metric(l,k),v),(Some(limit),Some(x)) if x<limit)
}

// Only consecutive comparable controls bracket a sample. Neither endpoint
// belongs to the exposed set. A missing measurement breaks the bracket.
fn interval(
    left: Option<&Value>,
    right: Option<&Value>,
    samples: &mut Vec<Value>,
    reasons: Vec<Value>,
) -> Value {
    Obj::new()
        .put("from", left.map_or(Value::Null, link))
        .put("to", right.map_or(Value::Null, link))
        .put("samples", Value::Arr(std::mem::take(samples)))
        .put("reasons", Value::Arr(reasons))
        .done()
}

fn point(
    f: &Value,
    cells: &[Value],
    limits: &Value,
    evidence: &Value,
    last: Option<f64>,
) -> Result<Value> {
    let uid = label(f, "file_uid");
    let index = cells
        .binary_search_by(|c| label(c, "file_uid").cmp(uid))
        .map_err(|_| bad())?;
    let cell = &cells[index];
    let obs = if label(cell, "signal") == "detected" {
        metric(cell, "area")
    } else {
        None
    };
    let e = object(evidence, uid)?;
    let rt = metric(e, "rt");
    let ppm = metric(e, "ppm");
    let residual = metric(e, "residual");
    let mut reasons = Vec::new();
    if obs.is_none() {
        reasons.push(text("missing_response"));
    }
    if outside(limits, "min_response", obs) || over(limits, "max_response", obs) {
        reasons.push(text("response"));
    }
    if outside(limits, "min_rt", rt) || over(limits, "max_rt", rt) {
        reasons.push(text("retention"));
    }
    if over(limits, "max_abs_ppm", ppm.map(f64::abs)) {
        reasons.push(text("mass_error"));
    }
    if over(limits, "max_abs_residual", residual.map(f64::abs)) {
        reasons.push(text("residual"));
    }
    let step = match (last, obs) {
        (Some(a), Some(b)) if a > 0. => Some(100. * (b - a) / a),
        _ => None,
    };
    Ok(Obj::new()
        .put("control", link(f))
        .put("observed", opt(obs))
        .put("corrected", opt(metric(e, "corrected")))
        .put("rt", opt(rt))
        .put("ppm", opt(ppm))
        .put("residual", opt(residual))
        .put("step_pct", opt(step))
        .put("reasons", Value::Arr(reasons))
        .done())
}
fn summary(points: &[Value], limits: &Value) -> (Value, Value) {
    let (mut n, mut mean, mut m2) = (0_u32, 0., 0.);
    for point in points {
        let obs = metric(point, "observed");
        if let Some(x) = obs {
            n += 1;
            let delta = x - mean;
            mean += delta / f64::from(n);
            m2 += delta * (x - mean);
        }
    }
    let mut reasons = Vec::new();
    let cv = if n < 2 {
        reasons.push(text("too_few_controls"));
        None
    } else if mean == 0. {
        reasons.push(text("zero_mean"));
        None
    } else {
        Some(100. * (m2 / f64::from(n - 1)).sqrt() / mean.abs())
    };
    if over(limits, "max_cv_pct", cv) {
        reasons.push(text("replicate_cv"));
    }
    (opt(cv), Value::Arr(reasons))
}
fn series(files: &[&Value], qc: &str, row: &Value, settings: &Value) -> Result<Value> {
    let limits = object(settings, "limits")?;
    let evidence = object(settings, "evidence")?;
    let cells = row.get("cells").ok_or_else(bad)?.arr();
    let mut points = Vec::new();
    let mut intervals = Vec::new();
    let mut samples = Vec::new();
    let mut previous = None;
    let mut last = None;
    for f in files {
        if !control(f) {
            if matches!(label(f, "role"), "sample" | "t0") {
                samples.push(link(f));
            }
            continue;
        }
        if kind(f) != qc {
            continue;
        }
        let point = point(f, cells, limits, evidence, last)?;
        let step = metric(&point, "step_pct");
        let mut flags = point.get("reasons").ok_or_else(bad)?.arr().to_vec();
        if let Some(prev) = previous {
            if last.is_none() {
                flags.push(text("missing_start_response"));
            }
            if over(limits, "max_gap", Some(order(f) - order(prev))) {
                flags.push(text("control_gap"));
            }
            if over(limits, "max_step_pct", step.map(f64::abs)) {
                flags.push(text("step"));
            }
        } else if !samples.is_empty() {
            flags.push(text("missing_start_control"));
        }
        if previous.is_some() || !samples.is_empty() {
            intervals.push(interval(previous, Some(f), &mut samples, flags));
        }
        last = metric(&point, "observed");
        points.push(point);
        previous = Some(*f);
    }
    if !samples.is_empty() {
        intervals.push(interval(
            previous,
            None,
            &mut samples,
            vec![text("missing_end_control")],
        ));
    }
    let (cv, reasons) = summary(&points, limits);
    let [method, matrix, instrument, batch] = group(files[0]);
    Ok(Obj::new()
        .put("row_uid", text(label(row, "row_uid")))
        .put("method", text(method))
        .put("matrix", text(matrix))
        .put("instrument", text(instrument))
        .put("batch", text(batch))
        .put("qc_kind", text(qc))
        .put("limit_version", text(label(limits, "version")))
        .put("points", Value::Arr(points))
        .put("intervals", Value::Arr(intervals))
        .put("cv_pct", cv)
        .put("reasons", reasons)
        .done())
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let ions = object(settings, "ions")?;
    let mut groups = BTreeMap::new();
    let mut excluded = Vec::new();
    for file in inputs.get("files").ok_or_else(bad)?.arr() {
        let g = group(file);
        if g.contains(&"") || order(file) <= 0. {
            excluded.push(link(file));
            continue;
        }
        groups.entry(g).or_insert_with(Vec::new).push(file);
    }
    let rows = inputs.get("rows").ok_or_else(bad)?.arr();
    let mut result = Vec::new();
    for files in groups.values_mut() {
        mzlab_core::sortc::slice_by(files, |a, b| order(a).total_cmp(&order(b)));
        if files.windows(2).any(|w| order(w[0]) == order(w[1])) {
            excluded.extend(files.iter().map(|f| link(f)));
            continue;
        }
        let mut kinds: Vec<_> = files
            .iter()
            .filter(|f| control(f))
            .map(|f| kind(f))
            .collect();
        mzlab_core::sortc::slice_ord(&mut kinds);
        kinds.dedup();
        if kinds.is_empty() {
            kinds.push("");
        }
        for row in rows {
            let opts = object(ions, label(row, "row_uid"))?;
            validate(object(opts, "limits")?)?;
            for k in &kinds {
                result.push(series(files, k, row, opts)?);
            }
        }
    }
    Ok(Obj::new()
        .put("series", Value::Arr(result))
        .put("unresolved_group_or_order", Value::Arr(excluded))
        .done())
}

#[cfg(test)]
use mzlab_core::json::parse;
#[cfg(test)]
fn report(records: &[(&str, u32, Option<f64>)], config: &str) -> Result<Value> {
    let mut files = Vec::new();
    let mut cells = Vec::new();
    for (i, (batch, position, response)) in records.iter().enumerate() {
        let id = text(&format!("f{i}"));
        files.push(
            Obj::new()
                .put("file_uid", id.clone())
                .put("injection", id.clone())
                .put("batch", text(batch))
                .put("method", text("A"))
                .put("instrument", text("B"))
                .put("matrix", text("C"))
                .put("order", num(*position as f64))
                .put(
                    "role",
                    text(if response.is_some() { "qc" } else { "sample" }),
                )
                .done(),
        );
        cells.push(
            Obj::new()
                .put("file_uid", id)
                .put("signal", text("detected"))
                .put("area", opt(*response))
                .done(),
        );
    }
    let row = Obj::new()
        .put("row_uid", text("ion"))
        .put("cells", Value::Arr(cells))
        .done();
    let input = Obj::new()
        .put("files", Value::Arr(files))
        .put("rows", Value::Arr(vec![row]))
        .done();
    evaluate(&input, &parse(config.as_bytes())?)
}
#[cfg(test)]
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).unwrap().arr()
}
#[test]
fn stable_and_missing_calibration() {
    let r = report(&[("a", 2, Some(10.)), ("a", 1, Some(10.))], "{}").unwrap();
    let s = &arr(&r, "series")[0];
    assert_eq!(metric(s, "cv_pct"), Some(0.));
    assert!(arr(s, "reasons").is_empty());
    assert!(matches!(
        arr(s, "points")[0].get("residual"),
        Some(Value::Null)
    ));
}
#[test]
fn step_links_only_interior_samples() {
    let data = [
        ("a", 3, Some(20.)),
        ("a", 1, Some(10.)),
        ("a", 2, None),
        ("a", 4, None),
    ];
    let r=report(&data,r#"{"ions":{"ion":{"limits":{"version":"v1","max_step_pct":90,"max_gap":2,"max_abs_ppm":5},"evidence":{"f0":{"corrected":12,"ppm":-6}}}}}"#).unwrap();
    let s = &arr(&r, "series")[0];
    let p = &arr(s, "points")[1];
    assert_eq!(metric(p, "observed"), Some(20.));
    assert_eq!(metric(p, "corrected"), Some(12.));
    let gaps = arr(s, "intervals");
    assert_eq!(arr(&gaps[0], "samples").len(), 1);
    assert_eq!(label(&arr(&gaps[0], "samples")[0], "file_uid"), "f2");
    assert_eq!(arr(&gaps[0], "reasons"), [text("mass_error"), text("step")]);
    assert_eq!(arr(&gaps[1], "reasons"), [text("missing_end_control")]);
    assert!(s.get("invalid").is_none());
    assert!(report(&data, r#"{"ions":{"ion":{"limits":{"max_gap":1}}}}"#).is_err());
}
#[test]
fn sparse_and_zero_mean_never_pass_by_default() {
    let r = report(
        &[
            ("a", 1, Some(0.)),
            ("a", 2, Some(0.)),
            ("b", 1, None),
            ("b", 2, Some(5.)),
        ],
        "{}",
    )
    .unwrap();
    let series = arr(&r, "series");
    assert_eq!(series.len(), 2);
    for (s, k) in series.iter().zip(["zero_mean", "too_few_controls"]) {
        assert_eq!(arr(s, "reasons"), [text(k)]);
        assert!(metric(s, "cv_pct").is_none());
    }
    assert_eq!(
        arr(&arr(&series[1], "intervals")[0], "reasons"),
        [text("missing_start_control")]
    );
}
