//! `msp-edit/1`: the editor of MSP libraries. It lists the records with what is wrong in each, corrects, filters and cleans them, takes the duplicates out and writes the file again.
//! The site (`.wasm`), the app and `mzlab-cli lib edit` call `MspDoc`, so the three write the same bytes. A record that nothing touches keeps its lines as they are,
//! with the fields mzLab does not know. Every change and every record left out is in the document, with its reason.

use crate::error::{Error, Result};
use crate::parse::one::{lines_of, Line, Numbers};
use crate::parse::{detect, Format};
use mzlab_picchi::sortc;
use serde_json::{json, Value};

#[path = "mspedit/dups.rs"]
mod dups;
#[path = "mspedit/plan.rs"]
mod plan;
#[path = "mspedit/record.rs"]
mod record;

use plan::Plan;
use record::{Record, ISSUES};

/// A larger file is refused: the editor holds the whole text in memory.
pub const MAX_BYTES: usize = 256 << 20;

/// A library file, cut into its records.
pub struct MspDoc {
    records: Vec<String>,
    numbers: Numbers,
}

/// What `MspDoc::run` gives back: the document and the text of the file it describes.
pub struct Edited {
    pub json: String,
    pub msp: String,
}

/// What became of a record.
struct Done {
    r: Record,
    changes: Vec<Value>,
    /// Why it is not in the file, `None` = it is.
    out: Option<&'static str>,
    /// The record it is a duplicate of, and their entropy similarity.
    twin: Option<(usize, f64)>,
}

impl MspDoc {
    pub fn read(name: &str, data: &[u8]) -> Result<MspDoc> {
        if data.len() > MAX_BYTES {
            return Err(Error::new("err.msp.size").with("mb", MAX_BYTES >> 20));
        }
        if detect(name, data).ok() != Some(Format::Msp) {
            return Err(Error::new("err.msp.only"));
        }
        let records = cut(data);
        if records.is_empty() {
            return Err(Error::new("err.msp.empty"));
        }
        Ok(MspDoc {
            records,
            numbers: Numbers::of(data),
        })
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Applies a plan (JSON, `docs/schemi/msp-edit-1.json`; `{}` only checks the file).
    pub fn run(&self, plan_json: &str) -> Result<Edited> {
        let plan = Plan::read(plan_json, self.records.len())?;
        let mut done: Vec<Done> = self
            .records
            .iter()
            .enumerate()
            .map(|(i, text)| self.one(i + 1, text, &plan))
            .collect();
        if let Some(least) = plan.duplicates {
            dups::mark(&mut done, least);
        }
        let mut msp = String::new();
        for (d, text) in done.iter().zip(&self.records) {
            if d.out.is_none() {
                if d.changes.is_empty() {
                    msp.push_str(text);
                } else {
                    msp.push_str(&d.r.text());
                }
                msp.push_str("\n\n");
            }
        }
        Ok(Edited {
            json: document(&done, &plan),
            msp,
        })
    }

    fn one(&self, record: usize, text: &str, plan: &Plan) -> Done {
        let mut r = Record::read(text, self.numbers);
        let mut changes = Vec::new();
        if plan.drop.contains(&record) {
            return Done {
                r,
                changes,
                out: Some("dropped"),
                twin: None,
            };
        }
        for (field, value) in plan.set.get(&record).into_iter().flatten() {
            change(&mut r, &mut changes, (field, value, "edit"));
        }
        if !changes.is_empty() {
            r.reread(self.numbers);
        }
        if plan.fix {
            let before = changes.len();
            self.fix(&mut r, &mut changes);
            if changes.len() > before {
                r.reread(self.numbers);
            }
        }
        let out = plan.filter.reason(&r);
        if out.is_none() {
            plan.clean(&mut r, &mut changes, self.numbers);
        }
        Done {
            r,
            changes,
            out,
            twin: None,
        }
    }

    /// The corrections that leave no doubt: decimal commas, the order and the count of the peaks, a polarity that the adduct states, a precursor that formula and adduct give.
    fn fix(&self, r: &mut Record, changes: &mut Vec<Value>) {
        let n = self.numbers;
        if n.decimal_comma() {
            for f in ["precursor", "rt"] {
                let v = r
                    .get(f)
                    .filter(|v| v.contains(',') && v.split_whitespace().count() == 1)
                    .and_then(|v| n.value(v))
                    .map(|v| v.to_string());
                if let Some(v) = v {
                    change(r, changes, (f, &v, "decimal_comma"));
                }
            }
        }
        if r.issues.contains(&"precursor")
            && let Some(e) = r.expected
        {
            change(r, changes, ("precursor", &format!("{e:.5}"), "formula"));
        }
        let sign = crate::spec::adduct_charge(&r.spec.meta.adduct).unwrap_or(0);
        if r.get("polarity").is_none() && sign != 0 {
            let v = if sign > 0 { "P" } else { "N" };
            change(r, changes, ("polarity", v, "adduct"));
        }
        let mut keep: Vec<usize> = (0..r.spec.mz.len()).collect();
        let order = r.issues.contains(&"order");
        if order {
            let at = |i: &usize| r.spec.mz.get(*i).copied().unwrap_or(0.0);
            sortc::by(&mut keep, |a, b| at(a).total_cmp(&at(b)));
        }
        let count = r.issues.contains(&"count");
        if (order || count || n.decimal_comma()) && !keep.is_empty() {
            r.write_peaks(&keep);
            let why = [
                (order, "order"),
                (count, "count"),
                (n.decimal_comma(), "decimal_comma"),
            ];
            for (_, why) in why.iter().filter(|w| w.0) {
                changes.push(json!({"field": "peaks", "why": why}));
            }
        }
    }
}

/// One edit of a file on disk (the app): the document, or with `file` the library it describes.
pub fn edit_file(path: &str, plan_json: &str, file: bool) -> mzlab_core::error::Result<String> {
    let data = std::fs::read(path)
        .map_err(|_| mzlab_core::error::Error::new("err.cli.file").with("path", path))?;
    let done = MspDoc::read(path, &data)
        .and_then(|d| d.run(plan_json))
        .map_err(crate::error::to_core)?;
    Ok(if file { done.msp } else { done.json })
}

/// Sets a field and writes the change down, when there is one.
fn change(r: &mut Record, changes: &mut Vec<Value>, (field, value, why): (&str, &str, &str)) {
    let before = r.get(field).unwrap_or("").to_string();
    if r.set(field, value) {
        changes.push(json!({"field": field, "before": before, "after": value, "why": why}));
    }
}

/// The text of every record, without the blank lines around it: a blank line ends a record, a second `Name:` starts one.
fn cut(data: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let (mut in_peaks, mut named) = (false, false);
    let mut end = |cur: &mut Vec<String>| {
        // lines with no field and no peak (a comment at the top of the file) are no record
        if cur
            .iter()
            .any(|l| crate::parse::one::line_of(l, false) != Line::Other)
        {
            out.push(cur.join("\n"));
        }
        cur.clear();
    };
    for l in lines_of(data) {
        if l.trim().is_empty() {
            end(&mut cur);
            (in_peaks, named) = (false, false);
            continue;
        }
        match crate::parse::one::line_of(&l, in_peaks) {
            Line::Field { key, .. } if key == "name" => {
                if in_peaks || named {
                    end(&mut cur);
                    in_peaks = false;
                }
                named = true;
            }
            Line::Field { key, .. } => in_peaks |= key == "numpeaks",
            Line::Peaks => in_peaks = true,
            Line::Other => {}
        }
        cur.push(l.into_owned());
    }
    end(&mut cur);
    out
}

fn document(done: &[Done], plan: &Plan) -> String {
    let kept = || done.iter().filter(|d| d.out.is_none());
    let mut removed = serde_json::Map::new();
    for why in plan::REASONS {
        let n = done.iter().filter(|d| d.out == Some(why)).count();
        if n > 0 {
            removed.insert(why.into(), n.into());
        }
    }
    let mut issues = serde_json::Map::new();
    for what in ISSUES {
        let n = kept().filter(|d| d.r.issues.contains(&what)).count();
        if n > 0 {
            issues.insert(what.into(), n.into());
        }
    }
    let shown: Vec<(usize, &Done)> = done
        .iter()
        .enumerate()
        .filter(|(_, d)| plan.rows.shows(d))
        .collect();
    let rows: Vec<Value> = shown
        .iter()
        .skip(plan.rows.from)
        .take(plan.rows.n)
        .map(|(i, d)| row(i + 1, d))
        .collect();
    json!({
        "schema": "msp-edit/1",
        "records": done.len(),
        "kept": kept().count(),
        "changed": kept().filter(|d| !d.changes.is_empty()).count(),
        "removed": removed,
        "issues": issues,
        "matching": shown.len(),
        "rows": rows,
    })
    .to_string()
}

fn row(record: usize, d: &Done) -> Value {
    let (s, m) = (&d.r.spec, &d.r.spec.meta);
    let mut v = json!({
        "record": record,
        "status": match (d.out, d.changes.is_empty()) {
            (Some(_), _) => "removed",
            (None, false) => "changed",
            (None, true) => "kept",
        },
        "name": m.name,
        "precursor": (s.prec > 0.0).then_some(s.prec),
        "adduct": m.adduct,
        "polarity": match s.pol { 1 => "positive", -1 => "negative", _ => "" },
        "ce": m.ce,
        "rt": s.rt,
        "formula": m.formula,
        "inchikey": m.inchikey,
        "smiles": m.smiles,
        "peaks": s.mz.len(),
        "issues": d.r.issues,
        "changes": d.changes,
    });
    if let Some(o) = v.as_object_mut() {
        if d.r
            .issues
            .iter()
            .any(|i| *i == "precursor_off" || *i == "precursor")
            && let Some(e) = d.r.expected
        {
            o.insert("expected".into(), rounded(e, 1e5).into());
        }
        if let Some(why) = d.out {
            o.insert("why".into(), why.into());
        }
        if let Some((of, score)) = d.twin {
            o.insert("duplicate_of".into(), of.into());
            o.insert("similarity".into(), rounded(score, 1e4).into());
        }
    }
    v
}

fn rounded(v: f64, unit: f64) -> f64 {
    (v * unit).round() / unit
}

#[cfg(test)]
#[path = "mspedit_tests.rs"]
mod tests;
