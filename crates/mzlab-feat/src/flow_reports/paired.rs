//! One independent pair per explicit pair ID, with group labels from settings
//! reference and treatment. Area by default. For measure=quantity require unit
//! and method_version across the entire series. Never infer removal or kinetics.
//! A time zero is a control for the other reports. Here it is the usual
//! "before": an explicit pair ID and group make it a member of its pair.
//! Two-sided exact sign test (ties omitted), BH across all requested rows,
//! counting untestable rows in family size. SE refers to the mean difference.
use super::bad;
use mzlab_core::{
    json::Value,
    jsonb::{num, opt, text, Obj},
    sortc, Result,
};
use std::collections::{BTreeMap, BTreeSet};

fn tag<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("").trim()
}
fn list<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    match v.get(k) {
        Some(Value::Arr(a)) => Ok(a),
        _ => Err(bad()),
    }
}
type Pairs<'a> = BTreeMap<&'a str, [Vec<&'a str>; 2]>;
fn layout<'a>(files: &'a [Value], groups: [&str; 2]) -> Result<(Pairs<'a>, Vec<Value>)> {
    let mut pairs = Pairs::new();
    let mut skipped = vec![];
    let mut samples = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for f in files {
        let id = tag(f, "file_uid");
        if id.is_empty() || !ids.insert(id) {
            return Err(bad());
        }
        let pair = tag(f, "pair");
        let sample = tag(f, "sample");
        let side = groups.iter().position(|g| *g == tag(f, "group"));
        if tag(f, "role") != "sample" {
            if !pair.is_empty() && side.is_some() {
                skipped.push(text(id));
            }
            continue;
        }
        if pair.is_empty()
            || side.is_none()
            || sample.is_empty()
            || !tag(f, "sample_exclusion").is_empty()
        {
            skipped.push(text(id));
            continue;
        }
        if !samples.insert(sample) {
            return Err(bad());
        }
        if let Some(i) = side {
            pairs.entry(pair).or_default()[i].push(id);
        }
    }
    Ok((pairs, skipped))
}

/// The files with each time zero that names a pair and one of the two groups read as a sample. One injection per physical sample, the original
/// and the earliest first; a sample the shared projection already represents keeps that injection.
fn with_time_zero(files: &[Value], groups: [&str; 2]) -> Vec<Value> {
    let mut out = files.to_vec();
    let named = |f: &Value| {
        !tag(f, "pair").is_empty()
            && !tag(f, "sample").is_empty()
            && groups.contains(&tag(f, "group"))
    };
    let mut seen: BTreeSet<&str> = files
        .iter()
        .filter(|f| tag(f, "role") == "sample" && tag(f, "sample_exclusion").is_empty())
        .map(|f| tag(f, "sample"))
        .collect();
    let mut zero: Vec<usize> = (0..files.len())
        .filter(|i| tag(&files[*i], "role") == "t0" && named(&files[*i]))
        .collect();
    let rank = |i: usize| {
        let f = &files[i];
        let again = f.get("reinjection").and_then(Value::bool) == Some(true);
        let order = f.get("order").and_then(Value::f64).unwrap_or(0.);
        (again, order, tag(f, "file_uid"))
    };
    sortc::slice_by(&mut zero, |a, b| {
        let (x, y) = (rank(*a), rank(*b));
        x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)).then(x.2.cmp(y.2))
    });
    for i in zero {
        if seen.insert(tag(&files[i], "sample")) {
            if let Value::Obj(fields) = &mut out[i] {
                for (name, v) in fields.iter_mut() {
                    match name.as_str() {
                        "role" => *v = text("sample"),
                        "sample_exclusion" => *v = text(""),
                        _ => (),
                    }
                }
            }
        }
    }
    out
}

// Sum the lower binomial tail relative to its largest term. Avoid underflow
// from starting with 2^-n for large cohorts.
fn sign(up: usize, down: usize) -> Option<f64> {
    let n = up + down;
    if n == 0 {
        return None;
    }
    let k = up.min(down);
    if n - 2 * k <= 1 {
        return Some(1.);
    }
    let mut log = -(n as f64) * std::f64::consts::LN_2;
    let mut sum = 1.;
    for i in 1..=k {
        let ratio = (n - i + 1) as f64 / i as f64;
        log += libm::log(ratio);
        sum = 1. + sum / ratio;
    }
    Some((2. * libm::exp(log) * sum).min(1.))
}

fn value(
    row: &Value,
    file: Option<&Value>,
    cell: &Value,
    q: Option<&Value>,
    settings: &Value,
) -> Option<f64> {
    if tag(cell, "signal") != "detected" {
        return None;
    }
    if q.is_some_and(|q| tag(q, "validity") != "valid" || tag(q, "censor") != "none") {
        return None;
    }
    if tag(settings, "measure") == "quantity" {
        let q = q?;
        if ["unit", "method_version"]
            .iter()
            .any(|k| tag(q, k) != tag(settings, k))
        {
            return None;
        }
        return super::coverage::eligibility(row, file?, cell, q, tag(settings, "unit"))
            .ok()?
            .value;
    }
    cell.get("area")?
        .f64()
        .filter(|x| x.is_finite() && *x >= 0.)
}
fn row(
    r: &Value,
    pairs: &Pairs<'_>,
    files: &BTreeMap<&str, &Value>,
    quant: Option<&Value>,
    s: &Value,
) -> Result<(Obj, Option<f64>)> {
    let mut cells = BTreeMap::new();
    for c in list(r, "cells")? {
        let id = tag(c, "file_uid");
        let quantity = quant.and_then(|q| q.get(id));
        let response = value(r, files.get(id).copied(), c, quantity, s);
        if id.is_empty() || cells.insert(id, response).is_some() {
            return Err(bad());
        }
    }
    let mut details = vec![];
    let (mut n, mut up, mut down) = (0usize, 0usize, 0usize);
    let (mut mean, mut ss) = (0., 0.);
    for (id, [a, b]) in pairs {
        let mut out = Obj::new()
            .put("pair", text(id))
            .put(
                "reference_files",
                Value::Arr(a.iter().map(|f| text(f)).collect()),
            )
            .put(
                "treatment_files",
                Value::Arr(b.iter().map(|f| text(f)).collect()),
            );
        let reason = match (a.as_slice(), b.as_slice()) {
            ([x], [y]) => match (
                cells.get(x).copied().flatten(),
                cells.get(y).copied().flatten(),
            ) {
                (Some(x), Some(y)) => {
                    let d = y - x;
                    n += 1;
                    up += usize::from(d > 0.);
                    down += usize::from(d < 0.);
                    let delta = d - mean;
                    mean += delta / n as f64;
                    ss += delta * (d - mean);
                    out = out
                        .put("reference", num(x))
                        .put("treatment", num(y))
                        .put("difference", num(d))
                        .put(
                            "ratio",
                            opt((x > 0.).then(|| y / x).filter(|v| v.is_finite())),
                        );
                    ""
                }
                _ => "unusable_measurement",
            },
            ([], _) | (_, []) => "missing_member",
            _ => "ambiguous_members",
        };
        details.push(out.put("exclusion", text(reason)).done());
    }
    let p = sign(up, down);
    let se = (n > 1).then(|| libm::sqrt(ss / (n - 1) as f64 / n as f64));
    Ok((
        Obj::new()
            .put("row_uid", text(tag(r, "row_uid")))
            .put("pairs", Value::Arr(details))
            .i("n", n as i64)
            .i("unpaired", (pairs.len() - n) as i64)
            .i("increased", up as i64)
            .i("decreased", down as i64)
            .i("ties", (n - up - down) as i64)
            .put("mean_difference", opt((n > 0).then_some(mean)))
            .put("se", opt(se))
            .put("p", opt(p)),
        p,
    ))
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let groups = [tag(settings, "reference"), tag(settings, "treatment")];
    if groups.contains(&"") || groups[0] == groups[1] {
        return Ok(Obj::new().put("status", text("choose_two_groups")).done());
    }
    let measure = match tag(settings, "measure") {
        "" | "area" => "area",
        "quantity"
            if !tag(settings, "unit").is_empty() && !tag(settings, "method_version").is_empty() =>
        {
            "quantity"
        }
        _ => return Err(bad()),
    };
    let files = with_time_zero(list(inputs, "files")?, groups);
    let (pairs, skipped) = layout(&files, groups)?;
    let by_id = files.iter().map(|f| (tag(f, "file_uid"), f)).collect();
    let mut rows = vec![];
    let mut tests = vec![];
    let mut family = BTreeSet::new();
    for r in list(inputs, "rows")? {
        let id = tag(r, "row_uid");
        if id.is_empty() || !family.insert(id) {
            return Err(bad());
        }
        let (item, p) = row(
            r,
            &pairs,
            &by_id,
            inputs.get("quantities").and_then(|q| q.get(id)),
            settings,
        )?;
        if let Some(p) = p {
            tests.push((rows.len(), p))
        }
        rows.push(item.put("q", Value::Null));
    }
    sortc::slice_by(&mut tests, |a, b| a.1.total_cmp(&b.1));
    let mut q = 1f64;
    for (i, (index, p)) in tests.iter().enumerate().rev() {
        q = q.min(p * rows.len() as f64 / (i + 1) as f64);
        rows[*index].set("q", num(q));
    }
    let mut out = Obj::new()
        .put("reference", text(groups[0]))
        .put("treatment", text(groups[1]))
        .put("measure", text(measure))
        .put("direction", text("treatment_minus_reference"))
        .put("test", text("two_sided_exact_sign"))
        .put("adjustment", text("BH_all_rows"))
        .i("family_size", rows.len() as i64)
        .put("excluded_files", Value::Arr(skipped))
        .put(
            "rows",
            Value::Arr(rows.into_iter().map(Obj::done).collect()),
        );
    if measure == "quantity" {
        for k in ["unit", "method_version"] {
            out.set(k, text(tag(settings, k)));
        }
    }
    Ok(out.done())
}

#[cfg(test)]
fn fixture(censor: bool) -> Value {
    let mut files = vec![];
    let mut cells = vec![];
    for (id, p, g, x) in [
        ("a", "1", "before", 0.),
        ("b", "1", "after", 4.),
        ("c", "2", "before", 5.),
        ("d", "2", "after", 3.),
        ("e", "3", "after", 8.),
    ] {
        files.push(
            Obj::new()
                .put("pair", text(p))
                .put("sample", text(id))
                .put("file_uid", text(id))
                .put("role", text("sample"))
                .put("group", text(g))
                .done(),
        );
        cells.push(
            Obj::new()
                .put("file_uid", text(id))
                .put("signal", text("detected"))
                .put("area", num(x))
                .done(),
        );
    }
    files.reverse();
    cells.rotate_left(2);
    let r = Obj::new()
        .put("row_uid", text("r"))
        .put("cells", Value::Arr(cells))
        .done();
    let mut inputs = Obj::new()
        .put("rows", Value::Arr(vec![r]))
        .put("files", Value::Arr(files));
    if censor {
        inputs.set(
            "quantities",
            super::parse(br#"{"r":{"d":{"validity":"valid","censor":"below_detection"}}}"#)
                .unwrap(),
        );
    }
    let settings = super::parse(br#"{"reference":"before","treatment":"after"}"#).unwrap();
    let report = evaluate(&inputs.done(), &settings).unwrap();
    list(&report, "rows").unwrap()[0].clone()
}
#[test]
fn shuffled_and_unpaired() {
    let r = fixture(false);
    assert_eq!(r.get("n"), Some(&num(2.)));
    assert_eq!(r.get("unpaired"), Some(&num(1.)));
    assert_eq!(r.get("mean_difference"), Some(&num(1.)));
    assert_eq!(r.get("se"), Some(&num(3.)));
    assert_eq!(r.get("q"), Some(&num(1.)));
    let pairs = list(&r, "pairs").unwrap();
    assert_eq!(pairs[0].get("ratio"), Some(&Value::Null));
    assert_eq!(pairs[1].get("ratio"), Some(&num(0.6)));
    assert_eq!(tag(&pairs[2], "exclusion"), "missing_member");
}
#[test]
fn censored_and_tiny() {
    let r = fixture(true);
    assert_eq!(r.get("n"), Some(&num(1.)));
    assert_eq!(r.get("se"), Some(&Value::Null));
    assert_eq!(r.get("mean_difference"), Some(&num(4.)));
    assert!(r.get("kinetics").is_none() && r.get("removal").is_none());
    assert_eq!(sign(0, 0), None);
    assert!((sign(5, 1).unwrap() - 14. / 64.).abs() < 1e-12);
}
#[test]
fn paired_quantities_are_on_the_sample_scale() {
    let settings=super::parse(br#"{"reference":"before","treatment":"after","measure":"quantity","unit":"ng/L","method_version":"v1"}"#).unwrap();
    let input = r#"{"files":[
      {"file_uid":"a","pair":"1","sample":"A","group":"before","role":"sample","matrix":"water"},
      {"file_uid":"b","pair":"1","sample":"B","group":"after","role":"sample","matrix":"water"}],
      "rows":[{"row_uid":"r","level":"L1","cells":[
      {"file_uid":"a","acquisition":"acquired","signal":"detected","area":40},
      {"file_uid":"b","acquisition":"acquired","signal":"detected","area":20}]}],
      "quantities":{"r":{"a":{"value":10,"dilution":1,Q},"b":{"value":5,"dilution":3,Q}}}}"#
      .replace("Q",r#""kind":"calibrated","validity":"valid","approved":true,"limit_source":"lab","censor":"none","unit":"ng/L","method_version":"v1","lod":0.1,"loq":1,"cal_min":1,"cal_max":100"#);
    let run = |src: &str| {
        let report = evaluate(&super::parse(src.as_bytes()).unwrap(), &settings).unwrap();
        list(&report, "rows").unwrap()[0].clone()
    };
    let r = run(&input);
    let p = &list(&r, "pairs").unwrap()[0];
    for (key, x) in [
        ("reference", 10.),
        ("treatment", 15.),
        ("ratio", 1.5),
        ("difference", 5.),
    ] {
        assert_eq!(p.get(key), Some(&num(x)));
    }
    assert_eq!(r.get("increased"), Some(&num(1.)));
    for invalid in [
        input.replace("\"dilution\":3,", ""),
        input.replace("\"dilution\":3", "\"dilution\":0"),
        input.replace("true", "false"),
        input.replace("\"value\":5,", ""),
        input.replace("L1", "L2"),
        input.replace("calibrated", "estimated"),
        input.replace("\"value\":5", "\"value\":101"),
        input.replace("v1", "v2"),
        input.replace("ng/L", "mg/L"),
    ] {
        assert_eq!(run(&invalid).get("n"), Some(&num(0.)));
    }
}
#[test]
fn a_time_zero_is_the_before_of_its_pair() {
    let settings = super::parse(br#"{"reference":"before","treatment":"after"}"#).unwrap();
    let file = |id: &str, pair: &str, sample: &str, group: &str, role: &str, order: u32| {
        let out = if role == "sample" { "" } else { "control" };
        format!(
            r#"{{"file_uid":"{id}","pair":"{pair}","sample":"{sample}","group":"{group}","role":"{role}","sample_exclusion":"{out}","order":{order},"reinjection":false}}"#
        )
    };
    let files = [
        file("a", "1", "A", "before", "t0", 3),
        file("b", "1", "B", "after", "sample", 4),
        // the same vial again, earlier: one injection represents it
        file("c", "1", "A", "before", "t0", 1),
        // a time zero of a sample that the after side already represents, one without a pair, and a control
        file("d", "2", "E", "before", "t0", 5),
        file("e", "2", "E", "after", "sample", 6),
        file("f", "", "F", "before", "t0", 7),
        file("g", "2", "G", "before", "qc", 8),
    ];
    let cells: Vec<_> = ["a", "b", "c", "d", "e", "f", "g"]
        .iter()
        .enumerate()
        .map(|(i, id)| {
            format!(
                r#"{{"file_uid":"{id}","signal":"detected","area":{}}}"#,
                i + 1
            )
        })
        .collect();
    let src = format!(
        r#"{{"files":[{}],"rows":[{{"row_uid":"r","cells":[{}]}}]}}"#,
        files.join(","),
        cells.join(",")
    );
    let report = evaluate(&super::parse(src.as_bytes()).unwrap(), &settings).unwrap();
    let r = &list(&report, "rows").unwrap()[0];
    // pair 1: area 2 after, area 3 of the earliest time zero before
    assert_eq!(r.get("n"), Some(&num(1.)));
    assert_eq!(r.get("mean_difference"), Some(&num(-1.)));
    let pairs = list(r, "pairs").unwrap();
    assert_eq!(tag(&pairs[1], "exclusion"), "missing_member");
    let out: Vec<_> = list(&report, "excluded_files")
        .unwrap()
        .iter()
        .filter_map(Value::str)
        .collect();
    assert_eq!(out, ["a", "d", "g"]);
}
