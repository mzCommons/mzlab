//! Descriptive evidence only. Resolve injection order once, before grouping by
//! method, so an intervening method cannot silently disappear from a sequence.
//! Join each file_uid with the enclosing row_uid to retrieve the source trace.
//! settings.blank_types may supply a field blank by file_uid when samples/1
//! has no type. A supplied type cannot contradict an explicit classification.
use super::{array, bad, field, key, Result, Value};
use mzlab_core::{sortc, statistics};

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Obj(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn text(s: &str) -> Value {
    Value::Str(s.into())
}
fn number(value: Option<f64>) -> Value {
    value
        .filter(|x| x.is_finite())
        .map_or(Value::Null, Value::Num)
}
fn string<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    field(v, k)?.str().ok_or_else(bad)
}

struct File<'a> {
    uid: &'a str,
    batch: &'a str,
    method: &'a str,
    order: u32,
    kind: &'a str,
    sample: bool,
    previous: Option<usize>,
    position: usize,
    reason: &'static str,
}

fn kind(s: &str) -> Result<&str> {
    match s {
        "procedure" | "preparation" => Ok("preparation"),
        "solvent" | "field" | "wash" => Ok(s),
        "" => Ok("unspecified"),
        _ => Err(bad()),
    }
}

fn sequence<'a>(files: &'a [Value], settings: &'a Value) -> Result<Vec<File<'a>>> {
    let types = settings.get("blank_types");
    if !matches!(types, None | Some(Value::Obj(_))) {
        return Err(bad());
    }
    let mut matched = 0;
    let mut out = Vec::new();
    for f in files {
        let uid = key(f, "file_uid")?;
        let role = key(f, "role")?;
        let order = field(f, "order")?.f64().ok_or_else(bad)?;
        if order != (order as u32) as f64 {
            return Err(bad());
        }
        let mut blank = if role == "blank" {
            kind(string(f, "blank_kind")?)?
        } else {
            ""
        };
        if let Some(t) = types.and_then(|m| m.get(uid)) {
            let supplied = kind(t.str().ok_or_else(bad)?)?;
            if blank != "unspecified" && blank != supplied {
                return Err(bad());
            }
            matched += 1;
            blank = supplied;
        }
        out.push(File {
            uid,
            order: order as u32,
            batch: string(f, "batch")?,
            method: f
                .get("method")
                .map(|_| key(f, "method"))
                .transpose()?
                .unwrap_or(""),
            kind: blank,
            sample: role == "sample" && string(f, "sample_exclusion")?.is_empty(),
            previous: None,
            position: 0,
            reason: "no_previous",
        });
    }
    if types.is_some_and(|t| t.entries().len() != matched)
        || out.windows(2).any(|p| p[0].uid >= p[1].uid)
    {
        return Err(bad());
    }
    link(&mut out);
    Ok(out)
}

fn link(out: &mut [File]) {
    let mut indices: Vec<_> = (0..out.len()).collect();
    sortc::slice_by(&mut indices, |&a, &b| {
        (out[a].batch, out[a].order).cmp(&(out[b].batch, out[b].order))
    });
    let mut rest = indices.as_slice();
    while let Some(&first) = rest.first() {
        let n = rest.partition_point(|&i| out[i].batch == out[first].batch);
        let batch = &rest[..n];
        rest = &rest[n..];
        if out[batch[0]].order == 0 || batch.windows(2).any(|p| out[p[0]].order == out[p[1]].order)
        {
            for &i in batch {
                out[i].reason = "ambiguous_order";
            }
            continue;
        }
        let mut last = None;
        let mut position = 0;
        for (j, &i) in batch.iter().enumerate() {
            if j > 0 {
                let prior = &out[batch[j - 1]];
                if prior.method != out[i].method || prior.order + 1 != out[i].order {
                    last = None;
                    position = 0;
                }
            }
            if out[i].kind.is_empty() {
                last = Some(i);
                position = 0;
            } else if last.is_some() {
                position += 1;
                out[i].previous = last;
                out[i].position = position;
                out[i].reason = "";
            }
        }
    }
}

#[derive(Default)]
struct Counts {
    eligible: usize,
    areas: Vec<f64>,
}
impl Counts {
    fn add(&mut self, c: &Value) {
        if c.get("acquisition").and_then(Value::str) != Some("acquired")
            || c.get("detection_exclusion").and_then(Value::str) != Some("")
        {
            return;
        }
        match c.get("signal").and_then(Value::str) {
            Some("absent") => self.eligible += 1,
            Some("detected") => {
                if let Some(a) = measured(c) {
                    self.eligible += 1;
                    self.areas.push(a)
                }
            }
            _ => {}
        }
    }
    fn stat(&mut self, mean: bool) -> Option<f64> {
        if self.areas.is_empty() {
            return None;
        }
        let x = if mean {
            statistics::mean(&self.areas)
        } else {
            crate::params::median(&mut self.areas)
        };
        x.is_finite().then_some(x)
    }
    fn summary(&self, area: Option<f64>) -> Value {
        obj([
            ("detected", Value::Num(self.areas.len() as f64)),
            ("eligible", Value::Num(self.eligible as f64)),
            ("area", number(area)),
        ])
    }
}
fn measured(c: &Value) -> Option<f64> {
    (c.get("signal")?.str()? == "detected"
        && c.get("acquisition")?.str()? == "acquired"
        && c.get("detection_exclusion")?.str()? == "")
        .then(|| c.get("area")?.f64().filter(|x| x.is_finite()))
        .flatten()
}

fn residual(files: &[File], cells: &[Value], i: usize) -> Value {
    let f = &files[i];
    let prev = f.previous.and_then(|p| measured(&cells[p]));
    let blank = measured(&cells[i]);
    let (pct, reason) = match (f.previous, prev, blank) {
        (None, _, _) => (None, f.reason),
        (_, None, _) => (None, "previous_unmeasured"),
        (_, Some(0.), _) => (None, "previous_zero"),
        (_, _, None) => (None, "blank_unmeasured"),
        (_, Some(a), Some(b)) => (Some(b / a * 100.), ""),
    };
    obj([
        ("file_uid", text(f.uid)),
        ("blank_kind", text(f.kind)),
        (
            "previous_file_uid",
            f.previous.map_or(Value::Null, |p| text(files[p].uid)),
        ),
        ("position", number(f.previous.map(|_| f.position as f64))),
        ("carryover_pct", number(pct)),
        ("reason", text(reason)),
    ])
}

const KINDS: [&str; 5] = ["solvent", "preparation", "field", "wash", "unspecified"];
fn group(files: &[File], indices: &[usize], cells: &[Value], mean: bool) -> Value {
    let f = &files[indices[0]];
    let mut samples = Counts::default();
    let mut blanks: [Counts; 5] = Default::default();
    let mut traces = Vec::new();
    let mut residuals = Vec::new();
    for &i in indices {
        let file = &files[i];
        if file.sample {
            samples.add(&cells[i]);
        }
        if let Some(k) = KINDS.iter().position(|&s| s == file.kind) {
            blanks[k].add(&cells[i]);
            residuals.push(residual(files, cells, i));
        }
        if file.sample || !file.kind.is_empty() {
            traces.push(text(file.uid));
        }
    }
    let area = samples.stat(mean);
    let mut kinds = Vec::new();
    for (name, mut counts) in KINDS.into_iter().zip(blanks) {
        let b = counts.stat(mean);
        let (ratio, reason) = match (area, b) {
            _ if name == "wash" || name == "unspecified" => (None, "not_comparable"),
            _ if counts.eligible == 0 => (None, "no_eligible_blank"),
            (_, None) => (None, "blank_undetected"),
            (_, Some(0.)) => (None, "blank_zero"),
            (None, _) => (None, "no_measured_sample"),
            (Some(a), Some(b)) => (Some(a / b), ""),
        };
        kinds.push((
            name.into(),
            obj([
                ("counts", counts.summary(b)),
                ("sample_to_blank", number(ratio)),
                ("reason", text(reason)),
            ]),
        ));
    }
    obj([
        ("method", text(f.method)),
        ("batch", text(f.batch)),
        (
            "incomplete_metadata",
            Value::Bool(f.method.is_empty() || f.batch.is_empty()),
        ),
        ("sample", samples.summary(area)),
        ("blanks", Value::Obj(kinds)),
        ("carryover", Value::Arr(residuals)),
        ("trace_files", Value::Arr(traces)),
    ])
}

pub(super) fn evaluate(inputs: &Value, settings: &Value) -> Result<Value> {
    let stat = settings
        .get("statistic")
        .map(|_| key(settings, "statistic"))
        .transpose()?
        .unwrap_or("median");
    if !matches!(stat, "mean" | "median") {
        return Err(bad());
    }
    let files = sequence(array(inputs, "files")?, settings)?;
    let mut order: Vec<_> = (0..files.len()).collect();
    let by = |i: usize| {
        (
            files[i].batch,
            files[i].method,
            files[i].order,
            files[i].uid,
        )
    };
    sortc::slice_by(&mut order, |&a, &b| by(a).cmp(&by(b)));
    let partitions: Vec<_> = order
        .chunk_by(|&a, &b| files[a].batch == files[b].batch && files[a].method == files[b].method)
        .collect();
    // Bound the expanded object tree before repeating groups and trace keys per row.
    let source = array(inputs, "rows")?;
    let per_row = files
        .iter()
        .fold(partitions.len().saturating_mul(8192), |n, f| {
            n.saturating_add(1024 + f.batch.len() + f.method.len() + f.uid.len().saturating_mul(2))
        });
    if !mzlab_core::budget::MemBudget::from_request(f64::NAN)
        .in_memory(source.len().saturating_mul(per_row))
    {
        return Err(super::Error::memory_budget());
    }
    let mut rows = Vec::new();
    for row in source {
        let uid = key(row, "row_uid")?;
        let cells = array(row, "cells")?;
        if cells.len() != files.len() {
            return Err(bad());
        }
        for (file, c) in files.iter().zip(cells) {
            if key(c, "file_uid")? != file.uid {
                return Err(bad());
            }
        }
        let groups = partitions
            .iter()
            .map(|g| group(&files, g, cells, stat == "mean"))
            .collect();
        let background = inputs
            .get("known_background")
            .and_then(|b| b.get(uid))
            .cloned()
            .unwrap_or(Value::Null);
        rows.push(obj([
            ("row_uid", text(uid)),
            ("known_background", background),
            ("groups", Value::Arr(groups)),
        ]));
    }
    Ok(obj([
        ("statistic", text(stat)),
        ("population", text("detected_areas")),
        ("origin", text("unresolved")),
        ("rows", Value::Arr(rows)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mzlab_core::json::parse;

    fn json(s: &str) -> Value {
        parse(s.as_bytes()).unwrap()
    }
    fn fixture(entries: &[(&str, u32, &str, &str, Option<f64>)]) -> Value {
        let mut files = vec![];
        let mut cells = vec![];
        for (i, &(kind, order, method, batch, area)) in entries.iter().enumerate() {
            let uid = text(&format!("f{i}"));
            files.push(obj([
                ("file_uid", uid.clone()),
                (
                    "role",
                    text(if kind == "sample" { "sample" } else { "blank" }),
                ),
                ("order", Value::Num(order.into())),
                ("method", text(method)),
                ("batch", text(batch)),
                ("sample_exclusion", text("")),
                ("blank_kind", text(kind)),
            ]));
            cells.push(obj([
                ("file_uid", uid),
                (
                    "signal",
                    text(if area.is_some() { "detected" } else { "absent" }),
                ),
                ("acquisition", text("acquired")),
                ("area", number(area)),
                ("detection_exclusion", text("")),
            ]));
        }
        obj([
            ("files", Value::Arr(files)),
            (
                "rows",
                Value::Arr(vec![obj([
                    ("row_uid", text("r")),
                    ("cells", Value::Arr(cells)),
                ])]),
            ),
            (
                "known_background",
                json(r#"{"r":{"source":"list","uncertain":true}}"#),
            ),
        ])
    }
    fn at<'a>(mut v: &'a Value, path: &str) -> &'a Value {
        for k in path.split('.') {
            v = v.get(k).or_else(|| v.at(k.parse().ok()?)).unwrap();
        }
        v
    }

    #[test]
    fn preparation_and_sample_coexist_without_correction() {
        let input = fixture(&[
            ("procedure", 3, "m", "b", Some(2.)),
            ("sample", 1, "m", "b", Some(40.)),
            ("procedure", 2, "m", "b", Some(4.)),
            ("solvent", 4, "m", "b", None),
            ("", 5, "m", "b", None),
        ]);
        let before = input.clone();
        let settings = json(r#"{"blank_types":{"f4":"field"}}"#);
        let result = super::super::report_payload("blank", &input, &settings).unwrap();
        assert_eq!(input, before);
        assert_eq!(
            at(&result, "rows.0.known_background"),
            at(&input, "known_background.r")
        );
        let g = at(&result, "rows.0.groups.0");
        assert_eq!(
            at(g, "blanks.preparation.counts"),
            &json(r#"{"detected":2,"eligible":2,"area":3}"#)
        );
        assert_eq!(
            at(g, "blanks.preparation.sample_to_blank"),
            &Value::Num(40. / 3.)
        );
        for k in ["field", "solvent"] {
            assert_eq!(
                at(g, &format!("blanks.{k}.counts")),
                &json(r#"{"detected":0,"eligible":1,"area":null}"#)
            );
        }
        assert_eq!(at(g, "carryover.0.carryover_pct"), &Value::Num(10.));
        assert_eq!(at(g, "carryover.1.carryover_pct"), &Value::Num(5.));
        assert_eq!(at(g, "carryover.1.previous_file_uid"), &text("f1"));
        assert_eq!(at(g, "carryover.1.position"), &Value::Num(2.));
        assert!(evaluate(&input, &json(r#"{"blank_types":{"f0":"field"}}"#)).is_err());
    }

    #[test]
    fn sequence_and_denominator_must_be_known() {
        for n in [0, 1, 3] {
            let input = fixture(&[
                ("sample", 1, "m", "b", Some(9.)),
                ("solvent", n, "m", "b", Some(1.)),
            ]);
            assert_eq!(
                at(
                    &evaluate(&input, &json("{}")).unwrap(),
                    "rows.0.groups.0.carryover.0.previous_file_uid"
                ),
                &Value::Null
            );
        }
        let input = fixture(&[
            ("sample", 1, "a", "b", Some(0.)),
            ("solvent", 2, "a", "b", Some(0.)),
            ("solvent", 3, "b", "b", Some(2.)),
            ("sample", 1, "a", "c", Some(5.)),
        ]);
        let result = evaluate(&input, &json("{}")).unwrap();
        let groups = at(&result, "rows.0.groups");
        assert_eq!(at(groups, "0.blanks.solvent.reason"), &text("blank_zero"));
        assert_eq!(at(groups, "0.carryover.0.reason"), &text("previous_zero"));
        assert_eq!(at(groups, "1.carryover.0.previous_file_uid"), &Value::Null);
        assert_eq!(
            at(groups, "2.blanks.solvent.reason"),
            &text("no_eligible_blank")
        );
    }

    #[test]
    fn exclusions_and_statistic() {
        let input = fixture(&[
            ("sample", 1, "a", "b", Some(6.)),
            ("solvent", 2, "a", "b", Some(1.)),
            ("solvent", 3, "a", "b", Some(1.)),
            ("solvent", 4, "a", "b", Some(7.)),
        ]);
        for (settings, expected) in [("{}", 6.), (r#"{"statistic":"mean"}"#, 2.)] {
            let result = evaluate(&input, &json(settings)).unwrap();
            assert_eq!(
                at(&result, "rows.0.groups.0.blanks.solvent.sample_to_blank"),
                &Value::Num(expected)
            );
        }
        let mut counts = Counts::default();
        for state in ["filled", "targeted", "missing", "not_acquired"] {
            counts.add(&obj([
                ("signal", text(state)),
                ("acquisition", text("acquired")),
                ("area", Value::Num(5.)),
                ("detection_exclusion", text(state)),
            ]));
        }
        assert_eq!(counts.eligible, 0);
        assert!(evaluate(&input, &json(r#"{"statistic":"unknown"}"#)).is_err());
    }
}
