//! The text of `table.conditions@1` (`conditions/1`): in which conditions of a study each feature is present, and whether the controls of the condition show it
//! too. For studies without sampling times (or beside them): presence, mean area and a plain ratio, never a test. It reads the table as `table.compare` does
//! (`flow_compare`), so a cell that was not measured is never an absence. Bytes in, text out: `flow run` and the browser module `flowtab` write the same bytes.

use crate::flow_compare::{load, number, param, sample_rows, Loaded};
use crate::flow_kinetic_class_cells::{columns, duplicate_names, level, mean_of, Col};
use crate::import::strip_mzml;
use crate::samples::Sample;
use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::glob::glob;
use mzlab_core::json::Value;
use mzlab_core::jsonb::{int, num, opt, text, write, Obj};
use mzlab_core::statref::RefOpts;

/// The share of the files of a condition that must have found the feature.
pub const MIN_SHARE: f64 = 0.5;
const STATES: [&str; 6] = [
    "treated_only",
    "present",
    "in_control",
    "control_not_measured",
    "absent",
    "not_measured",
];
const RULE: &str = "present = found (a detected peak, never a filled cell) in at least min_share of the files that measured the feature, at one time at least; treated_only = present, and its mean area is at least factor x the level of the controls of the condition (blanks only: their mean, a blank without a peak counting as 0, the procedural blanks alone when there are any; else the largest area), or no control shows the feature; in_control = present but under that ratio; control_not_measured = present, no control measured it; a condition without controls says present; the row is treated_only when one condition or more is";

struct Opts {
    quantity: String,
    factor: f64,
    min_share: f64,
    proposed: bool,
}

fn opts_of(params: &[(String, Value)]) -> Result<Opts> {
    let o = Opts {
        quantity: param(params, "quantity")
            .and_then(Value::str)
            .unwrap_or("area")
            .to_string(),
        factor: number(params, "factor").unwrap_or(RefOpts::default().factor),
        min_share: number(params, "min_share").unwrap_or(MIN_SHARE),
        proposed: param(params, "proposed")
            .and_then(Value::bool)
            .unwrap_or(false),
    };
    let good = (o.quantity == "area" || o.quantity == "height")
        && o.factor > 0.0
        && o.min_share > 0.0
        && o.min_share <= 1.0;
    if !good {
        return Err(bad(
            "quantity must be area or height, the factor > 0, min_share above 0 and at most 1",
        ));
    }
    Ok(o)
}

fn bad(detail: impl ToString) -> Error {
    Error::new("err.compare.param").with("detail", detail)
}

/// One condition: its treated files by time (`None` = no time) and the controls it is judged against.
struct Cond {
    name: String,
    at: Vec<Vec<usize>>,
    controls: Vec<usize>,
    /// Every control is a blank: the level is their mean, as in the blank filter, and the words say blank.
    blank: bool,
}

const CONTROLS: [&str; 3] = ["t0", "blank", "dark"];

fn treated(c: &Col) -> bool {
    c.role == "sample"
}

/// The files a comma list of globs picks, by the name of the column or by the name in the samples file; a glob that picks none is an error.
fn picked(names: &[[String; 2]], list: &str) -> Result<Vec<usize>> {
    let mut out = Vec::new();
    for tok in list.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        let pat: Vec<char> = strip_mzml(tok).to_lowercase().chars().collect();
        let hits = |n: &String| glob(&pat, &n.to_lowercase().chars().collect::<Vec<_>>());
        let found = (0..names.len()).filter(|&i| names[i].iter().any(hits));
        let found: Vec<usize> = found.collect();
        if found.is_empty() {
            return Err(Error::new("err.compare.selector")
                .with("detail", format!("no file of the table is named '{tok}'")));
        }
        out.extend(found);
    }
    crate::sortc::ord(&mut out);
    out.dedup();
    Ok(out)
}

/// The conditions as `conditions` writes them (`NAME=file,file;NAME=file`). A control named in one belongs to it, the ones named nowhere to every condition.
fn given(list: &str, names: &[[String; 2]]) -> Result<Vec<(String, Vec<usize>)>> {
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for part in list.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let Some((name, files)) = part.split_once('=') else {
            return Err(bad(format!(
                "conditions: write NAME=file,file;NAME=file, not '{part}'"
            )));
        };
        let (name, files) = (name.trim(), picked(names, files)?);
        if name.is_empty() || files.is_empty() || out.iter().any(|c| c.0 == name) {
            return Err(bad(format!(
                "conditions: '{part}' needs a name of its own and a file"
            )));
        }
        out.push((name.to_string(), files));
    }
    Ok(out)
}

/// The conditions of the samples file (`series`); with none, every treated file is one condition without a name.
fn by_series(cols: &[Col]) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = Vec::new();
    for c in cols.iter().filter(|c| treated(c)) {
        if !out.iter().any(|o| o.0 == c.cond) {
            let of = (0..cols.len()).filter(|&i| cols[i].cond == c.cond);
            out.push((c.cond.clone(), of.collect()));
        }
    }
    out
}

/// The treated files at each time and the controls: for each role the ones of the condition, else the ones no condition owns.
fn conditions(cols: &[Col], members: &[(String, Vec<usize>)], by_hand: bool) -> Vec<Cond> {
    let owned = |i: &usize| members.iter().any(|m| !m.0.is_empty() && m.1.contains(i));
    let shared: Vec<usize> = (0..cols.len())
        .filter(|i| CONTROLS.contains(&cols[*i].role.as_str()))
        .filter(|i| !owned(i) && (by_hand || cols[*i].cond.is_empty()))
        .collect();
    let of = |list: &[usize], role: &str| -> Vec<usize> {
        let mine = list.iter().copied();
        mine.filter(|&i| cols[i].role == role).collect()
    };
    let mut out = Vec::new();
    for (name, files) in members {
        let mut times: Vec<Option<f64>> = Vec::new();
        let mut at: Vec<Vec<usize>> = Vec::new();
        for i in of(files, "sample") {
            match times.iter().position(|t| *t == cols[i].time) {
                Some(k) => at[k].push(i),
                None => {
                    times.push(cols[i].time);
                    at.push(vec![i]);
                }
            }
        }
        let mut controls = Vec::new();
        for role in CONTROLS {
            let own = of(files, role);
            controls.extend(if own.is_empty() {
                of(&shared, role)
            } else {
                own
            });
        }
        if !at.is_empty() {
            let blank = !controls.is_empty() && controls.iter().all(|&i| cols[i].role == "blank");
            out.push(Cond {
                name: name.clone(),
                at,
                controls,
                blank,
            });
        }
    }
    out
}

/// The numbers of one feature in one condition.
struct Cell {
    state: usize,
    /// Files that found it and files that measured it, at the time with the largest mean.
    found: (i64, i64),
    mean: Option<f64>,
    control: Option<f64>,
    ratio: Option<f64>,
}

/// `a` has every value of the row, `d` only the ones of a detected peak (0 elsewhere).
fn cell(a: &[f64], d: &[f64], c: &Cond, o: &Opts) -> Cell {
    let mut best: Option<(bool, f64, (i64, i64))> = None;
    for files in &c.at {
        let Some((mean, n)) = mean_of(a, files) else {
            continue;
        };
        let k = files.iter().filter(|&&i| d[i] > 0.0).count() as i64;
        let here = k > 0 && k as f64 >= o.min_share * n as f64 - 1e-9;
        if best.is_none_or(|b| (here, mean) > (b.0, b.1)) {
            best = Some((here, mean, (k, n)));
        }
    }
    let control = if c.blank {
        // the peaks the detection found; a blank that measured the row and shows none counts as 0
        let mine = c.controls.iter().filter(|&&i| a[i].is_finite());
        let found: Vec<f64> = mine.map(|&i| if d[i] > 0.0 { d[i] } else { 0.0 }).collect();
        (!found.is_empty()).then(|| found.iter().sum::<f64>() / found.len() as f64)
    } else {
        level(a, &c.controls)
    };
    let Some((here, mean, found)) = best else {
        return Cell {
            state: 5,
            found: (0, 0),
            mean: None,
            control,
            ratio: None,
        };
    };
    let state = match control {
        _ if !here => 4,
        None if c.controls.is_empty() => 1,
        None => 3,
        Some(v) if v > 0.0 && mean < o.factor * v => 2,
        Some(_) => 0,
    };
    Cell {
        state,
        found,
        mean: Some(mean),
        control,
        ratio: control.filter(|v| *v > 0.0).map(|v| mean / v),
    }
}

fn cell_json(c: &Cell) -> Value {
    Obj::new()
        .put("state", text(STATES[c.state]))
        .i("n_found", c.found.0)
        .i("n", c.found.1)
        .put("mean", opt(c.mean))
        .put("control", opt(c.control))
        .put("ratio", opt(c.ratio))
        .done()
}

fn names_of(l: &Loaded, files: &[usize]) -> Value {
    Value::Arr(files.iter().map(|&i| text(&l.names[i])).collect())
}

fn choice(key: &str, value: Value, reason: &str) -> Value {
    Obj::new()
        .put("key", text(key))
        .put("value", value)
        .put("reason", text(reason))
        .done()
}

/// The procedural blanks, when there are any, are the only blanks the samples are judged against.
fn only_procedural_blanks(cols: &mut [Col], rows: &Option<Vec<Option<Sample>>>) {
    let Some(rows) = rows else { return };
    let proc = |r: &Option<Sample>| {
        r.as_ref()
            .is_some_and(|s| s.blank_kind.as_deref() == Some("procedure"))
    };
    if !cols
        .iter()
        .zip(rows)
        .any(|(c, r)| c.role == "blank" && proc(r))
    {
        return;
    }
    for (c, r) in cols.iter_mut().zip(rows) {
        if c.role == "blank" && !proc(r) {
            c.role = "other".into();
        }
    }
}

/// The `conditions/1` text of `table` (named `name`) under `params`; `samples` is an optional `samples/1` document (roles, times and series of the files).
pub fn conditions_text(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: Option<&[u8]>,
) -> Result<String> {
    let o = opts_of(params)?;
    let mut l = load(table, name, &o.quantity, None)?;
    l.note_by_name(samples)?;
    duplicate_names(&l)?;
    // a CSV table has no cell states: there a value is a peak found
    let found = if table.starts_with(b"MZFEAT") {
        use mzlab_core::flow::states::parse;
        let mask = parse("detected,forced").map_err(bad)?;
        load(table, name, &o.quantity, Some(mask))?.matrix
    } else {
        l.matrix.clone()
    };
    let rows = samples.map(|s| sample_rows(&l, s)).transpose()?;
    let known = |i: usize| rows.as_ref().and_then(|r| r[i].as_ref());
    let names: Vec<[String; 2]> = (0..l.names.len())
        .map(|i| {
            let other = known(i).map_or(l.names[i].clone(), |s| strip_mzml(&s.file));
            [l.names[i].clone(), other]
        })
        .collect();
    let mut cols = columns(&l, samples)?;
    let list = |k: &str| param(params, k).and_then(Value::str).unwrap_or("").trim();
    for i in picked(&names, list("controls"))? {
        cols[i].role = "dark".into();
    }
    only_procedural_blanks(&mut cols, &rows);
    let by_hand = !list("conditions").is_empty();
    let members = if by_hand {
        given(list("conditions"), &names)?
    } else {
        by_series(&cols)
    };
    let used = |i: &usize| members.iter().any(|m| m.1.contains(i));
    let left: Vec<usize> = (0..cols.len())
        .filter(|i| treated(&cols[*i]) && !used(i))
        .collect();
    let conds = conditions(&cols, &members, by_hand);
    if conds.is_empty() {
        return Err(Error::new("err.kinclass.noTreated")
            .with("detail", "no column is a treated sample: give the samples file, or name the files of each condition"));
    }
    let cells: Vec<Vec<Cell>> = l
        .matrix
        .iter()
        .zip(&found)
        .map(|(a, d)| conds.iter().map(|c| cell(a, d, c, &o)).collect())
        .collect();
    let mut choices = vec![
        choice(
            "conditions",
            text(if by_hand {
                "conditions"
            } else if conds.len() > 1 || !conds[0].name.is_empty() {
                "series"
            } else {
                "one"
            }),
            match (by_hand, o.proposed) {
                (true, true) => "proposed from the names of the files: nobody confirmed them",
                (true, false) => "given with conditions",
                _ => "the series of the samples file; without one, every treated file is one condition",
            },
        ),
        choice("state", text(RULE), "fixed rule"),
    ];
    if !left.is_empty() {
        choices.push(choice(
            "no_condition",
            names_of(&l, &left),
            "treated files that no condition names: they are not read",
        ));
    }
    choices.extend(l.left_out());
    Ok(write(&report(&o, &l, name, table, &conds, &cells, choices)))
}

fn report(
    o: &Opts,
    l: &Loaded,
    name: &str,
    table: &[u8],
    conds: &[Cond],
    cells: &[Vec<Cell>],
    choices: Vec<Value>,
) -> Value {
    let judged = conds.iter().any(|c| !c.controls.is_empty());
    let conditions = conds.iter().enumerate().map(|(k, c)| {
        let count = |s: usize| int(cells.iter().filter(|r| r[k].state == s).count() as i64);
        let counts = STATES.iter().enumerate();
        Obj::new()
            .put("name", text(&c.name))
            .put("treated", names_of(l, &c.at.concat()))
            .put("controls", names_of(l, &c.controls))
            .b("blank", c.blank)
            .put(
                "counts",
                counts
                    .fold(Obj::new(), |b, (s, w)| b.put(w, count(s)))
                    .done(),
            )
            .done()
    });
    let mut only = 0;
    let rows = cells.iter().enumerate().map(|(f, by)| {
        let mine = by.iter().any(|c| c.state == 0);
        only += i64::from(mine);
        let mut row = Obj::new().put("id", text(&l.ids[f])).n("mz", l.mz[f]);
        if let Some(q3) = l.q3.get(f) {
            let sign = match l.polarity.get(f) {
                Some(1) => "positive",
                Some(-1) => "negative",
                _ => "",
            };
            row = row.n("q3", *q3).put("polarity", text(sign));
        }
        row.n("rt_min", l.rt[f])
            .put(
                "treated_only",
                if judged {
                    Value::Bool(mine)
                } else {
                    Value::Null
                },
            )
            .i(
                "n_present",
                by.iter().filter(|c| c.state < 4).count() as i64,
            )
            .put("cells", Value::Arr(by.iter().map(cell_json).collect()))
            .done()
    });
    let rows: Vec<Value> = rows.collect();
    Obj::new()
        .put("schema", text("conditions/1"))
        .put(
            "table",
            Obj::new()
                .put("name", text(&strip_mzml(name)))
                .put("sha256", text(&sha256_hex(table)))
                .i("rows", l.ids.len() as i64)
                .i("files", l.names.len() as i64)
                .done(),
        )
        .put(
            "params",
            Obj::new()
                .put("quantity", text(&o.quantity))
                .n("factor", o.factor)
                .n("min_share", o.min_share)
                .b("proposed", o.proposed)
                .done(),
        )
        .put("choices", Value::Arr(choices))
        .put("conditions", Value::Arr(conditions.collect()))
        .put("treated_only", if judged { int(only) } else { Value::Null })
        .put("rows", Value::Arr(rows))
        .done()
}

/// The same report as a sheet (`sheet`): one row per feature, and the state, the mean and the ratio to the control of each condition.
pub fn conditions_csv(report: &str) -> Result<String> {
    use mzlab_core::csv_safe::text_cell as quoted;
    let doc = mzlab_core::json::parse(report.as_bytes())?;
    let list = |v: &Value, k: &str| v.get(k).map(Value::arr).unwrap_or(&[]).to_vec();
    let said = |v: &Value, k: &str| match v.get(k) {
        Some(Value::Str(s)) => quoted(s).into_owned(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Num(n)) => write(&num(*n)),
        _ => String::new(),
    };
    let rows = list(&doc, "rows");
    let mut fields = vec!["id", "mz", "rt_min", "treated_only", "n_present"];
    if rows.iter().any(|r| r.get("q3").is_some()) {
        fields.splice(2..2, ["q3", "polarity"]);
    }
    let mut out = fields.join(",");
    for c in list(&doc, "conditions") {
        let name = c.get("name").and_then(Value::str).unwrap_or("");
        let name = if name.is_empty() { "treated" } else { name };
        for w in ["state", "mean", "ratio"] {
            out += ",";
            out += &quoted(&format!("{name}:{w}"));
        }
    }
    for r in rows {
        out += "\n";
        out += &fields
            .iter()
            .map(|k| said(&r, k))
            .collect::<Vec<_>>()
            .join(",");
        for c in list(&r, "cells") {
            for w in ["state", "mean", "ratio"] {
                out += ",";
                out += &said(&c, w);
            }
        }
    }
    out += "\n";
    Ok(out)
}
