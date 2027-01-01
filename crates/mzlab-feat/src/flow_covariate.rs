//! The text of `table.covariate@1` (`covariate/1`) and of its sheet: every feature of a table against one variable of the samples file
//! (`covariate`, which counts each independent unit once). Bytes in, text out, so `flow run` and the browser module `flowtab` write the
//! same bytes. Rows come with the smallest adjusted p first; no row is removed.

use crate::covariate::{compare, Descriptive, Excluded, Report, Response, Result1};
use crate::flow_compare::{load, param, sample_rows, unreadable, Loaded};
use crate::flow_kinetic_class_cells::duplicate_names;
use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{int, num, opt, text, write, Obj};
use mzlab_core::samples::{from_json, Sample};

struct Built {
    variable: String,
    unit: String,
    quantity: String,
    methods_apart: bool,
    l: Loaded,
    /// The samples of the columns the samples file names, and those columns.
    samples: Vec<Sample>,
    columns: Vec<usize>,
    report: Report,
}

/// The columns the samples file names, matched as every table step does, with the whole row: the role in `kind`, the series in `group`.
fn matched(l: &Loaded, samples: &[u8]) -> Result<(Vec<usize>, Vec<Sample>)> {
    let rows = sample_rows(l, samples)?;
    let all = from_json(samples).map_err(|e| unreadable(e.key))?;
    let full = |(i, row): (usize, Option<crate::samples::Sample>)| {
        let row = row?;
        let mut s = all
            .iter()
            .find(|s| s.order == row.order && s.file == row.file && s.sha256 == row.sha256)?
            .clone();
        s.kind = row.kind;
        s.group = row.group;
        Some((i, s))
    };
    Ok(rows.into_iter().enumerate().filter_map(full).unzip())
}

fn build(params: &[(String, Value)], name: &str, table: &[u8], samples: &[u8]) -> Result<Built> {
    let said = |k: &str, d: &str| {
        let v = param(params, k).and_then(Value::str).map(str::trim);
        v.filter(|v| !v.is_empty()).unwrap_or(d).to_string()
    };
    let variable = said("variable", "concentration");
    let unit = said("unit", "reactor_id");
    let quantity = said("quantity", "area");
    if quantity != "area" && quantity != "height" {
        return Err(
            Error::new("err.compare.param").with("detail", "quantity must be area or height")
        );
    }
    let methods = said("methods", "apart");
    if methods != "apart" && methods != "together" {
        return Err(
            Error::new("err.compare.param").with("detail", "methods must be apart or together")
        );
    }
    let methods_apart = methods == "apart";
    let mut l = load(table, name, &quantity, None)?;
    l.note_by_name(Some(samples))?;
    duplicate_names(&l)?;
    let (columns, samples) = matched(&l, samples)?;
    let values: Vec<Vec<Option<f64>>> = l
        .matrix
        .iter()
        .map(|r| {
            columns
                .iter()
                .map(|&i| Some(r[i]).filter(|v| v.is_finite()))
                .collect()
        })
        .collect();
    let responses: Vec<Response> = l
        .ids
        .iter()
        .zip(&values)
        .map(|(id, values)| Response { id, values })
        .collect();
    let report = compare(&samples, &variable, &unit, methods_apart, &responses);
    if !report.results.iter().any(|r| !r.points.is_empty()) {
        return Err(unreadable(format!(
            "no file has a unit ('{unit}') and a value for '{variable}' in the samples file"
        )));
    }
    Ok(Built {
        variable,
        unit,
        quantity,
        methods_apart,
        l,
        samples,
        columns,
        report,
    })
}

fn why(e: Excluded) -> &'static str {
    match e {
        Excluded::Control => "control",
        Excluded::Reinjection => "reinjection",
        Excluded::UnconfirmedPhase => "unconfirmed_phase",
        Excluded::NoUnit => "no_unit",
        Excluded::NoVariable => "no_variable",
        Excluded::VariableChangesWithinUnit => "variable_changes_within_unit",
    }
}

fn word(d: Descriptive) -> &'static str {
    match d {
        Descriptive::FewUnits => "few_units",
        Descriptive::ConstantVariable => "constant_variable",
        Descriptive::ConstantResponse => "constant_response",
        Descriptive::TimesDiffer => "times_differ",
        Descriptive::FollowsTime => "follows_time",
    }
}

fn result_json(r: &Result1, within: bool) -> Value {
    let points = r.points.iter().map(|p| {
        let mut v = vec![text(&p.unit), num(p.x), num(p.y)];
        if within {
            v.push(opt(p.time));
        }
        Value::Arr(v)
    });
    let interval = r
        .interval
        .map_or(Value::Null, |i| Value::Arr(vec![num(i[0]), num(i[1])]));
    let out = Obj::new()
        .put("stratum", text(&r.stratum))
        .i("n_units", r.units as i64)
        .i("missing", r.missing as i64)
        .put(
            "descriptive",
            r.descriptive.map_or(Value::Null, |d| text(word(d))),
        )
        .put("rho", opt(r.rho))
        .put("interval", interval)
        .put("p", opt(r.p))
        .put("q", opt(r.q))
        .put("points", Value::Arr(points.collect()));
    let out = if within {
        out.i("n_observations", r.points.len() as i64)
            .put("variable_time_rho", opt(r.time_rho))
    } else {
        out
    };
    match r.effect {
        Some(e) => out.n("effect", e).done(),
        None => out.done(),
    }
}

/// The features in the order of their best estimate: smallest q, then largest |rho|; those without one keep their order, last.
fn ranked(b: &Built) -> Vec<(usize, &[Result1])> {
    let strata = b.report.results.len() / b.l.ids.len().max(1);
    // `compare` gives one block per feature, one result per stratum
    let mut rows: Vec<(usize, &[Result1])> =
        b.report.results.chunks(strata.max(1)).enumerate().collect();
    let best = |rs: &[Result1]| {
        rs.iter().fold((f64::INFINITY, 0.0f64), |(q, rho), r| {
            (
                q.min(r.q.unwrap_or(f64::INFINITY)),
                rho.max(r.rho.map_or(0.0, f64::abs)),
            )
        })
    };
    crate::sortc::by(&mut rows, |a, z| {
        let ((qa, ra), (qz, rz)) = (best(a.1), best(z.1));
        qa.total_cmp(&qz)
            .then(rz.total_cmp(&ra))
            .then(a.0.cmp(&z.0))
    });
    rows
}

fn choice(key: &str, value: Value, reason: &str) -> Value {
    Obj::new()
        .put("key", text(key))
        .put("value", value)
        .put("reason", text(reason))
        .done()
}

/// Every automatic choice of the report, with its reason.
fn choices(b: &Built) -> Vec<Value> {
    let mut choices = vec![
        choice(
            "variable",
            text(&b.variable),
            "the column of the samples file the features are compared with",
        ),
        choice(
            "unit",
            text(&b.unit),
            "the independent sample: repeats and times of one unit count once, as their mean",
        ),
        if b.report.within {
            choice("method", text("repeated_measures_rank"), "the variable changes inside most units: rank correlation inside each unit (repeated measures), one observation per time, permutation p inside the units, approximate 95 % interval, Benjamini-Hochberg over all estimates; a variable that follows time (rank correlation 0.9 or more) gives no estimate; it says nothing about cause")
        } else if b.report.categories.is_empty() {
            choice("method", text("spearman"), "rank correlation per condition and phase, permutation p, 95 % interval by Fisher z, Benjamini-Hochberg over all estimates; it says nothing about cause")
        } else {
            choice("method", text("kruskal_wallis"), "categories compared by rank per condition and phase, permutation p, effect = H / (n - 1), Benjamini-Hochberg over all estimates; it says nothing about cause")
        },
        if b.report.within {
            choice(
                "min_units",
                int(crate::covariate::MIN_PATHS as i64),
                "units with three or more observations where the variable changes; below this a row is descriptive only",
            )
        } else {
            choice(
                "min_units",
                int(crate::covariate::MIN_UNITS as i64),
                "below this a row is descriptive only",
            )
        },
    ];
    if b.report.apart.polarities {
        choices.push(choice(
            "polarities",
            text("apart"),
            "positive and negative are compared separately and never pooled; the two of one sample are one unit, not two",
        ));
    }
    if !b.report.apart.methods.is_empty() {
        let found = b.report.apart.methods.join("; ");
        choices.push(if b.methods_apart {
            choice(
                "methods",
                text("apart"),
                &format!("files of different methods are never pooled ({found})"),
            )
        } else {
            choice(
                "methods",
                text("together"),
                &format!("asked: files of different methods are pooled ({found})"),
            )
        });
    }
    choices.extend(b.l.left_out());
    choices
}

/// The `covariate/1` text of `table` (named `name`) with the `samples/1` file under `params`.
pub fn covariate_text(
    params: &[(String, Value)],
    name: &str,
    table: &[u8],
    samples: &[u8],
) -> Result<String> {
    let b = build(params, name, table, samples)?;
    let excluded = b.report.excluded.iter().map(|&(i, e)| {
        Obj::new()
            .put("file", text(&b.l.names[b.columns[i]]))
            .put("reason", text(why(e)))
            .done()
    });
    let unmatched = (0..b.l.names.len())
        .filter(|i| !b.columns.contains(i))
        .map(|i| text(&b.l.names[i]));
    let rows = ranked(&b)
        .into_iter()
        .enumerate()
        .map(|(rank, (f, results))| {
            Obj::new()
                .put("id", text(&b.l.ids[f]))
                .n("mz", b.l.mz[f])
                .n("rt_min", b.l.rt[f])
                .put("rank", int(rank as i64 + 1))
                .put(
                    "strata",
                    Value::Arr(
                        results
                            .iter()
                            .map(|r| result_json(r, b.report.within))
                            .collect(),
                    ),
                )
                .done()
        });
    let choices = choices(&b);
    let doc = Obj::new()
        .put("schema", text("covariate/1"))
        .put("table", text(name))
        .put("table_sha256", text(&sha256_hex(table)))
        .put("samples_sha256", text(&sha256_hex(samples)))
        .put("variable", text(&b.variable))
        .put("unit", text(&b.unit))
        .put("quantity", text(&b.quantity))
        .i("samples", b.samples.len() as i64)
        .put("excluded", Value::Arr(excluded.collect()))
        .put("unmatched", Value::Arr(unmatched.collect()))
        .put("choices", Value::Arr(choices))
        .put("rows", Value::Arr(rows.collect()));
    let doc = if b.report.within {
        doc.put("design", text("within"))
    } else {
        doc
    };
    let doc = if b.report.categories.is_empty() {
        doc.done()
    } else {
        let names = b.report.categories.iter().map(|c| text(c));
        doc.put("categories", Value::Arr(names.collect())).done()
    };
    Ok(write(&doc) + "\n")
}

/// The points of a `covariate/1` report as a sheet: one line per feature, stratum and unit, with the statistics of that estimate.
pub fn covariate_csv(report: &str) -> Result<String> {
    use mzlab_core::csv_safe::text_cell as quoted;
    let doc = parse(report.as_bytes())?;
    let said = |v: Option<&Value>| match v {
        Some(Value::Str(s)) => quoted(s).into_owned(),
        Some(Value::Num(n)) => write(&num(*n)),
        _ => String::new(),
    };
    let list = |v: &Value, k: &str| v.get(k).map(Value::arr).unwrap_or(&[]).to_vec();
    let categories = list(&doc, "categories");
    let within = doc.get("design").and_then(Value::str) == Some("within");
    let mut out = String::from("id,mz,rt_min,stratum,unit,variable_value,response,");
    out += if within { "time_min," } else { "" };
    out += "n_units,missing,descriptive,rho,p,q";
    out += if within {
        ",n_observations,variable_time_rho\n"
    } else if categories.is_empty() {
        "\n"
    } else {
        ",effect\n"
    };
    for r in list(&doc, "rows") {
        for s in list(&r, "strata") {
            for point in list(&s, "points") {
                let mut line = ["id", "mz", "rt_min"].map(|k| said(r.get(k))).to_vec();
                line.push(said(s.get("stratum")));
                let mut values: Vec<String> = point.arr().iter().map(|v| said(Some(v))).collect();
                let place = match point.arr().get(1) {
                    Some(Value::Num(i)) => Some(*i),
                    _ => None,
                };
                if let Some(name) = place.and_then(|i| categories.get(i as usize)) {
                    values[1] = said(Some(name));
                }
                line.extend(values);
                line.extend(
                    ["n_units", "missing", "descriptive", "rho", "p", "q"].map(|k| said(s.get(k))),
                );
                if !categories.is_empty() {
                    line.push(said(s.get("effect")));
                }
                if within {
                    line.extend(["n_observations", "variable_time_rho"].map(|k| said(s.get(k))));
                }
                out += &line.join(",");
                out.push('\n');
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "covariate_reference_tests.rs"]
mod reference;
