//! Element classes of MS1 assignments, joined to measured areas by feature id.
//! Keep row order for linked plots and sample order even for unnamed files.

use crate::flow_ms2::read_table;
use mzlab_core::elements::parse_formula;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{self, Value};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Report {
    pub rows: Vec<(String, Assignment)>,
    /// Per row, in the order of `rows`: m/z, RT, then the area cell of each sample ("" = absent), as the table writes them.
    pub cells: Vec<Vec<String>>,
    pub samples: Vec<Sample>,
}

#[derive(Debug)]
pub enum Assignment {
    Missing,
    Ambiguous,
    Assigned(Descriptor),
    /// One formula, but outside the element or ratio limits of the user.
    Outside(Descriptor),
}

#[derive(Debug)]
pub struct Descriptor {
    pub formula: String,
    pub class: String,
    pub dbe: f64,
    pub oc: Option<f64>,
    pub hc: Option<f64>,
    pub carbon_oxidation: Option<f64>,
    /// How many formulas fit the feature. Above 1 this one is the first of them, counted because the user asked.
    pub candidates: usize,
}

#[derive(Default, Debug)]
pub struct Sample {
    pub name: String,
    pub missing: usize,
    pub ambiguous: usize,
    pub outside: usize,
    pub classes: BTreeMap<String, Totals>,
}

#[derive(Default, Debug)]
pub struct Totals {
    pub count: usize,
    /// Of `count`, the features whose formula is the first of several.
    pub not_unique: usize,
    pub area: f64,
    pub mean_oc: Option<f64>,
    pub mean_hc: Option<f64>,
}

fn bad() -> Error {
    Error::new("err.flow.format").with("format", "formulas/1")
}

fn descriptor(candidate: &Value) -> Result<Descriptor> {
    // Compose reports DBE for the neutral molecule when it removes an adduct.
    let text = |key| candidate.get(key).and_then(Value::str);
    let formula = text("neutral")
        .or_else(|| text("formula"))
        .ok_or_else(bad)?;
    let dbe = candidate
        .get("rdb")
        .and_then(Value::f64)
        .filter(|x| x.is_finite())
        .ok_or_else(bad)?;
    let atoms = parse_formula(formula)?;
    let mut counts = BTreeMap::new();
    for (symbol, n) in &atoms {
        if *n == 0 {
            continue;
        }
        let element = symbol.trim_start_matches(|c: char| c.is_ascii_digit());
        let element = if element == "D" { "H" } else { element };
        *counts.entry(element).or_insert(0.0) += *n as f64;
    }
    let mut class = String::new();
    let mut take = |symbol: &str| {
        if let Some(n) = counts.remove(symbol) {
            class.push_str(symbol);
            n
        } else {
            0.0
        }
    };
    let c = take("C");
    let h = take("H");
    let o = take("O");
    class.extend(counts.keys().copied());
    let oc = (c > 0.0).then(|| o / c);
    let hc = (c > 0.0).then(|| h / c);
    let carbon_oxidation = (class == "CHO").then(|| (2.0 * o - h) / c);
    Ok(Descriptor {
        formula: formula.to_owned(),
        class,
        dbe,
        oc,
        hc,
        carbon_oxidation,
        candidates: 1,
    })
}

/// With `count_first` a feature with several formulas takes the one the search ranked first, and keeps their number.
fn assignment(row: &Value, count_first: bool) -> Result<Assignment> {
    let Some(result) = row.get("result") else {
        return row
            .get("error")
            .and_then(Value::str)
            .map(|_| Assignment::Missing)
            .ok_or_else(bad);
    };
    let Some(Value::Arr(candidates)) = result.get("candidates") else {
        return Err(bad());
    };
    let Some(first) = candidates.first() else {
        return Ok(Assignment::Missing);
    };
    // The search picks a top hit even when other candidates remain, and `n_candidates` counts those it did not list.
    let found = row.get("n_candidates").and_then(Value::f64).unwrap_or(0.0);
    let n = candidates.len().max(found as usize);
    if n > 1 && !count_first {
        return Ok(Assignment::Ambiguous);
    }
    match result.get("chosen") {
        None | Some(Value::Null) if n > 1 => Ok(Assignment::Ambiguous),
        None | Some(Value::Null) => Ok(Assignment::Missing),
        Some(Value::Num(0.0)) => descriptor(first).map(|d| {
            Assignment::Assigned(Descriptor { candidates: n, ..d })
        }),
        _ => Err(bad()),
    }
}

impl Sample {
    fn add(&mut self, assignment: &Assignment, area: f64) -> Result<()> {
        match assignment {
            Assignment::Missing => self.missing += 1,
            Assignment::Ambiguous => self.ambiguous += 1,
            Assignment::Outside(_) => self.outside += 1,
            Assignment::Assigned(d) => {
                let t = self.classes.entry(d.class.clone()).or_default();
                t.count += 1;
                t.not_unique += usize::from(d.candidates > 1);
                t.area += area;
                if !t.area.is_finite() {
                    return Err(Error::new("error.badTable"));
                }
                if area > 0.0 {
                    let update = |mean: Option<f64>, value: Option<f64>| {
                        value.map(|v| {
                            let prev = mean.unwrap_or(v);
                            prev + (v - prev) * (area / t.area)
                        })
                    };
                    t.mean_oc = update(t.mean_oc, d.oc);
                    t.mean_hc = update(t.mean_hc, d.hc);
                }
            }
        }
        Ok(())
    }
}

fn features_by_id(features: &[Value]) -> Result<BTreeMap<&str, &Value>> {
    let mut by_id = BTreeMap::new();
    for feature in features {
        let id = feature
            .get("id")
            .and_then(Value::str)
            .filter(|s| !s.is_empty())
            .ok_or_else(bad)?;
        if by_id.insert(id, feature).is_some() {
            return Err(bad());
        }
    }
    Ok(by_id)
}

/// Summarise a full CSV or .mzfeat table with the corresponding formula.ms1 output.
/// Empty cells are absent. A measured zero counts but carries no ratio weight.
pub fn summarize(table: &[u8], formulas: &[u8], limits: &Limits) -> Result<Report> {
    let table = read_table(table)?;
    if table.areas.is_empty() {
        return Err(Error::new("err.flow.formula.table").with("column", "datafile:*:area"));
    }
    let doc = json::parse(formulas).map_err(|_| bad())?;
    if doc.get("format").and_then(Value::str) != Some("formulas/1")
        || doc.get("step").and_then(Value::str) != Some("formula.ms1@1")
    {
        return Err(bad());
    }
    let Some(Value::Arr(features)) = doc.get("features") else {
        return Err(bad());
    };
    let mut by_id = features_by_id(features)?;
    let mut samples: Vec<_> = table
        .areas
        .iter()
        .map(|(name, _)| Sample {
            name: name.clone(),
            ..Sample::default()
        })
        .collect();
    let mut rows = Vec::with_capacity(table.rows.len());
    let mut cells = Vec::with_capacity(table.rows.len());
    for (index, row) in table.rows.iter().enumerate() {
        let text = |col: usize| row.get(col).map_or("", |v| v.trim()).to_string();
        let mut shown = vec![text(table.mz), text(table.rt)];
        let id = row
            .get(table.id)
            .ok_or_else(|| Error::new("error.badTable"))?;
        let feature = by_id
            .remove(id.as_str())
            .ok_or_else(|| Error::new("error.badMzfeat"))?;
        let assigned = match assignment(feature, limits.count_first)? {
            Assignment::Assigned(d) if !limits.allows(&d)? => Assignment::Outside(d),
            other => other,
        };
        for ((name, col), sample) in table.areas.iter().zip(&mut samples) {
            let cell = text(*col);
            shown.push(cell.clone());
            if cell.is_empty() {
                continue;
            }
            let area = cell
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite() && *x >= 0.0)
                .ok_or_else(|| {
                    Error::new("error.badCsv")
                        .with("row", index + 2)
                        .with("column", format!("datafile:{name}:area"))
                })?;
            sample.add(&assigned, area)?;
        }
        cells.push(shown);
        rows.push((id.clone(), assigned));
    }
    if !by_id.is_empty() {
        return Err(Error::new("error.badMzfeat"));
    }
    Ok(Report {
        rows,
        cells,
        samples,
    })
}

mod export;
mod limits;
mod step;
pub use limits::Limits;
pub use step::{classes_texts, Texts};

#[cfg(test)]
mod tests;
