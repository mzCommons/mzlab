//! From the table of a run and the documents of its steps to the rows of `flow_results`.

use std::collections::HashMap;

use super::{Inputs, Request, Results, Row};
use crate::aligned::{Aligned, NO_FILE};
use crate::attrib::Ident;
use crate::export_write::columns;
use crate::flow_results_docs::{text, Docs, Named};
use crate::store::{origin_from_meta, read_table};
use crate::tp_block::status_word;
use mzlab_core::error::Result;
use mzlab_core::json::{parse, Value};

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

/// What every row is read from.
struct Run {
    t: Aligned,
    /// The names and SHA-256 of the files of the table, one per column.
    inputs: Vec<(String, String)>,
    docs: Docs,
    who: HashMap<u32, Ident>,
    proposed: HashMap<usize, Proposal>,
    parent_name: String,
    parent_formula: String,
    parent_row: Option<usize>,
}

impl Run {
    fn read(input: &Inputs) -> Result<Run> {
        let (t, meta) = read_table(input.table)?;
        let docs = Docs::read(input.files);
        let who = idents(&docs.annot)?;
        let proposed = proposals(&docs, &t);
        let parent = (!input.parent.is_empty())
            .then(|| parse(input.parent.as_bytes()).ok())
            .flatten();
        let word = |k: &str| parent.as_ref().map_or(String::new(), |p| text(p, k));
        let mut run = Run {
            parent_name: word("name"),
            parent_formula: word("formula"),
            parent_row: None,
            t,
            inputs: origin_from_meta(&meta).inputs,
            docs,
            who,
            proposed,
        };
        run.parent_row = (0..run.t.len()).find(|&r| run.role(r) == "parent");
        Ok(run)
    }

    /// What row `r` is for the molecule.
    fn role(&self, r: usize) -> &'static str {
        self.proposed
            .get(&r)
            .and_then(|p| p.role)
            .unwrap_or_else(|| {
                let status = self.t.tp.status.get(r);
                role_word(status.map_or("none", |&c| status_word(c)))
            })
    }

    fn name(&self, r: usize, role: &str) -> String {
        let id = self.t.id(r);
        let mut name = self.who.get(&id).map_or(String::new(), |x| x.name.clone());
        if name.is_empty() && role == "parent" && self.parent_name != self.parent_formula {
            name = self.parent_name.clone();
        }
        if name.is_empty() && role != "weak" {
            name = self
                .proposed
                .get(&r)
                .map_or(String::new(), |p| p.name.clone());
        }
        name
    }

    /// Row `r` and the words of its conditions.
    fn row(&self, r: usize) -> (Row, String) {
        let (t, docs) = (&self.t, &self.docs);
        let (id, mz, rt) = (t.id(r), t.mz[r], t.rt[r]);
        let p = self.proposed.get(&r);
        let role = self.role(r);
        let name = self.name(r, role);
        let found = docs.formula(mz, rt);
        let (formula, tentative) = match p.filter(|p| !p.formula.is_empty()) {
            Some(p) => (p.formula.clone(), p.tentative),
            None => (found.clone(), !found.is_empty()),
        };
        let level = self.who.get(&id).map_or("", |x| x.level.as_str());
        let (course, half_life) = docs.course(r, mz, rt, role == "parent");
        let (halogen, series) = docs.halogen(mz, rt);
        let max_area = (0..t.n_files)
            .filter_map(|f| t.measured(r, f))
            .reduce(f64::max);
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
        let q3 = t.q3.get(r).copied().filter(|q| *q > 0.0);
        let row = Row {
            id,
            row: r,
            mz,
            q3,
            polarity: q3
                .and_then(|_| t.transition_polarity.get(r))
                .copied()
                .unwrap_or(0),
            rt,
            // at unit resolution (the Dig of `tp.dig_lr` is there) a difference has the one decimal of the m/z
            delta: self.parent_row.map(|p| {
                if docs.dig.is_some() {
                    mzlab_core::json::round(mz - t.mz[p], 1)
                } else {
                    mz - t.mz[p]
                }
            }),
            score: p.and_then(|p| p.score),
            level: if level == "0" { "" } else { level }.to_string(),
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
            location: docs.location(id),
            detail: docs.detail(id),
            searched,
        };
        (row, cond)
    }
}

/// The rows of the run that the request keeps.
pub fn rows(input: &Inputs, request: &Request) -> Result<Results> {
    let run = Run::read(input)?;
    let t = &run.t;
    let products = !t.tp.status.is_empty();
    let left = (!request.left_out)
        .then(|| kept(input.files, products))
        .flatten();
    let all: Vec<usize> = (0..t.len())
        .filter(|&r| left.as_ref().is_none_or(|k| k.contains(&t.id(r))))
        .collect();
    let order: Vec<usize> = match &request.ids {
        None => all.clone(),
        Some(ids) => ids.iter().filter_map(|&i| t.row_of_id(i)).collect(),
    };
    let mut rows = Vec::new();
    let mut conditions = HashMap::new();
    for r in order {
        let (row, cond) = run.row(r);
        if request.filter.keeps(&row) {
            if !cond.is_empty() {
                conditions.insert(row.id, cond);
            }
            rows.push(row);
        }
    }
    // without a sample sheet for every column (a run folder that has no `samples.json`), the table names its own files
    let own;
    let samples = if input.samples.len() != t.n_files && run.inputs.len() == t.n_files {
        own = crate::samples::columns(&run.inputs, input.samples)?;
        &own[..]
    } else {
        input.samples
    };
    Ok(Results {
        names: columns(samples).map(String::from).collect(),
        rows,
        conditions,
        total: all.len(),
        table: run.t,
    })
}
