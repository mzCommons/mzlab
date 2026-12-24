//! Settings: sources.methods identifies the mapping. first and second are
//! method versions. file_methods maps file_uid to version. Each targets entry
//! gives unit and rows[version] for the same confirmed analyte. Require explicit
//! aliquots. tables[version] names the extra table of the request that holds the
//! method, when each instrument has a table of its own. Never pair polarities or compare raw areas.
use super::{array, bad, coverage, field, key, Result, Value};
use mzlab_core::jsonb::{opt, text, Obj};
use std::collections::{BTreeMap, BTreeSet};

fn label<'a>(v: &'a Value, k: &str) -> &'a str {
    key(v, k).unwrap_or("")
}

type Evidence = std::result::Result<coverage::Eligible, &'static str>;
struct Side<'a> {
    file: &'a str,
    rank: (bool, u32, &'a str),
    e: Evidence,
}
type Pair<'a> = [Option<Side<'a>>; 2];

fn side<'a>(
    file: &'a Value,
    row: &Value,
    c: &Value,
    q: &Value,
    unit: &str,
    method: &str,
) -> Result<Side<'a>> {
    let id = key(file, "file_uid")?;
    if key(c, "file_uid")? != id {
        return Err(bad());
    }
    let rank = (
        file.get("reinjection")
            .and_then(Value::bool)
            .unwrap_or(false),
        file.get("order").and_then(Value::f64).unwrap_or(0.) as u32,
        id,
    );
    // The common projection selects one injection across all methods.
    // Here select one per method and aliquot before looking at its outcome.
    // A time zero is a control elsewhere, but its aliquot is shared like any other.
    let mut f = file.clone();
    if let Value::Obj(fields) = &mut f {
        for (k, v) in fields {
            let time_zero = v.str() == Some("control") && label(file, "role") == "t0";
            if k == "sample_exclusion" && (time_zero || v.str() == Some("technical")) {
                *v = text("")
            }
        }
    }
    let e = if q.get("transition_complete").and_then(Value::bool) == Some(false) {
        Err("missing_transition")
    } else if label(q, "method_version") != method {
        Err("missing_or_mismatched_method")
    } else {
        coverage::eligibility(row, &f, c, q, unit)
    };
    Ok(Side { file: id, rank, e })
}

#[derive(Default)]
struct Stats {
    counts: [i64; 4],
    n: i64,
    mean: f64,
    m2: f64,
}
impl Stats {
    fn record(&mut self, x: &coverage::Eligible, y: &coverage::Eligible) -> Obj {
        let floor = x.loq.max(x.min).max(y.loq).max(y.min);
        let ceiling = x.max.min(y.max);
        let o = Obj::new()
            .n("floor", floor)
            .n("ceiling", ceiling)
            .put("first_value", opt(x.value))
            .put("second_value", opt(y.value));
        if floor > ceiling || [x, y].iter().any(|e| e.value.is_some_and(|v| v > ceiling)) {
            return o.put("reason", text("outside_shared_range"));
        }
        // Below-limit intervals are strictly below the common reporting floor.
        let a = x.value.is_some_and(|v| v >= floor);
        let b = y.value.is_some_and(|v| v >= floor);
        self.counts[2 * a as usize + b as usize] += 1;
        let o = o
            .b("first_positive", a)
            .b("second_positive", b)
            .b("discordant", a != b);
        match (x.value, y.value) {
            (Some(u), Some(v)) if a && b => {
                let diff = u - v;
                self.n += 1;
                let delta = diff - self.mean;
                self.mean += delta / self.n as f64;
                self.m2 += delta * (diff - self.mean);
                o.n("difference", diff).n("mean", u / 2. + v / 2.)
            }
            (Some(_), Some(_)) => o.put("reason", text("below_common_floor")),
            _ => o.put("reason", text("censored")),
        }
    }
    fn finish(self) -> Obj {
        let [nn, np, pn, pp] = self.counts;
        let total = nn + np + pn + pp;
        let p =
            (total > 0).then(|| mzlab_core::bench_stats::mcnemar_p_value(pn as usize, np as usize));
        let mut o = Obj::new()
            .i("neither", nn)
            .i("second_only", np)
            .i("first_only", pn)
            .i("both", pp)
            .i("binary_n", total)
            .put("mcnemar_exact", opt(p))
            .i("quantitative_n", self.n)
            .put("bias", opt((self.n > 0).then_some(self.mean)));
        if self.n >= 2 {
            let half = 1.96 * (self.m2 / (self.n - 1) as f64).sqrt();
            o = o.n("lower", self.mean - half).n("upper", self.mean + half);
        } else {
            o = o.put("limits_unavailable", text("insufficient_pairs"))
        }
        o
    }
}

fn summarize(matrix: &str, pairs: BTreeMap<&str, Pair<'_>>) -> Value {
    let mut stats = Stats::default();
    let mut rows = Vec::new();
    for (aliquot, pair) in pairs {
        let mut o = Obj::new().put("aliquot", text(aliquot));
        for (i, name) in ["first", "second"].into_iter().enumerate() {
            let reason = match &pair[i] {
                None => "missing_method",
                Some(s) => {
                    o = o.put(&format!("{name}_file"), text(s.file));
                    s.e.as_ref().err().copied().unwrap_or("")
                }
            };
            o = o.put(&format!("{name}_reason"), text(reason));
        }
        if let [Some(a), Some(b)] = pair
            && let (Ok(x), Ok(y)) = (a.e, b.e)
        {
            o = o.extend(stats.record(&x, &y))
        }
        rows.push(o.done());
    }
    stats
        .finish()
        .put("matrix", text(matrix))
        .put("pairs", Value::Arr(rows))
        .done()
}

fn target(inputs: &Value, settings: &Value, methods: [&str; 2], t: &Value) -> Result<Value> {
    let unit = key(t, "unit")?;
    let map = field(t, "rows")?;
    let assignments = field(settings, "file_methods")?;
    let mut groups = BTreeMap::new();
    let mut excluded = Vec::new();
    for (i, method) in methods.into_iter().enumerate() {
        // Without a name the method is in the main table of the request.
        let inputs = match settings.get("tables").and_then(|v| v.get(method)) {
            Some(name) => field(field(inputs, "tables")?, name.str().ok_or_else(bad)?)?,
            None => inputs,
        };
        let files = array(inputs, "files")?;
        let uid = key(map, method)?;
        let row = array(inputs, "rows")?
            .iter()
            .find(|r| label(r, "row_uid") == uid)
            .ok_or_else(bad)?;
        let cells = array(row, "cells")?;
        if cells.len() != files.len() {
            return Err(bad());
        }
        let qs = field(inputs, "quantities")?.get(uid);
        for (f, c) in files.iter().zip(cells) {
            let id = key(f, "file_uid")?;
            if label(assignments, id) != method || !matches!(label(f, "role"), "sample" | "t0") {
                continue;
            }
            let (matrix, aliquot) = (label(f, "matrix"), label(f, "aliquot"));
            if matrix.is_empty() || aliquot.is_empty() || label(f, "sample").is_empty() {
                excluded.push(text(id));
                continue;
            }
            let q = qs.and_then(|v| v.get(id)).unwrap_or(&Value::Null);
            let v = side(f, row, c, q, unit, method)?;
            let pair = groups
                .entry(matrix)
                .or_insert_with(BTreeMap::new)
                .entry(aliquot)
                .or_insert_with(Pair::default);
            if pair[i].as_ref().is_none_or(|s| v.rank < s.rank) {
                if let Some(old) = pair[i].replace(v) {
                    excluded.push(text(old.file))
                }
            } else {
                excluded.push(text(id))
            }
        }
    }
    let strata = groups.into_iter().map(|(m, p)| summarize(m, p)).collect();
    Ok(Obj::new()
        .put("unit", text(unit))
        .put("strata", Value::Arr(strata))
        .put("excluded_files", Value::Arr(excluded))
        .done())
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let Some(targets) = settings.get("targets") else {
        return Ok(Value::Null);
    };
    if !matches!(targets, Value::Obj(_)) {
        return Err(bad());
    }
    key(field(settings, "sources")?, "methods")?;
    let methods = [key(settings, "first")?, key(settings, "second")?];
    if methods[0] == methods[1] {
        return Err(bad());
    }
    if let Some(tables) = settings.get("tables") {
        // A misspelt method would silently fall back to the main table.
        let known = |k: &String| methods.contains(&k.as_str());
        if !matches!(tables, Value::Obj(_)) || !tables.entries().iter().all(|(k, _)| known(k)) {
            return Err(bad());
        }
    }
    let mut used = BTreeSet::new();
    let mut out = BTreeMap::new();
    for (id, t) in targets.entries() {
        for m in methods {
            if !used.insert((m, key(field(t, "rows")?, m)?)) {
                return Err(bad());
            }
        }
        out.insert(id.clone(), target(inputs, settings, methods, t)?);
    }
    Ok(Obj::new().put("schema",text("agreement/1")).put("settings",settings.clone())
        .put("provenance",field(inputs,"provenance")?.clone())
        .put("binary_rule",text("at_or_above_shared_reporting_floor"))
        .put("limits",text("first minus second, mean +/- 1.96 sample SD, independent aliquots, approximately normal differences with constant variance"))
        .put("targets",Value::Obj(out.into_iter().collect())).done())
}

#[cfg(test)]
fn point(value: Option<f64>) -> coverage::Eligible {
    coverage::Eligible {
        value,
        lod: 1.,
        loq: 2.,
        min: 1.,
        max: 20.,
        censor: if value.is_some() {
            "none"
        } else {
            "below_detection"
        },
    }
}

#[test]
fn swap_reverses_bias_and_censored_pairs_are_binary_only() {
    for sign in [-1., 1.] {
        let mut s = Stats::default();
        for v in [5., 7., 10.] {
            s.record(&point(Some(v + sign)), &point(Some(v)));
        }
        s.record(&point(None), &point(Some(3.)));
        let r = s.finish().done();
        for (k, n) in [
            ("quantitative_n", 3.),
            ("binary_n", 4.),
            ("second_only", 1.),
            ("bias", sign),
            ("lower", sign),
            ("upper", sign),
        ] {
            assert_eq!(r.get(k), Some(&Value::Num(n)));
        }
    }
    assert!(Stats::default().finish().done().get("upper").is_none());
}

#[test]
fn methods_share_aliquot_but_not_injection() {
    let input=super::parse(br#"{"provenance":"p","files":[
    {"file_uid":"a","sample":"s","matrix":"w","aliquot":"i","role":"sample"},
    {"file_uid":"b","sample":"s","matrix":"w","aliquot":"i","role":"sample","sample_exclusion":"technical"},
    {"file_uid":"c","sample":"s","matrix":"w","aliquot":"i","role":"sample","reinjection":true}],
    "rows":[{"row_uid":"r","level":"L1","cells":[
    {"file_uid":"a","signal":"detected","acquisition":"acquired"},
    {"file_uid":"b","signal":"detected","acquisition":"acquired"},
    {"file_uid":"c","signal":"detected","acquisition":"acquired"}]}],
    "quantities":{"r":{
    "a":{"method_version":"a","validity":"valid","kind":"calibrated","approved":true,"limit_source":"lab","dilution":1,"lod":1,"loq":2,"cal_min":2,"cal_max":20,"value":6,"unit":"ng/L","censor":"none"},
    "b":{"method_version":"b","validity":"valid","kind":"calibrated","approved":true,"limit_source":"lab","dilution":1,"lod":0.001,"loq":0.002,"cal_min":0.002,"cal_max":0.02,"value":0.005,"unit":"ug/L","censor":"none"}}}}"#).unwrap();
    let settings = super::parse(br#"{"file_methods":{"a":"a","b":"b","c":"b"}}"#).unwrap();
    let t = super::parse(br#"{"unit":"ng/L","rows":{"a":"r","b":"r"}}"#).unwrap();
    let out = target(&input, &settings, ["a", "b"], &t).unwrap();
    assert_eq!(array(&out, "excluded_files").unwrap(), &[text("c")]);
    assert_eq!(
        array(&out, "strata").unwrap()[0].get("bias"),
        Some(&Value::Num(1.))
    );
    let row = &array(&input, "rows").unwrap()[0];
    let f = &array(&input, "files").unwrap()[0];
    let c = &array(row, "cells").unwrap()[0];
    let q = Obj::new().b("transition_complete", false).done();
    assert_eq!(
        side(f, row, c, &q, "ng/L", "a").unwrap().e.err(),
        Some("missing_transition")
    );
    assert!(side(f, row, c, &Value::Null, "ng/L", "a")
        .unwrap()
        .e
        .is_err());
}

#[test]
fn an_aliquot_at_time_zero_is_a_shared_aliquot() {
    let q = |method: &str, value: u32| {
        format!(
            r#"{{"method_version":"{method}","validity":"valid","kind":"calibrated","approved":true,"limit_source":"lab","dilution":1,"lod":1,"loq":2,"cal_min":2,"cal_max":20,"value":{value},"unit":"ng/L","censor":"none"}}"#
        )
    };
    let file = |id: &str, role: &str| {
        format!(
            r#"{{"file_uid":"{id}","sample":"{id}","matrix":"w","aliquot":"i","role":"{role}","sample_exclusion":"control"}}"#
        )
    };
    let bias = |role: &str| {
        let src = format!(
            r#"{{"files":[{},{}],"rows":[{{"row_uid":"r","level":"L1","cells":[
            {{"file_uid":"a","signal":"detected","acquisition":"acquired"}},
            {{"file_uid":"b","signal":"detected","acquisition":"acquired"}}]}}],"quantities":{{"r":{{"a":{},"b":{}}}}}}}"#,
            file("a", role),
            file("b", role),
            q("a", 9),
            q("b", 5)
        );
        let settings = super::parse(br#"{"file_methods":{"a":"a","b":"b"}}"#).unwrap();
        let t = super::parse(br#"{"unit":"ng/L","rows":{"a":"r","b":"r"}}"#).unwrap();
        let input = super::parse(src.as_bytes()).unwrap();
        let out = target(&input, &settings, ["a", "b"], &t).unwrap();
        array(&out, "strata")
            .unwrap()
            .first()
            .and_then(|s| s.get("bias").cloned())
    };
    assert_eq!(bias("t0"), Some(Value::Num(4.)));
    // a QC with an aliquot stays a control
    assert_eq!(bias("qc"), None);
}
