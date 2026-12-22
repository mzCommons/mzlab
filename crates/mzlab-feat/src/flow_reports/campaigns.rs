//! One representative per analyte, as in occurrence. Pool only identical
//! matrices and method revisions. Compare original reporting frequencies to
//! the maximum valid reporting floor across campaigns, then raise it by 10%.
//! Retain every physical sample, including unclassifiable intervals.
use super::{array, bad, coverage, field, key, Result, Value};
use mzlab_core::jsonb::{opt, text, Obj};
use std::collections::{BTreeMap, BTreeSet};

type Evidence = std::result::Result<coverage::Eligible, &'static str>;
struct Sample<'a> {
    id: &'a str,
    file: &'a str,
    campaign: &'a str,
    evidence: Evidence,
}
fn floor(e: &coverage::Eligible) -> f64 {
    e.loq.max(e.min)
}

fn classify(e: &Evidence, threshold: Option<f64>) -> (Value, &'static str) {
    let e = match e {
        Ok(e) => e,
        Err(reason) => return (Value::Null, reason),
    };
    let Some(x) = threshold else {
        return (Value::Null, "no_common_scope");
    };
    if !x.is_finite() || x > e.max {
        return (Value::Null, "outside_calibration");
    }
    if let Some(v) = e.value {
        return (Value::Bool(v >= x), "");
    }
    let upper = if e.censor == "below_detection" {
        e.lod
    } else {
        e.loq
    };
    if upper <= x {
        (Value::Bool(false), "")
    } else {
        (Value::Null, "interval_crosses_limit")
    }
}

#[derive(Default)]
struct Rate {
    positive: i64,
    n: i64,
    excluded: i64,
}
impl Rate {
    fn record(&mut self, v: &Value) {
        match v.bool() {
            Some(b) => {
                self.n += 1;
                self.positive += i64::from(b)
            }
            None => self.excluded += 1,
        }
    }
    fn json(self) -> Value {
        let mut o = Obj::new()
            .i("positive", self.positive)
            .i("eligible", self.n)
            .i("excluded", self.excluded);
        if self.n > 0 {
            let n = self.n as f64;
            let p = self.positive as f64 / n;
            let z = 1.959963984540054;
            let d = 1. + z * z / n;
            let centre = (p + z * z / (2. * n)) / d;
            let half = z * (p * (1. - p) / n + z * z / (4. * n * n)).sqrt() / d;
            o = o
                .n("rate", p)
                .n("wilson95_low", (centre - half).max(0.))
                .n("wilson95_high", (centre + half).min(1.));
        }
        o.done()
    }
}

fn summarize(samples: Vec<Sample<'_>>) -> Obj {
    let mut eligible = BTreeSet::new();
    let mut common: f64 = 0.;
    for s in &samples {
        if let Ok(e) = &s.evidence {
            eligible.insert(s.campaign);
            common = common.max(floor(e));
        }
    }
    let threshold = (eligible.len() >= 2).then_some(common);
    let raised = threshold.map(|x| x * 1.1).filter(|v| v.is_finite());
    let mut rates = BTreeMap::new();
    let mut rows = Vec::new();
    let labels = ["original", "harmonized", "higher"];
    for s in samples {
        let group = rates.entry(s.campaign).or_insert_with(<[Rate; 3]>::default);
        let local = s.evidence.as_ref().ok().map(floor);
        let mut row = Obj::new()
            .put("sample", text(s.id))
            .put("file_uid", text(s.file))
            .put("campaign", text(s.campaign))
            .put("original_limit", opt(local));
        if let Ok(e) = &s.evidence {
            row = row
                .put("value", opt(e.value))
                .put("censor", text(e.censor))
                .n("lod", e.lod)
                .n("loq", e.loq)
        }
        for (i, x) in [local, threshold, raised].into_iter().enumerate() {
            let (v, reason) = classify(&s.evidence, x);
            group[i].record(&v);
            row = row
                .put(labels[i], v)
                .put(&format!("{}_reason", labels[i]), text(reason));
        }
        rows.push(row.done());
    }
    let totals = rates
        .into_iter()
        .map(|(id, counts)| {
            let mut o = Obj::new().put("campaign", text(id));
            for (k, r) in labels.into_iter().zip(counts) {
                o = o.put(k, r.json())
            }
            o.done()
        })
        .collect();
    Obj::new()
        .put("threshold", opt(threshold))
        .put("higher_threshold", opt(raised))
        .put("rates", Value::Arr(totals))
        .put("rows", Value::Arr(rows))
}

fn target(inputs: &Value, row: &Value, unit: &str) -> Result<Vec<Value>> {
    let files = array(inputs, "files")?;
    let cells = array(row, "cells")?;
    if cells.len() != files.len() {
        return Err(bad());
    }
    let qs = field(inputs, "quantities")?.get(key(row, "row_uid")?);
    let mut strata = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (f, c) in files.iter().zip(cells) {
        let file = key(f, "file_uid")?;
        if key(c, "file_uid")? != file {
            return Err(bad());
        }
        if f.get("sample_exclusion").and_then(Value::str) != Some("") {
            continue;
        }
        let id = key(f, "sample")?;
        if !seen.insert(id) {
            return Err(bad());
        }
        let q = qs.and_then(|v| v.get(file)).unwrap_or(&Value::Null);
        let method = key(q, "method_version").unwrap_or("");
        let matrix = key(f, "matrix").unwrap_or("");
        let campaign = key(f, "campaign").unwrap_or("");
        let evidence = if campaign.is_empty() {
            Err("missing_campaign")
        } else {
            coverage::eligibility(row, f, c, q, unit)
        };
        strata
            .entry((matrix, method))
            .or_insert_with(Vec::new)
            .push(Sample {
                id,
                file,
                campaign,
                evidence,
            });
    }
    Ok(strata
        .into_iter()
        .map(|((matrix, method), samples)| {
            summarize(samples)
                .put("matrix", text(matrix))
                .put("method_version", text(method))
                .done()
        })
        .collect())
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let Some(targets) = settings.get("targets") else {
        return Ok(Value::Null);
    };
    if !matches!(targets, Value::Obj(_)) {
        return Err(bad());
    }
    let rows = array(inputs, "rows")?
        .iter()
        .map(|r| Ok((key(r, "row_uid")?, r)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut seen = BTreeSet::new();
    let mut out = BTreeMap::new();
    for (id, t) in targets.entries() {
        let uid = key(t, "row_uid")?;
        let unit = key(t, "unit")?;
        if id.trim().is_empty() || !seen.insert(uid) {
            return Err(bad());
        }
        let groups = target(inputs, rows.get(uid).ok_or_else(bad)?, unit)?;
        out.insert(
            id,
            Obj::new()
                .put("analyte", text(id))
                .put("row_uid", text(uid))
                .put("unit", text(unit))
                .put("strata", Value::Arr(groups))
                .done(),
        );
    }
    Ok(Obj::new()
        .put("schema", text("campaigns/1"))
        .put("rule", text("at_or_above_max_loq_or_cal_min"))
        .put("settings", settings.clone())
        .put("provenance", field(inputs, "provenance")?.clone())
        .put("targets", Value::Arr(out.into_values().collect()))
        .done())
}

#[cfg(test)]
fn measurement(campaign: &'static str, loq: f64, value: Option<f64>) -> Sample<'static> {
    Sample {
        id: "test",
        file: "f",
        campaign,
        evidence: Ok(coverage::Eligible {
            lod: 1.,
            loq,
            min: 1.,
            max: 100.,
            value,
            censor: if value.is_some() {
                "none"
            } else {
                "below_quantification"
            },
        }),
    }
}

#[test]
fn changed_effort_and_reproducible_counts() {
    let mut missing = measurement("a", 1., None);
    missing.evidence = Err("missing_bound");
    let out = summarize(vec![
        measurement("a", 2., Some(3.)),
        measurement("a", 2., Some(6.)),
        missing,
        measurement("b", 5., None),
        measurement("b", 5., None),
        measurement("b", 5., Some(5.)),
        measurement("b", 5., Some(8.)),
    ])
    .done();
    assert_eq!(out.get("threshold"), Some(&Value::Num(5.)));
    for group in array(&out, "rates").unwrap() {
        let id = key(group, "campaign").unwrap();
        for name in ["original", "harmonized", "higher"] {
            let mut check = Rate::default();
            for row in array(&out, "rows").unwrap() {
                if key(row, "campaign").unwrap() == id {
                    check.record(field(row, name).unwrap())
                }
            }
            assert_eq!(group.get(name), Some(&check.json()));
        }
        assert_eq!(
            group.get("harmonized").unwrap().get("rate"),
            Some(&Value::Num(0.5))
        );
    }
}

#[test]
fn disjoint_scopes_and_unknowns() {
    let s = measurement("a", 5., None);
    assert_eq!(classify(&s.evidence, Some(3.)).1, "interval_crosses_limit");
    let o = summarize(vec![s]).done();
    assert_eq!(o.get("threshold"), Some(&Value::Null));
    let mut s = measurement("b", 5., None);
    s.evidence = Err("missing_bound");
    let o = summarize(vec![s]).done();
    let r = field(&array(&o, "rates").unwrap()[0], "harmonized").unwrap();
    assert_eq!(r.get("eligible"), Some(&Value::Num(0.)));
    assert!(r.get("rate").is_none());
}
