//! Descriptive pairs on the occurrence projection. Same explicit targets,
//! one representative per analyte. Never pool strata or infer an origin.
//! No significance tests. SD uses the fixed-margin hypergeometric null.
use super::{array, bad, field, key, occurrence, Result, Value};
use mzlab_core::jsonb::{opt, text, Obj};
use std::collections::BTreeMap;

const MAX_PAIRS: usize = 4096;
const MAX_ROWS: usize = 8192;
const MAX_VISITS: usize = 2_000_000;

#[derive(Default)]
struct Counts {
    n: i64,
    a: i64,
    b: i64,
    both: i64,
}

impl Counts {
    fn add(&mut self, x: bool, y: bool) {
        self.n += 1;
        self.a += i64::from(x);
        self.b += i64::from(y);
        self.both += i64::from(x && y);
    }
    fn finish(self) -> Obj {
        let (n, a, b) = (self.n as f64, self.a as f64, self.b as f64);
        let expected = (self.n > 0).then(|| a * b / n);
        let sd = (self.n > 1).then(|| (a * b * (n - a) * (n - b) / (n * n * (n - 1.))).sqrt());
        Obj::new()
            .i("eligible", self.n)
            .i("first_count", self.a)
            .i("second_count", self.b)
            .i("joint", self.both)
            .put("expected", opt(expected))
            .put("null_sd", opt(sd))
    }
}

type Stratum<'a> = (&'a str, &'a str, &'a str, &'a str);
fn scope(c: &Value) -> Option<Stratum<'_>> {
    let s = c.get("stratum")?;
    Some((
        key(s, "site").ok()?,
        key(s, "matrix").ok()?,
        key(s, "method_version").ok()?,
        s.get("period")?.str()?,
    ))
}

fn pair(a: &Value, b: &Value, room: usize) -> Result<Option<Value>> {
    let x = array(a, "matrix")?;
    let y = array(b, "matrix")?;
    if x.len() != y.len() {
        return Err(bad());
    }
    let mut groups = BTreeMap::new();
    for (left, right) in x.iter().zip(y) {
        if key(left, "sample")? != key(right, "sample")? {
            return Err(bad());
        }
        let Some(group) = scope(left) else { continue };
        if scope(right) != Some(group) {
            continue;
        }
        let (Some(l), Some(r)) = (
            field(left, "detected")?.bool(),
            field(right, "detected")?.bool(),
        ) else {
            continue;
        };
        groups
            .entry(group)
            .or_insert_with(Counts::default)
            .add(l, r);
        if groups.len() > room {
            return Ok(None);
        }
    }
    let mut strata = Vec::new();
    let mut n = 0;
    for ((site, matrix, method, period), counts) in groups {
        n += counts.n;
        strata.push(
            counts
                .finish()
                .put("site", text(site))
                .put("matrix", text(matrix))
                .put("method_version", text(method))
                .put("period", text(period))
                .done(),
        );
    }
    Ok(Some(
        Obj::new()
            .put("first", text(key(a, "analyte")?))
            .put("second", text(key(b, "analyte")?))
            .i("eligible", n)
            .i("excluded", x.len() as i64 - n)
            .put(
                "status",
                text(if n == 0 {
                    "no_common_coverage"
                } else {
                    "descriptive"
                }),
            )
            .put("strata", Value::Arr(strata))
            .done(),
    ))
}

fn enumerate(targets: &[Value], limit: usize, cancel: &dyn Fn() -> bool) -> Result<Value> {
    let total = (targets.len() as u64) * (targets.len().saturating_sub(1) as u64) / 2;
    let mut output = Vec::new();
    let mut room = MAX_ROWS;
    let mut visits = MAX_VISITS;
    'outer: for (i, a) in targets.iter().enumerate() {
        for b in &targets[i + 1..] {
            if cancel() {
                return Err(mzlab_core::Error::new("err.flow.cancelled"));
            }
            let samples = array(a, "matrix")?.len();
            if output.len() >= limit || samples > visits {
                break 'outer;
            }
            let Some(row) = pair(a, b, room)? else {
                break 'outer;
            };
            room -= array(&row, "strata")?.len();
            visits -= samples;
            output.push(row);
        }
    }
    let bytes = output.len() * 512 + (MAX_ROWS - room) * 1024;
    Ok(Obj::new()
        .put("schema", text("mixtures/1"))
        .put("mode", text("descriptive"))
        .n("possible_pairs", total as f64)
        .i("pair_limit", limit as i64)
        .b("truncated", (output.len() as u64) < total)
        .i("estimated_pair_bytes", bytes as i64)
        .put("pairs", Value::Arr(output))
        .done())
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    if settings.get("targets").is_none() {
        return Ok(Value::Null);
    }
    let limit = match settings.get("max_pairs") {
        None => MAX_PAIRS,
        Some(v) => v
            .f64()
            .filter(|x| x.is_finite() && *x >= 0. && x.fract() == 0.)
            .ok_or_else(bad)? as usize,
    }
    .min(MAX_PAIRS);
    let cancelled = settings.get("cancelled").and_then(Value::bool) == Some(true);
    if cancelled {
        return Err(mzlab_core::Error::new("err.flow.cancelled"));
    }
    let projection = occurrence::evaluate(inputs, settings)?;
    let targets = array(&projection, "targets")?;
    let mut report = enumerate(targets, limit, &|| cancelled)?;
    if let Value::Obj(ref mut obj) = report {
        for k in ["settings", "rule", "provenance"] {
            obj.push((k.into(), field(&projection, k)?.clone()));
        }
    }
    Ok(report)
}

#[cfg(test)]
fn synthetic(id: &str, start: usize, end: usize, method: &str) -> Value {
    let rows = (0..20)
        .map(|i| {
            Obj::new()
                .put("sample", text(&i.to_string()))
                .put("detected", Value::Bool((start..end).contains(&i)))
                .put(
                    "stratum",
                    Obj::new()
                        .put("site", text("s"))
                        .put("matrix", text("water"))
                        .put("period", text(""))
                        .put("method_version", text(method))
                        .done(),
                )
                .done()
        })
        .collect();
    Obj::new()
        .put("analyte", text(id))
        .put("matrix", Value::Arr(rows))
        .done()
}

#[test]
fn common_samples_and_symmetry() {
    let a = synthetic("a", 0, 10, "m");
    let b = synthetic("b", 2, 14, "m");
    for (x, y, n) in [(&a, &b, 10.), (&b, &a, 12.)] {
        let out = pair(x, y, 1).unwrap().unwrap();
        let v = &array(&out, "strata").unwrap()[0];
        for (k, z) in [
            ("first_count", n),
            ("eligible", 20.),
            ("joint", 8.),
            ("expected", 6.),
        ] {
            assert_eq!(v.get(k), Some(&Value::Num(z)));
        }
        assert!(v.get("null_sd").unwrap().f64().unwrap() > 0.);
    }
    let c = synthetic("c", 1, 2, "other");
    let none = pair(&a, &c, 1).unwrap().unwrap();
    assert_eq!(key(&none, "status").unwrap(), "no_common_coverage");
    assert!(pair(&a, &b, 0).unwrap().is_none());
    let targets = [a, b, c];
    assert_eq!(
        enumerate(&targets, 3, &|| true).unwrap_err().key,
        "err.flow.cancelled"
    );
    let cut = enumerate(&targets, 1, &|| false).unwrap();
    assert_eq!(field(&cut, "truncated").unwrap(), &Value::Bool(true));
    assert_eq!(array(&cut, "pairs").unwrap().len(), 1);
}

#[test]
fn sparse_stratum_has_no_variance_estimate() {
    let v = Counts {
        n: 1,
        a: 1,
        b: 0,
        both: 0,
    }
    .finish()
    .done();
    assert_eq!(v.get("null_sd"), Some(&Value::Null));
}
