//! The table of the results of a Flow run as a file: one line per compound with what the run says of it and, for every file, area, height and
//! state under the column names of mzmine (`datafile:<F>:area`), as CSV or as a workbook, all the rows or the ones a filter keeps. The page
//! (`.wasm` `flowtab`) and `mzlab-cli flow results` call `build`, so they keep the same rows and write the same bytes.

use std::collections::HashMap;
use std::fmt::Write;

use crate::aligned::{no_peak, Aligned, NO_FILE};
use crate::attrib::{state_word, Ident};
use crate::export_write::{columns, write_quoted};
use crate::flow_results_docs::{text, Docs, Named};
use crate::samples::Sample;
use crate::store::read_table;
use crate::tp_block::status_word;
use mzlab_core::csv_safe::text_cell;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, round, Out, Value};
use mzlab_core::xlsx::{workbook, Cell, Sheet};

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
        }
    }

    fn keeps(&self, r: &Row) -> bool {
        let over = |v: f64, min: Option<f64>| min.is_none_or(|m| v >= m);
        let under = |v: f64, max: Option<f64>| max.is_none_or(|m| v <= m);
        let needle = self.text.trim().to_lowercase();
        over(r.mz, self.mz_min)
            && under(r.mz, self.mz_max)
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
    /// The rows in this order (the ids of the table); empty: every row, in the order of the table.
    pub ids: Vec<u32>,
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
            ids: v
                .get("ids")
                .map_or(&[][..], Value::arr)
                .iter()
                .filter_map(Value::f64)
                .map(|x| x as u32)
                .collect(),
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

/// The name of a row: what the identification steps say (`annot.level`), else `Unknown` is left empty.
fn idents(annot: &str) -> Result<HashMap<u32, Ident>> {
    if annot.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(crate::attrib::identities_from(annot, "")?
        .into_iter()
        .collect())
}

/// Each row of the table with the proposal of the search for products.
struct Proposal {
    name: String,
    formula: String,
    change: String,
    score: Option<f64>,
    tentative: bool,
    role: Option<&'static str>,
}

fn proposals(docs: &Docs, t: &Aligned) -> HashMap<usize, Proposal> {
    let mut out: HashMap<usize, Proposal> = HashMap::new();
    if let Some(net) = docs.dig.is_none().then_some(()).and(docs.net.as_ref()) {
        let parent = net.get("parent").and_then(Value::f64);
        for n in net.get("nodes").map_or(&[][..], Value::arr) {
            let id = n.get("id").and_then(Value::f64);
            let Some(r) = id.and_then(|i| t.row_of_id(i as u32)) else {
                continue;
            };
            if text(n, "neutral_formula").is_empty() {
                continue;
            }
            let own = id == parent;
            out.insert(
                r,
                Proposal {
                    name: text(n, "tp_name"),
                    formula: text(n, "neutral_formula"),
                    change: if own {
                        String::new()
                    } else {
                        text(n, "net_change")
                    },
                    score: n.get("score").and_then(Value::f64),
                    tentative: false,
                    role: None,
                },
            );
        }
    }
    for d in docs
        .dig
        .iter()
        .flat_map(|d| d.get("rows").map_or(&[][..], Value::arr))
    {
        let Some(r) = d.get("table_row").and_then(Value::f64).map(|x| x as usize) else {
            continue;
        };
        let near = d
            .get("ref_rt")
            .and_then(Value::f64)
            .is_some_and(|x| r < t.len() && (t.rt[r] - x).abs() <= 0.05);
        if out.contains_key(&r) || !near {
            continue;
        }
        let (label, kind) = (text(d, "label"), text(d, "kind"));
        let formula = text(d, "formula");
        let known =
            d.get("steps").and_then(Value::f64).is_some_and(|s| s > 0.0) && !formula.is_empty();
        let name = text(d, "tp_name");
        out.insert(
            r,
            Proposal {
                name: if name.is_empty() {
                    text(d, "name")
                } else {
                    name
                },
                change: if known {
                    text(d, "net_change")
                } else {
                    String::new()
                },
                score: None,
                tentative: label != "parent" && !formula.is_empty(),
                formula,
                role: Some(match () {
                    _ if label == "parent" => "parent",
                    _ if kind == "unexpected" => "unexplained",
                    _ if label == "weak" => "weak",
                    _ => "product",
                }),
            },
        );
    }
    out
}

/// The rows the filters of the run kept (`flt.json`; `tpv.json` for the table of the products), by ID.
fn kept(files: &[Named], products: bool) -> Option<Vec<u32>> {
    let name = if products { "tpv.json" } else { "flt.json" };
    let body = files.iter().find(|f| f.0 == name)?.1;
    let v = parse(body.as_bytes()).ok()?;
    Some(
        v.get("rows")?
            .arr()
            .iter()
            .filter_map(Value::f64)
            .map(|x| x as u32)
            .collect(),
    )
}

fn role_word(status: &str) -> &'static str {
    match status {
        "tp" => "product",
        "parent" => "parent",
        "control" => "control",
        "unexplained" => "unexplained",
        "weak" => "weak",
        "in-source fragment" => "in-source fragment",
        _ => "",
    }
}

/// The rows of the run that the request keeps.
pub fn rows(input: &Inputs, request: &Request) -> Result<Results> {
    let (t, _) = read_table(input.table)?;
    let docs = Docs::read(input.files);
    let who = idents(&docs.annot)?;
    let proposed = proposals(&docs, &t);
    let parent = (!input.parent.is_empty())
        .then(|| parse(input.parent.as_bytes()).ok())
        .flatten();
    let parent_name = parent.as_ref().map_or(String::new(), |p| text(p, "name"));
    let parent_formula = parent
        .as_ref()
        .map_or(String::new(), |p| text(p, "formula"));
    let status = |r: usize| {
        proposed
            .get(&r)
            .and_then(|p| p.role)
            .unwrap_or_else(|| role_word(t.tp.status.get(r).map_or("none", |&c| status_word(c))))
    };
    let parent_row = (0..t.len()).find(|&r| status(r) == "parent");
    let products = !t.tp.status.is_empty();
    let left = (!request.left_out)
        .then(|| kept(input.files, products))
        .flatten();
    let all: Vec<usize> = (0..t.len())
        .filter(|&r| left.as_ref().is_none_or(|k| k.contains(&t.id(r))))
        .collect();
    let order: Vec<usize> = if request.ids.is_empty() {
        all.clone()
    } else {
        request.ids.iter().filter_map(|&i| t.row_of_id(i)).collect()
    };
    let mut rows = Vec::new();
    let mut conditions = HashMap::new();
    for r in order {
        let (id, mz, rt) = (t.id(r), t.mz[r], t.rt[r]);
        let p = proposed.get(&r);
        let x = who.get(&id);
        let role = status(r);
        let mut name = x.map_or(String::new(), |x| x.name.clone());
        if name.is_empty() && role == "parent" && parent_name != parent_formula {
            name = parent_name.clone();
        }
        if name.is_empty() && role != "weak" {
            name = p.map_or(String::new(), |p| p.name.clone());
        }
        let found = docs.formula(mz, rt);
        let (formula, tentative) = match p.filter(|p| !p.formula.is_empty()) {
            Some(p) => (p.formula.clone(), p.tentative),
            None => (found.clone(), !found.is_empty()),
        };
        let level = x.map_or("", |x| x.level.as_str());
        let (course, half_life) = docs.course(r, mz, rt, role == "parent");
        let (halogen, series) = docs.halogen(mz, rt);
        let mut areas = (0..t.n_files).filter_map(|f| {
            let c = t.cell(r, f);
            (!no_peak(t.state[c]) && t.area[c].is_finite()).then(|| t.area[c])
        });
        let max_area = areas.next().map(|first| areas.fold(first, f64::max));
        let cond = docs.conditions(r, mz, rt);
        let notes = [
            docs.evidence(id),
            docs.checks(id),
            docs.contaminant(mz, rt),
            halogen,
            series,
            docs.suspects(mz, rt),
            docs.lists(id, &name),
        ];
        let change = p.map_or(String::new(), |p| p.change.clone());
        let searched = [&name, &formula, &role.to_string(), &change, &course, &cond]
            .into_iter()
            .chain(notes.iter())
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        let row = Row {
            id,
            row: r,
            mz,
            q3: t.q3.get(r).copied().filter(|q| *q > 0.0),
            rt,
            delta: parent_row.map(|p| mz - t.mz[p]),
            score: p.and_then(|p| p.score),
            level: if level == "0" {
                String::new()
            } else {
                level.to_string()
            },
            ms2: t.meta.ms2_file.get(r).is_some_and(|&f| f != NO_FILE),
            detected: (0..t.n_files)
                .filter(|&f| t.state[t.cell(r, f)] == crate::aligned::CELL_DETECTED)
                .count(),
            role: role.to_string(),
            name,
            formula,
            tentative,
            change,
            max_area,
            course,
            half_life,
            notes,
            searched,
        };
        if request.filter.keeps(&row) {
            if !cond.is_empty() {
                conditions.insert(id, cond);
            }
            rows.push(row);
        }
    }
    Ok(Results {
        names: columns(input.samples).map(String::from).collect(),
        rows,
        conditions,
        total: all.len(),
        table: t,
    })
}

impl Results {
    /// The ids of the rows kept, in order.
    pub fn ids(&self) -> Vec<u32> {
        self.rows.iter().map(|r| r.id).collect()
    }

    /// `{"schema":"flow-results/1","total":N,"ids":[..]}`.
    pub fn to_json(&self) -> String {
        let mut o = Out::default();
        o.raw("{\"schema\":\"flow-results/1\",\"total\":")
            .int(self.total as i64)
            .raw(",\"ids\":[");
        for (i, id) in self.ids().iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).int(i64::from(*id));
        }
        o.raw("]}");
        o.0
    }

    fn cells(&self) -> Vec<Vec<Cell>> {
        let t = &self.table;
        let mut head: Vec<String> = [
            "id",
            "mz",
            "q3",
            "rt",
            "rt_range:min",
            "rt_range:max",
            "charge",
            "name",
            "role",
            "formula",
            "formula_status",
            "delta_mz_parent",
            "reaction",
            "score",
            "level",
            "ms2",
            "detected",
            "files",
            "max_area",
            "course",
            "half_life_min",
            "conditions",
        ]
        .iter()
        .chain(NOTES.iter())
        .map(|s| s.to_string())
        .collect();
        for f in &self.names {
            for c in ["area", "height", "feature_state"] {
                head.push(format!("datafile:{f}:{c}"));
            }
        }
        let number = |v: Option<f64>, d: usize| {
            v.filter(|x| x.is_finite())
                .map_or(Cell::Empty, |x| Cell::Num(round(x, d) + 0.0))
        };
        let words = |s: &str| {
            if s.is_empty() {
                Cell::Empty
            } else {
                Cell::Text(s.to_string())
            }
        };
        let mut out = vec![head
            .iter()
            .map(|h| Cell::Text(h.clone()))
            .collect::<Vec<_>>()];
        for r in &self.rows {
            let m = t.meta.ms2_file.get(r.row).map(|_| t.meta.get(r.row));
            let edge = |v: Option<f32>| number(v.map(f64::from), 4);
            let mut line = vec![
                Cell::Num(f64::from(r.id)),
                number(Some(r.mz), 5),
                number(r.q3, 5),
                number(Some(r.rt), 4),
                edge(m.as_ref().map(|m| m.rt_lo)),
                edge(m.as_ref().map(|m| m.rt_hi)),
                m.as_ref()
                    .map_or(Cell::Empty, |m| Cell::Num(f64::from(m.charge))),
                words(&r.name),
                words(&r.role),
                words(&r.formula),
                words(if r.formula.is_empty() {
                    ""
                } else if r.tentative {
                    "tentative"
                } else {
                    "proposed"
                }),
                number(r.delta, 5),
                words(&r.change),
                number(r.score, 3),
                words(&r.level),
                words(if r.ms2 { "yes" } else { "no" }),
                Cell::Num(r.detected as f64),
                Cell::Num(t.n_files as f64),
                number(r.max_area, 1),
                words(&r.course),
                number(r.half_life, 3),
                words(self.conditions.get(&r.id).map_or("", String::as_str)),
            ];
            line.extend(r.notes.iter().map(|s| words(s)));
            for f in 0..t.n_files {
                let c = t.cell(r.row, f);
                let on = !no_peak(t.state[c]);
                line.push(number(on.then(|| t.area[c]), 1));
                line.push(number(on.then(|| f64::from(t.height[c])), 1));
                line.push(Cell::Word(state_word(t.state[c]).to_uppercase()));
            }
            out.push(line);
        }
        out
    }

    /// The table as CSV (RFC 4180, comma).
    pub fn to_csv(&self) -> String {
        let mut out = String::new();
        for line in self.cells() {
            for (i, c) in line.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match c {
                    Cell::Empty => {}
                    Cell::Num(v) => {
                        let _ = write!(out, "{v}");
                    }
                    Cell::Word(s) | Cell::Text(s) => write_quoted(&mut out, &text_cell(s), ','),
                }
            }
            out.push('\n');
        }
        out
    }

    /// The same table as a workbook with one sheet.
    pub fn to_xlsx(&self) -> Vec<u8> {
        workbook(&[Sheet::new("Compounds", self.cells())])
    }
}

/// The answer to `format`: `csv`, `xlsx` or `ids` (the JSON of the rows kept).
pub fn build(input: &Inputs, request_json: &str, format: &str) -> Result<Vec<u8>> {
    let made = rows(input, &Request::from_json(request_json)?)?;
    Ok(match format {
        "csv" => made.to_csv().into_bytes(),
        "xlsx" => made.to_xlsx(),
        "ids" => made.to_json().into_bytes(),
        _ => return Err(Error::new("error.badView")),
    })
}

#[cfg(test)]
#[path = "flow_results_tests.rs"]
mod tests;
