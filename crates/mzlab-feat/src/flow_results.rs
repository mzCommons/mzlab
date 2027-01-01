//! The table of the results of a Flow run as a file: one line per compound with what the run says of it and, for every file, area, height and
//! state under the column names of mzmine (`datafile:<F>:area`), as CSV or as a workbook, all the rows or the ones a filter keeps. The page
//! (`.wasm` `flowtab`) and `mzlab-cli flow results` call `build`, so they keep the same rows and write the same bytes.

use std::collections::HashMap;

use crate::aligned::Aligned;
use crate::flow_results_docs::{text, Named};
use crate::samples::Sample;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};

#[path = "flow_results_rows.rs"]
mod of_run;
#[path = "flow_results_write.rs"]
mod written;
pub use of_run::rows;

/// What the rows must have. A field left empty keeps every row.
#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub mz_min: Option<f64>,
    pub mz_max: Option<f64>,
    pub rt_min: Option<f64>,
    pub rt_max: Option<f64>,
    /// The largest area of the row over its files.
    pub area_min: Option<f64>,
    /// With (`true`) or without (`false`) an MS2 spectrum.
    pub ms2: Option<bool>,
    /// Only the molecule and its products.
    pub tp: bool,
    /// The course: `rises`, `falls`, `rises then falls`, `steady`.
    pub course: String,
    /// Text in the name, formula, role, reaction or notes, whatever the case; a number also matches the start of the m/z.
    pub text: String,
    /// The start of the identification level: `2` keeps 2a and 2b.
    pub level: String,
}

impl Filter {
    /// From `{"mz_min":..,"ms2":true,..}`.
    pub fn from_json(v: &Value) -> Filter {
        let n = |k: &str| v.get(k).and_then(Value::f64).filter(|x| x.is_finite());
        Filter {
            mz_min: n("mz_min"),
            mz_max: n("mz_max"),
            rt_min: n("rt_min"),
            rt_max: n("rt_max"),
            area_min: n("area_min"),
            ms2: v.get("ms2").and_then(Value::bool),
            tp: v.get("tp").and_then(Value::bool) == Some(true),
            course: text(v, "course"),
            text: text(v, "text"),
            level: text(v, "level"),
        }
    }

    fn keeps(&self, r: &Row) -> bool {
        let over = |v: f64, min: Option<f64>| min.is_none_or(|m| v >= m);
        let under = |v: f64, max: Option<f64>| max.is_none_or(|m| v <= m);
        let needle = self.text.trim().to_lowercase();
        over(r.mz, self.mz_min)
            && under(r.mz, self.mz_max)
            && (self.level.is_empty() || r.level.starts_with(&self.level))
            && over(r.rt, self.rt_min)
            && under(r.rt, self.rt_max)
            && self
                .area_min
                .is_none_or(|m| r.max_area.is_some_and(|a| a >= m))
            && self.ms2.is_none_or(|w| w == r.ms2)
            && (!self.tp || r.role == "product" || r.role == "parent")
            && (self.course.is_empty() || r.course == self.course)
            && (needle.is_empty()
                || r.searched.to_lowercase().contains(&needle)
                || r.mz.to_string().starts_with(&needle))
    }
}

/// What to write.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub filter: Filter,
    /// The rows in this order (the ids of the table); `None`: every row, in the order of the table. An empty list is no row at all.
    pub ids: Option<Vec<u32>>,
    /// Also the rows the filters of the run (blank, QC) left out.
    pub left_out: bool,
}

impl Request {
    /// `{"filter":{..},"ids":[..],"left_out":false}`; an empty text is the request for everything.
    pub fn from_json(json: &str) -> Result<Request> {
        if json.trim().is_empty() {
            return Ok(Request::default());
        }
        let v = parse(json.as_bytes()).map_err(|_| Error::new("error.badView"))?;
        Ok(Request {
            filter: v
                .get("filter")
                .map_or_else(Filter::default, Filter::from_json),
            ids: v.get("ids").map(|a| {
                a.arr()
                    .iter()
                    .filter_map(Value::f64)
                    .map(|x| x as u32)
                    .collect()
            }),
            left_out: v.get("left_out").and_then(Value::bool) == Some(true),
        })
    }
}

/// The files of a run: its final table, its `samples/1`, its `parent.json` (empty without a molecule) and the outputs of its steps.
pub struct Inputs<'a> {
    pub table: &'a [u8],
    pub samples: &'a [Sample],
    pub parent: &'a str,
    pub files: &'a [Named<'a>],
}

/// One line.
#[derive(Debug, Clone, Default)]
struct Row {
    id: u32,
    row: usize,
    mz: f64,
    q3: Option<f64>,
    polarity: i8,
    rt: f64,
    name: String,
    role: String,
    formula: String,
    tentative: bool,
    delta: Option<f64>,
    change: String,
    score: Option<f64>,
    level: String,
    ms2: bool,
    detected: usize,
    max_area: Option<f64>,
    course: String,
    half_life: Option<f64>,
    notes: [String; 7],
    /// Tier, atoms, rules and reaction atoms of the location (`Docs::location`).
    location: [String; 4],
    /// Level and reason of the detail, and where the change is (`Docs::detail`).
    detail: [String; 6],
    searched: String,
}

const NOTES: [&str; 7] = [
    "evidence",
    "checks",
    "contaminant",
    "halogen",
    "series",
    "suspects",
    "lists",
];

/// The rows, as many as the request keeps, and how many there are without it.
pub struct Results {
    table: Aligned,
    names: Vec<String>,
    rows: Vec<Row>,
    conditions: HashMap<u32, String>,
    pub total: usize,
}

impl Results {
    /// The rows as `flow_sweep` compares them.
    pub fn points(&self) -> Vec<crate::flow_sweep::Point> {
        let point = |r: &Row| crate::flow_sweep::Point {
            mz: r.mz,
            q3: r.q3,
            polarity: r.polarity,
            rt: r.rt,
            name: r.name.clone(),
            role: r.role.clone(),
            formula: r.formula.clone(),
            ms2: r.ms2,
            area: r.max_area,
        };
        self.rows.iter().map(point).collect()
    }
}

/// The answer to `format`: `csv`, `xlsx`, `ids` (the JSON of the rows kept) or `points` (the rows as `flow sweep` compares them).
pub fn build(input: &Inputs, request_json: &str, format: &str) -> Result<Vec<u8>> {
    let made = rows(input, &Request::from_json(request_json)?)?;
    Ok(match format {
        "csv" => made.to_csv().into_bytes(),
        "xlsx" => made.to_xlsx(),
        "ids" => made.to_json().into_bytes(),
        "points" => crate::flow_sweep::points_json(&made.points()).into_bytes(),
        _ => return Err(Error::new("error.badView")),
    })
}

#[cfg(test)]
#[path = "flow_results_tests.rs"]
mod tests;
