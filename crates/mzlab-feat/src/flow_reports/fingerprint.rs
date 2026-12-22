//! Exploratory injection fingerprints. Fit on independent samples only.
//! Positive complete-case log2 areas, mean centred without variance scaling.
//! Distances use all selected features, never just the displayed PCs.
//! Missing supplementary coordinates preclude a distance, not a partial match.
use super::{bad, Result, Value};
use mzlab_core::{
    jsonb::{num, text, Obj},
    pca::{pca_analysis, PcaOpts, MIN_SAMPLES},
    sortc,
};
use std::collections::{BTreeMap, BTreeSet};

fn label<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}
fn array<'a>(v: &'a Value, k: &str) -> Result<&'a [Value]> {
    match v.get(k) {
        Some(Value::Arr(a)) => Ok(a),
        _ => Err(bad()),
    }
}
fn independent(f: &Value) -> bool {
    label(f, "role") == "sample"
        && !label(f, "sample").is_empty()
        && label(f, "sample_exclusion").is_empty()
        && f.get("reinjection") != Some(&Value::Bool(true))
}
fn batches(files: &[Value]) -> Value {
    let mut counts = BTreeMap::new();
    let mut groups = BTreeSet::new();
    let mut by_batch = BTreeMap::new();
    let mut missing = false;
    for f in files.iter().filter(|f| independent(f)) {
        let (g, b) = (label(f, "group"), label(f, "batch"));
        missing |= g.is_empty() || b.is_empty();
        groups.insert(g);
        by_batch.entry(b).or_insert_with(BTreeSet::new).insert(g);
        *counts.entry((g, b)).or_insert(0i64) += 1;
    }
    let status = if missing || groups.len() < 2 {
        "unknown"
    } else if by_batch.values().all(|s| s.len() == 1) {
        "confounded"
    } else if by_batch.values().any(|s| s.len() != groups.len()) {
        "partial_overlap"
    } else {
        "shared_batches"
    };
    let table = counts
        .into_iter()
        .map(|((g, b), n)| {
            Obj::new()
                .put("group", text(g))
                .put("batch", text(b))
                .i("n", n)
                .done()
        })
        .collect();
    Obj::new()
        .put("status", text(status))
        .put("counts", Value::Arr(table))
        .done()
}

struct Data<'a> {
    features: Vec<&'a str>,
    matrix: Vec<Vec<f64>>,
    profiles: Vec<Option<Vec<f64>>>,
    excluded: Vec<Value>,
}
fn prepare<'a>(files: &[Value], rows: &'a [Value], fit: &[usize]) -> Result<Data<'a>> {
    let mut d = Data {
        features: vec![],
        matrix: vec![],
        profiles: vec![Some(vec![]); files.len()],
        excluded: vec![],
    };
    let mut ids = BTreeSet::new();
    for row in rows {
        let id = label(row, "row_uid");
        if id.is_empty() || !ids.insert(id) {
            return Err(bad());
        }
        let cells = array(row, "cells")?;
        if cells.len() != files.len() {
            return Err(bad());
        }
        let mut values = vec![];
        for (c, f) in cells.iter().zip(files) {
            if label(c, "file_uid") != label(f, "file_uid") {
                return Err(bad());
            }
            values.push(
                c.get("area")
                    .and_then(Value::f64)
                    .filter(|x| x.is_finite() && *x > 0. && label(c, "signal") == "detected"),
            );
        }
        let present: Option<Vec<_>> = fit.iter().map(|i| values[*i]).collect();
        let reason = match present {
            None => "incomplete_or_nonpositive",
            Some(v) if v.windows(2).all(|w| libm::log2(w[0]) == libm::log2(w[1])) => "constant",
            Some(v) => {
                d.features.push(id);
                d.matrix.push(v);
                for (profile, x) in d.profiles.iter_mut().zip(values) {
                    if let Some(x) = x {
                        if let Some(p) = profile {
                            p.push(libm::log2(x));
                        }
                    } else {
                        *profile = None;
                    }
                }
                continue;
            }
        };
        d.excluded.push(
            Obj::new()
                .put("row_uid", text(id))
                .put("reason", text(reason))
                .done(),
        );
    }
    Ok(d)
}

fn nearest(files: &[Value], d: &Data<'_>, i: usize, role: &str) -> Value {
    let Some(x) = &d.profiles[i] else {
        return Value::Null;
    };
    let sample = label(&files[i], "sample");
    let mut best = None;
    for (j, f) in files.iter().enumerate() {
        let matches = match role {
            "repeat" => {
                !sample.is_empty()
                    && label(f, "sample") == sample
                    && matches!(label(f, "role"), "sample" | "reinjection")
            }
            "group" => {
                independent(f)
                    && !label(f, "group").is_empty()
                    && label(f, "group") == label(&files[i], "group")
                    && label(f, "sample") != sample
            }
            _ => label(f, "role") == role,
        };
        if i == j || !matches {
            continue;
        }
        let Some(y) = &d.profiles[j] else { continue };
        let ss = x.iter().zip(y).map(|(a, b)| (a - b) * (a - b)).sum::<f64>();
        if best.is_none_or(|(_, dist)| ss < dist) {
            best = Some((j, ss));
        }
    }
    let Some((j, ss)) = best else {
        return Value::Null;
    };
    let Some(y) = &d.profiles[j] else {
        return Value::Null;
    };
    let mut ranked: Vec<_> = x
        .iter()
        .zip(y)
        .enumerate()
        .map(|(k, (a, b))| (k, (a - b) * (a - b)))
        .collect();
    sortc::slice_by(&mut ranked, |a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let top = ranked
        .into_iter()
        .take(5)
        .filter(|(_, v)| *v > 0.)
        .map(|(k, v)| {
            Obj::new()
                .put("row_uid", text(d.features[k]))
                .put("squared_delta", num(v))
                .done()
        })
        .collect();
    Obj::new()
        .put("file_uid", text(label(&files[j], "file_uid")))
        .put("distance", num(libm::sqrt(ss)))
        .put("drivers", Value::Arr(top))
        .done()
}
fn scores(files: &[Value], d: &Data<'_>, fit: &[usize], pca: &Value) -> Result<Value> {
    let mut out = vec![];
    for (i, f) in files.iter().enumerate() {
        let mut o = Obj::new();
        for k in [
            "file_uid",
            "sample",
            "injection",
            "role",
            "group",
            "batch",
            "order",
            "sample_exclusion",
            "reinjection",
        ] {
            o.set(k, f.get(k).cloned().unwrap_or(Value::Null));
        }
        let fitted = fit.binary_search(&i).ok();
        let pc = fitted
            .and_then(|j| pca.get("scores")?.arr().get(j))
            .cloned()
            .unwrap_or(Value::Null);
        o = o.b("fit_sample", fitted.is_some()).put("scores", pc);
        if !d.features.is_empty() {
            o = o.b("complete_profile", d.profiles[i].is_some());
            if matches!(label(f, "role"), "sample" | "reinjection") {
                for role in ["repeat", "group", "blank", "qc"] {
                    o.set(&format!("nearest_{role}"), nearest(files, d, i, role));
                }
            }
        }
        out.push(o.done());
    }
    Ok(Value::Arr(out))
}
pub(super) fn evaluate(inputs: &Value, _settings: &Value) -> Result<Value> {
    let files = array(inputs, "files")?;
    let mut ids = BTreeSet::new();
    if files
        .iter()
        .any(|f| label(f, "file_uid").is_empty() || !ids.insert(label(f, "file_uid")))
    {
        return Err(bad());
    }
    let fit: Vec<_> = files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| independent(f).then_some(i))
        .collect();
    let d = prepare(files, array(inputs, "rows")?, &fit)?;
    let mut status = "exploratory";
    let mut pca = Value::Null;
    if fit.len() < MIN_SAMPLES {
        status = "too_few_samples";
    } else if d.features.len() < 2 {
        status = "too_few_features";
    } else {
        let opts = PcaOpts {
            scaling: "none".into(),
            transform: "log".into(),
            ..Default::default()
        };
        pca = pca_analysis(
            &d.matrix,
            &vec!["sample".to_string(); fit.len()],
            None,
            &opts,
        )
        .map_err(|_| bad())?;
        if array(&pca, "features")?.len() != d.features.len() {
            return Err(bad());
        }
    }
    let mut loadings = vec![];
    for (k, id) in d.features.iter().enumerate() {
        let loading = pca
            .get("loadings")
            .and_then(|v| v.arr().get(k))
            .cloned()
            .unwrap_or(Value::Null);
        loadings.push(
            Obj::new()
                .put("row_uid", text(id))
                .put("loadings", loading)
                .done(),
        );
    }
    let table = scores(files, &d, &fit, &pca)?;
    Ok(Obj::new()
        .put("status", text(status))
        .put("batch_overlap", batches(files))
        .put("transform", text("log2_area"))
        .put("scaling", text("mean_center"))
        .put("missing", text("complete_positive_detected_fit_samples"))
        .put("metric", text("euclidean_all_selected_log2_areas"))
        .put("scores", table)
        .put("features", Value::Arr(loadings))
        .put(
            "explained",
            pca.get("explained").cloned().unwrap_or(Value::Null),
        )
        .put("excluded", Value::Arr(d.excluded))
        .done())
}

#[cfg(test)]
fn fixture(tied: bool) -> Value {
    let ids = ["a", "b", "c", "d", "e", "r", "z", "q"];
    let files = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let role = match i {
                5 => "reinjection",
                6 => "blank",
                7 => "qc",
                _ => "sample",
            };
            let g = if i < 2 { "A" } else { "B" };
            Obj::new()
                .put("file_uid", text(id))
                .put("sample", text(if i == 5 { "a" } else { id }))
                .put("role", text(role))
                .put("group", text(g))
                .put("batch", text(g))
                .i("order", i as i64 + 1)
                .done()
        })
        .collect();
    let x = [2., 0.5, 1., 1., 1., 2., 2., 8.];
    let y = [1., 1., 2., 0.5, 1., 1., 1., 4.];
    let rows = [
        ("x", x),
        ("y", if tied { y } else { x }),
        ("constant", [1.; 8]),
        ("missing", [2., 0., 1., 2., 1., 2., 1., 2.]),
    ]
    .iter()
    .map(|(id, v)| {
        let cells = ids
            .iter()
            .zip(v)
            .map(|(f, x)| {
                Obj::new()
                    .put("file_uid", text(f))
                    .put("signal", text("detected"))
                    .put("area", num(*x))
                    .done()
            })
            .collect();
        Obj::new()
            .put("row_uid", text(id))
            .put("cells", Value::Arr(cells))
            .done()
    })
    .collect();
    Obj::new()
        .put("files", Value::Arr(files))
        .put("rows", Value::Arr(rows))
        .done()
}
#[test]
fn repeats_and_controls_do_not_change_fit() {
    let p = evaluate(&fixture(true), &Value::Null).unwrap();
    let scores = array(&p, "scores").unwrap();
    assert_eq!(scores.len(), 8);
    assert_eq!(label(&scores[0], "group"), "A");
    for key in ["nearest_repeat", "nearest_blank"] {
        assert_eq!(scores[0].get(key).unwrap().get("distance"), Some(&num(0.)));
    }
    assert_eq!(
        scores[0].get("nearest_group").unwrap().get("distance"),
        Some(&num(2.))
    );
    assert_eq!(
        scores[0].get("nearest_qc").unwrap().get("distance"),
        Some(&num(libm::sqrt(8.)))
    );
    assert_eq!(scores[6].get("scores"), Some(&Value::Null));
    assert_eq!(
        label(p.get("batch_overlap").unwrap(), "status"),
        "confounded"
    );
    assert_eq!(array(&p, "excluded").unwrap().len(), 2);
    assert_eq!(array(&p, "features").unwrap().len(), 2);
    assert_eq!(p, evaluate(&fixture(true), &Value::Null).unwrap());
}
#[test]
fn rank_deficient_and_tied() {
    for tied in [false, true] {
        let p = evaluate(&fixture(tied), &Value::Null).unwrap();
        let first = array(&p, "explained").unwrap()[0].f64().unwrap();
        assert!((first - if tied { 0.5 } else { 1. }).abs() < 1e-10);
        assert_eq!(array(&p, "scores").unwrap()[0].get("order"), Some(&num(1.)));
    }
}
