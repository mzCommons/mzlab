//! The plan of an edit: what to correct, what to keep, how to clean, which rows to list. A key the plan does not know is an error, so that a slip of the pen never passes for a filter.

use super::record::{field_names, is_field, Record};
use super::Done;
use crate::error::{Error, Result};
use crate::parse::one::Numbers;
use mzlab_picchi::sortc;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Why a record is left out, in the order the document counts them.
pub(super) const REASONS: [&str; 8] = [
    "dropped",
    "text",
    "polarity",
    "adduct",
    "mz",
    "missing",
    "min_peaks",
    "duplicate",
];

#[derive(Default)]
pub(super) struct Filter {
    text: String,
    polarity: i8,
    adducts: Vec<String>,
    mz: Option<(f64, f64)>,
    need: Vec<String>,
    min_peaks: usize,
}

pub(super) struct Rows {
    pub(super) from: usize,
    pub(super) n: usize,
    show: String,
    text: String,
}

pub(super) struct Plan {
    pub(super) set: BTreeMap<usize, Vec<(String, String)>>,
    pub(super) drop: BTreeSet<usize>,
    pub(super) fix: bool,
    pub(super) filter: Filter,
    min_rel: f64,
    max_peaks: usize,
    /// The least entropy similarity of two duplicates.
    pub(super) duplicates: Option<f64>,
    pub(super) rows: Rows,
}

fn bad(what: impl ToString) -> Error {
    Error::new("err.msp.plan").with("what", what)
}

/// The members of an object, each one of `known`.
fn members<'a>(
    v: &'a Value,
    at: &str,
    known: &[&str],
) -> Result<&'a serde_json::Map<String, Value>> {
    let o = v.as_object().ok_or_else(|| bad(at))?;
    match o.keys().find(|k| !known.contains(&k.as_str())) {
        Some(k) => Err(bad(format!("{at}.{k}"))),
        None => Ok(o),
    }
}

/// A number of the plan between two limits, or `or` when it is not there.
fn number(o: &serde_json::Map<String, Value>, k: &str, or: f64, range: (f64, f64)) -> Result<f64> {
    match o.get(k) {
        None | Some(Value::Null) => Ok(or),
        Some(v) => v
            .as_f64()
            .filter(|x| (range.0..=range.1).contains(x))
            .ok_or_else(|| bad(k)),
    }
}

fn count(o: &serde_json::Map<String, Value>, k: &str, or: usize) -> Result<usize> {
    match o.get(k) {
        None | Some(Value::Null) => Ok(or),
        Some(v) => v
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| bad(k)),
    }
}

fn text(o: &serde_json::Map<String, Value>, k: &str) -> Result<String> {
    match o.get(k) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(v) => v.as_str().map(String::from).ok_or_else(|| bad(k)),
    }
}

fn texts(o: &serde_json::Map<String, Value>, k: &str) -> Result<Vec<String>> {
    match o.get(k) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| v.as_str().map(String::from).ok_or_else(|| bad(k)))
            .collect(),
        Some(_) => Err(bad(k)),
    }
}

impl Plan {
    pub(super) fn read(json: &str, records: usize) -> Result<Plan> {
        let doc: Value = serde_json::from_str(json).map_err(|e| bad(e))?;
        let known = [
            "set",
            "drop",
            "fix",
            "filter",
            "peaks",
            "duplicates",
            "rows",
        ];
        let o = members(&doc, "plan", &known)?;
        let none = json!({});
        let part = |k: &str| o.get(k).filter(|v| !v.is_null()).unwrap_or(&none);
        let peaks = members(part("peaks"), "peaks", &["min_rel", "max"])?;
        let duplicates = match o.get("duplicates") {
            None | Some(Value::Null | Value::Bool(false)) => None,
            Some(Value::Bool(true)) => Some(0.95),
            Some(_) => Some(number(o, "duplicates", 0.95, (0.0, 1.0))?),
        };
        Ok(Plan {
            set: edits(o.get("set"), records)?,
            drop: match o.get("drop") {
                None | Some(Value::Null) => BTreeSet::new(),
                Some(v) => v
                    .as_array()
                    .ok_or_else(|| bad("drop"))?
                    .iter()
                    .map(|v| record_no(v, records))
                    .collect::<Result<_>>()?,
            },
            fix: match o.get("fix") {
                None | Some(Value::Null) => false,
                Some(v) => v.as_bool().ok_or_else(|| bad("fix"))?,
            },
            filter: Filter::read(part("filter"))?,
            min_rel: number(peaks, "min_rel", 0.0, (0.0, 100.0))?,
            max_peaks: match count(peaks, "max", 0)? {
                0 => usize::MAX,
                n => n,
            },
            duplicates,
            rows: Rows::read(part("rows"))?,
        })
    }

    /// Takes the weak peaks out (below `min_rel` % of the strongest, then all but the `max` strongest).
    pub(super) fn clean(&self, r: &mut Record, changes: &mut Vec<Value>, numbers: Numbers) {
        let it = &r.spec.it;
        let top = it.iter().fold(0.0f64, |a, b| a.max(*b));
        let least = top * self.min_rel / 100.0;
        let mut keep: Vec<usize> = (0..it.len())
            .filter(|&i| it.get(i).is_some_and(|v| *v >= least))
            .collect();
        if keep.len() > self.max_peaks {
            let at = |i: &usize| it.get(*i).copied().unwrap_or(0.0);
            sortc::by(&mut keep, |a, b| at(b).total_cmp(&at(a)).then(a.cmp(b)));
            keep.truncate(self.max_peaks);
            sortc::by(&mut keep, |a, b| a.cmp(b));
        }
        let before = it.len();
        if keep.len() < before {
            r.write_peaks(&keep);
            r.reread(numbers);
            changes.push(
                json!({"field": "peaks", "before": before, "after": keep.len(), "why": "clean"}),
            );
        }
    }
}

fn record_no(v: &Value, records: usize) -> Result<usize> {
    v.as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|n| (1..=records).contains(n))
        .ok_or_else(|| {
            Error::new("err.msp.record")
                .with("record", v)
                .with("n", records)
        })
}

/// `[{"record": 3, "field": "name", "value": "…"}]`: the edits of each record, in their order.
fn edits(v: Option<&Value>, records: usize) -> Result<BTreeMap<usize, Vec<(String, String)>>> {
    let mut out: BTreeMap<usize, Vec<(String, String)>> = BTreeMap::new();
    let Some(v) = v.filter(|v| !v.is_null()) else {
        return Ok(out);
    };
    for e in v.as_array().ok_or_else(|| bad("set"))? {
        let o = members(e, "set", &["record", "field", "value"])?;
        let field = text(o, "field")?;
        if !is_field(&field) {
            return Err(Error::new("err.msp.field")
                .with("field", field)
                .with("fields", field_names()));
        }
        let record = record_no(o.get("record").unwrap_or(&Value::Null), records)?;
        out.entry(record)
            .or_default()
            .push((field, text(o, "value")?));
    }
    Ok(out)
}

impl Filter {
    fn read(v: &Value) -> Result<Filter> {
        let known = ["text", "polarity", "adducts", "mz", "need", "min_peaks"];
        let o = members(v, "filter", &known)?;
        let need = texts(o, "need")?;
        if let Some(f) = need.iter().find(|f| !is_field(f)) {
            return Err(Error::new("err.msp.field")
                .with("field", f)
                .with("fields", field_names()));
        }
        Ok(Filter {
            text: text(o, "text")?.trim().to_lowercase(),
            polarity: match text(o, "polarity")?.as_str() {
                "" => 0,
                "positive" => 1,
                "negative" => -1,
                _ => return Err(bad("polarity")),
            },
            adducts: texts(o, "adducts")?,
            mz: match o.get("mz") {
                None | Some(Value::Null) => None,
                Some(v) => match v.as_array().map(Vec::as_slice) {
                    Some([a, b]) => Some(
                        a.as_f64()
                            .zip(b.as_f64())
                            .filter(|(a, b)| a <= b)
                            .ok_or_else(|| bad("mz"))?,
                    ),
                    _ => return Err(bad("mz")),
                },
            },
            need,
            min_peaks: count(o, "min_peaks", 0)?,
        })
    }

    /// The first rule the record fails.
    pub(super) fn reason(&self, r: &Record) -> Option<&'static str> {
        let s = &r.spec;
        let fails = [
            (
                !self.text.is_empty() && !s.meta.name.to_lowercase().contains(&self.text),
                "text",
            ),
            (self.polarity != 0 && s.pol != self.polarity, "polarity"),
            (
                !self.adducts.is_empty() && !self.adducts.contains(&s.meta.adduct),
                "adduct",
            ),
            (
                self.mz.is_some_and(|(a, b)| !(a..=b).contains(&s.prec)),
                "mz",
            ),
            (self.need.iter().any(|f| r.get(f).is_none()), "missing"),
            (s.mz.len() < self.min_peaks, "min_peaks"),
        ];
        fails.iter().find(|f| f.0).map(|f| f.1)
    }
}

impl Rows {
    fn read(v: &Value) -> Result<Rows> {
        let o = members(v, "rows", &["from", "n", "show", "text"])?;
        let show = text(o, "show")?;
        if !["", "all", "issues", "changed", "removed", "none"].contains(&show.as_str()) {
            return Err(bad("show"));
        }
        Ok(Rows {
            from: count(o, "from", 0)?,
            n: count(o, "n", usize::MAX)?,
            show,
            text: text(o, "text")?.trim().to_lowercase(),
        })
    }

    pub(super) fn shows(&self, d: &Done) -> bool {
        let state = match self.show.as_str() {
            "none" => false,
            "issues" => d.out.is_none() && !d.r.issues.is_empty(),
            "changed" => d.out.is_none() && !d.changes.is_empty(),
            "removed" => d.out.is_some(),
            _ => true,
        };
        state && (self.text.is_empty() || d.r.spec.meta.name.to_lowercase().contains(&self.text))
    }
}
