//! settings.targets maps an analyte key to one representative row_uid, output
//! unit and optional max_lod and max_loq in that unit. This is an explicit
//! selection, never a sum over adducts. settings.samples[sample] supplies
//! site and period. Unmapped strata stay empty. Use the shared projection's
//! original injection and keep controls outside the physical sample count.
use super::{array, bad, coverage, field, key, Result, Value};
use crate::sortc::SortC;
use mzlab_core::jsonb::{opt, text, Obj};
use std::collections::{BTreeMap, BTreeSet};

fn label<'a>(v: &'a Value, k: &str) -> &'a str {
    key(v, k).unwrap_or("")
}

fn limit(t: &Value, k: &str) -> Result<f64> {
    match t.get(k) {
        None => Ok(f64::INFINITY),
        Some(x) => x
            .f64()
            .filter(|v| v.is_finite() && *v >= 0.)
            .ok_or_else(bad),
    }
}

#[derive(Default)]
struct Observation {
    signal: bool,
    detection: Option<bool>,
    quantity: Option<f64>,
    eligible: bool,
    reason: &'static str,
}

fn observe(row: &Value, f: &Value, c: &Value, q: &Value, t: &Value) -> Result<Observation> {
    let mut o = Observation {
        signal: label(c, "signal") == "detected"
            && label(c, "acquisition") == "acquired"
            && label(c, "detection_exclusion").is_empty(),
        ..Default::default()
    };
    let max_lod = limit(t, "max_lod")?;
    let max_loq = limit(t, "max_loq")?;
    let e = match coverage::eligibility(row, f, c, q, label(t, "unit")) {
        Ok(e) => e,
        Err(reason) => {
            o.reason = reason;
            return Ok(o);
        }
    };
    o.reason = if q.get("transition_complete").and_then(Value::bool) == Some(false) {
        "missing_transition"
    } else if e.lod > max_lod {
        "sensitivity"
    } else if (e.censor == "below_detection" && o.signal)
        || (e.censor == "below_quantification" && !o.signal)
    {
        "ambiguous_detection"
    } else {
        o.detection = Some(o.signal);
        if e.loq.max(e.min) > max_loq {
            "quantification_limit"
        } else {
            o.eligible = true;
            o.quantity = e.value;
            ""
        }
    };
    Ok(o)
}

#[derive(Default)]
struct Counts {
    total: i64,
    signals: i64,
    detected: i64,
    detect_n: i64,
    quant_n: i64,
    values: Vec<f64>,
    exclusions: BTreeMap<&'static str, i64>,
}
impl Counts {
    fn add(&mut self, o: &Observation) {
        self.total += 1;
        self.signals += i64::from(o.signal);
        self.detected += i64::from(o.detection == Some(true));
        self.detect_n += i64::from(o.detection.is_some());
        self.quant_n += i64::from(o.eligible);
        self.values.extend(o.quantity);
        if !o.reason.is_empty() {
            *self.exclusions.entry(o.reason).or_default() += 1;
        }
    }
    fn summary(mut self) -> Value {
        self.values.sortc_by(f64::total_cmp);
        let n = self.values.len();
        let median = (n > 0).then(|| {
            let a = self.values[(n - 1) / 2];
            a + (self.values[n / 2] - a) / 2.
        });
        let reasons = self
            .exclusions
            .into_iter()
            .fold(Obj::new(), |o, (k, n)| o.i(k, n));
        Obj::new()
            .i("samples", self.total)
            .i("signals", self.signals)
            .i("detected", self.detected)
            .i("detection_eligible", self.detect_n)
            .i("detection_excluded", self.total - self.detect_n)
            .i("quantified", n as i64)
            .i("quantification_eligible", self.quant_n)
            .i("quantification_excluded", self.total - self.quant_n)
            .put("exclusions", reasons.done())
            .put("median", opt(median))
            .put("maximum", opt(self.values.last().copied()))
            .done()
    }
}

fn target(inputs: &Value, settings: &Value, id: &str, t: &Value, row: &Value) -> Result<Value> {
    let files = array(inputs, "files")?;
    let cells = array(row, "cells")?;
    let uid = key(row, "row_uid")?;
    let qs = field(inputs, "quantities")?.get(uid);
    if files.len() != cells.len() {
        return Err(bad());
    }
    let mut totals = Counts::default();
    let mut groups = BTreeMap::new();
    let mut matrix = Vec::new();
    let mut seen = BTreeSet::new();
    for (f, c) in files.iter().zip(cells) {
        let fid = key(f, "file_uid")?;
        if key(c, "file_uid")? != fid {
            return Err(bad());
        }
        if !label(f, "sample_exclusion").is_empty() {
            continue;
        }
        let sample = key(f, "sample")?;
        if !seen.insert(sample) {
            return Err(bad());
        }
        let meta = settings
            .get("samples")
            .and_then(|v| v.get(sample))
            .unwrap_or(&Value::Null);
        let q = qs.and_then(|v| v.get(fid)).unwrap_or(&Value::Null);
        let o = observe(row, f, c, q, t)?;
        let strata = [
            label(meta, "site"),
            label(f, "matrix"),
            label(meta, "period"),
            label(q, "method_version"),
        ];
        totals.add(&o);
        groups.entry(strata).or_insert_with(Counts::default).add(&o);
        matrix.push(
            Obj::new()
                .put("sample", text(sample))
                .put("file_uid", text(fid))
                .put("stratum", dimensions(strata))
                .b("signal", o.signal)
                .put("detected", o.detection.map_or(Value::Null, Value::Bool))
                .b("quantification_eligible", o.eligible)
                .put("value", opt(o.quantity))
                .put("reason", text(o.reason))
                .done(),
        );
    }
    let breakdown = groups
        .into_iter()
        .map(|(k, v)| {
            Obj::new()
                .put("stratum", dimensions(k))
                .put("counts", v.summary())
                .done()
        })
        .collect();
    let kind = if label(row, "level") == "L1" {
        "confirmed"
    } else {
        "suspect"
    };
    Ok(Obj::new()
        .put("analyte", text(id))
        .put("row_uid", text(uid))
        .put("identity", text(kind))
        .put("unit", text(label(t, "unit")))
        .put("counts", totals.summary())
        .put("breakdown", Value::Arr(breakdown))
        .put("matrix", Value::Arr(matrix))
        .done())
}

fn dimensions([site, matrix, period, method]: [&str; 4]) -> Value {
    Obj::new()
        .put("site", text(site))
        .put("matrix", text(matrix))
        .put("period", text(period))
        .put("method_version", text(method))
        .done()
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let rows = array(inputs, "rows")?
        .iter()
        .map(|r| Ok((key(r, "row_uid")?, r)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let Value::Obj(targets) = field(settings, "targets")? else {
        return Err(bad());
    };
    let mut seen = BTreeSet::new();
    let mut output = BTreeMap::new();
    for (id, t) in targets {
        let uid = key(t, "row_uid")?;
        if id.trim().is_empty() || !seen.insert(uid) {
            return Err(bad());
        }
        let row = rows.get(uid).ok_or_else(bad)?;
        output.insert(id, target(inputs, settings, id, t, row)?);
    }
    Ok(Obj::new()
        .put("schema", text("occurrence/1"))
        .put(
            "rule",
            text("one_primary_per_sample_approved_calibration_l1_v1"),
        )
        .put("settings", settings.clone())
        .put("provenance", field(inputs, "provenance")?.clone())
        .put("targets", Value::Arr(output.into_values().collect()))
        .done())
}

#[cfg(test)]
fn fixture(level: &str) -> Value {
    let mut files = Vec::new();
    let mut cells = Vec::new();
    let mut qs = Obj::new();
    for i in 0..25 {
        let id = i.to_string();
        let excluded = if i == 24 { "technical" } else { "" };
        files.push(
            Obj::new()
                .put("file_uid", text(&id))
                .put("sample", text(&(i % 24).to_string()))
                .put("matrix", text("water"))
                .put("sample_exclusion", text(excluded))
                .done(),
        );
        cells.push(
            Obj::new()
                .put("file_uid", text(&id))
                .put("acquisition", text("acquired"))
                .put(
                    "signal",
                    text(if i < 8 || i == 24 {
                        "detected"
                    } else {
                        "absent"
                    }),
                )
                .done(),
        );
        let censor = if i < 5 {
            "none"
        } else if i < 8 {
            "below_quantification"
        } else {
            "below_detection"
        };
        qs = qs.put(
            &id,
            Obj::new()
                .put("method_version", text("v"))
                .put("limit_source", text("lab"))
                .put("unit", text("ng/L"))
                .put("validity", text("valid"))
                .put("kind", text("calibrated"))
                .b("approved", true)
                .b("transition_complete", i < 20)
                .put("censor", text(censor))
                .n("lod", 1.)
                .n("loq", if i == 19 { 6. } else { 2. })
                .n("cal_min", 2.)
                .n("cal_max", 20.)
                .n("dilution", 1.)
                .i("value", i + 2)
                .done(),
        );
    }
    let rows = ["r", "duplicate"]
        .into_iter()
        .map(|uid| {
            Obj::new()
                .put("row_uid", text(uid))
                .put("level", text(level))
                .put("cells", Value::Arr(cells.clone()))
                .done()
        })
        .collect();
    Obj::new()
        .put("files", Value::Arr(files))
        .put("rows", Value::Arr(rows))
        .put("quantities", Obj::new().put("r", qs.done()).done())
        .put("provenance", text("test"))
        .done()
}

#[cfg(test)]
fn report(input: &Value) -> Value {
    let settings = super::parse(
        br#"{"targets":{"a":{"row_uid":"r","unit":"ng/L","max_loq":5}},
        "samples":{"0":{"site":"local","period":"one"}}}"#,
    )
    .unwrap();
    evaluate(input, &settings)
        .unwrap()
        .get("targets")
        .unwrap()
        .at(0)
        .unwrap()
        .clone()
}

#[test]
fn independent_samples_and_distinct_denominators() {
    let r = report(&fixture("L1"));
    let counts = r.get("counts").unwrap();
    for (k, n) in [
        ("samples", 24.),
        ("detected", 8.),
        ("detection_eligible", 20.),
        ("quantified", 5.),
        ("quantification_eligible", 19.),
        ("median", 4.),
        ("maximum", 6.),
    ] {
        assert_eq!(counts.get(k), Some(&Value::Num(n)), "{k}");
    }
    assert_eq!(r.get("breakdown").unwrap().arr().len(), 2);
    let unknown = r.get("matrix").unwrap().at(20).unwrap();
    assert_eq!(unknown.get("detected"), Some(&Value::Null));
    assert_eq!(label(unknown, "reason"), "missing_transition");
}

#[test]
fn descriptive_only() {
    let mut input = fixture("L1");
    if let Value::Obj(obj) = &mut input {
        obj.iter_mut().find(|(k, _)| k == "quantities").unwrap().1 = Value::Obj(vec![]);
    }
    for r in [report(&fixture("L2")), report(&input)] {
        let c = r.get("counts").unwrap();
        assert_eq!(c.get("signals"), Some(&Value::Num(8.)));
        assert_eq!(c.get("detection_eligible"), Some(&Value::Num(0.)));
        assert_eq!(c.get("median"), Some(&Value::Null));
    }
}
