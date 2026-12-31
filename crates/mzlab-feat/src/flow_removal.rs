//! The text of `table.removal@1` (`removal/1`) and of its sheet: the removal of every feature of a table between the confirmed phases of each
//! reactor (`samples::photocatalysis`), from the measured areas, so it is a ratio of signals and never a concentration. Bytes in, text out:
//! `flow run` and the browser module `flowtab` write the same bytes. No row is removed; a ratio that the measures do not support is empty.

use crate::flow_compare::{load, sample_rows, unreadable, Loaded};
use crate::flow_kinetic_class_cells::duplicate_names;
use mzlab_core::budget::sha256_hex;
use mzlab_core::error::Result;
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{num, opt, text, write, Obj};
use mzlab_core::samples::photocatalysis::{reports, Basis, Observation, Phase, Removal};
use mzlab_core::samples::{from_json, minutes_per, Sample};

/// One column of the table that takes part: a sample with a reactor and a confirmed phase.
struct Point {
    column: usize,
    reactor: String,
    phase: Phase,
    adsorption_min: Option<f64>,
    irradiation_min: Option<f64>,
    reinjection: bool,
}

fn phase(word: &str) -> Option<Phase> {
    Some(match word {
        "initial" => Phase::Initial,
        "adsorption" => Phase::Adsorption,
        "adsorbed" => Phase::Adsorbed,
        "light" => Phase::Light,
        "parallel_dark" => Phase::ParallelDark,
        "blank" => Phase::Blank,
        _ => return None,
    })
}

/// The points of the samples, and the table columns left out with the reason.
type Points = (Vec<Point>, Vec<(usize, &'static str)>);

/// The columns that take part, and for every other one why not.
fn points(l: &Loaded, samples: &[u8]) -> Result<Points> {
    let rows = sample_rows(l, samples)?;
    let all = from_json(samples).map_err(|e| unreadable(e.key))?;
    let full = |row: &crate::samples::Sample| {
        all.iter()
            .find(|s| s.order == row.order && s.file == row.file && s.sha256 == row.sha256)
    };
    let (mut used, mut left) = (Vec::new(), Vec::new());
    for (column, row) in rows.iter().enumerate() {
        let Some(s): Option<&Sample> = row.as_ref().and_then(full) else {
            left.push((column, "not_in_samples"));
            continue;
        };
        let minutes = |t: Option<f64>, unit: &str| t.map(|t| t * minutes_per(unit));
        match phase(&s.phase).filter(|_| s.phase_confirmed) {
            None => left.push((column, "no_confirmed_phase")),
            Some(_) if s.reactor_id.is_empty() => left.push((column, "no_reactor")),
            Some(phase) => used.push(Point {
                column,
                reactor: s.reactor_id.clone(),
                phase,
                adsorption_min: minutes(s.adsorption_time, &s.adsorption_time_unit),
                irradiation_min: minutes(s.irradiation_time, &s.irradiation_time_unit),
                reinjection: s.reinjection,
            }),
        }
    }
    Ok((used, left))
}

fn ratio(r: Option<Removal<'_>>) -> Value {
    r.map_or(Value::Null, |r| {
        Obj::new()
            .put("baseline", text(r.baseline))
            .put("endpoint", text(r.endpoint))
            .n("percent", r.percent)
            .done()
    })
}

fn said(p: Phase) -> &'static str {
    match p {
        Phase::Initial => "initial",
        Phase::Adsorption => "adsorption",
        Phase::Adsorbed => "adsorbed",
        Phase::Light => "light",
        Phase::ParallelDark => "parallel_dark",
        Phase::Blank => "blank",
    }
}

fn choice(key: &str, value: &str, reason: &str) -> Value {
    Obj::new()
        .put("key", text(key))
        .put("value", text(value))
        .put("reason", text(reason))
        .done()
}

/// The observations of feature `f`, one per file that takes part, with the ratios the measures support.
fn feature(l: &Loaded, f: usize, used: &[Point], measured: Option<&[Vec<f64>]>) -> Value {
    let area = |c: usize| Some(l.matrix[f][c]).filter(|v| v.is_finite() && *v > 0.0);
    let observations: Vec<Observation<'_>> = used
        .iter()
        .map(|p| Observation {
            id: &l.names[p.column],
            reactor: &p.reactor,
            phase: p.phase,
            adsorption_min: p.adsorption_min,
            irradiation_min: p.irradiation_min,
            basis: Basis::RelativeSignal,
            measured: area(p.column),
            reconstructed: measured
                .is_some_and(|m| area(p.column).is_some() && m[f][p.column] <= 0.0),
            reinjection: p.reinjection,
        })
        .collect();
    let values = observations
        .iter()
        .zip(reports(&observations))
        .map(|(o, r)| {
            Obj::new()
                .put("file", text(o.id))
                .put("reactor", text(o.reactor))
                .put("phase", text(said(o.phase)))
                .put("adsorption_min", opt(o.adsorption_min))
                .put("irradiation_min", opt(o.irradiation_min))
                .put("area", opt(o.measured))
                .put("reconstructed", Value::Bool(o.reconstructed))
                .put("apparent_adsorption", ratio(r.apparent_adsorption))
                .put("light_removal", ratio(r.light_removal))
                .put("total_removal", ratio(r.total_removal))
                .done()
        });
    Obj::new()
        .put("id", text(&l.ids[f]))
        .n("mz", l.mz[f])
        .n("rt_min", l.rt[f])
        .put("observations", Value::Arr(values.collect()))
        .done()
}

/// The `removal/1` text of `table` (named `name`) with the `samples/1` file.
pub fn removal_text(name: &str, table: &[u8], samples: &[u8], quantity: &str) -> Result<String> {
    let mut l = load(table, name, quantity, None)?;
    l.note_by_name(Some(samples))?;
    duplicate_names(&l)?;
    // the same table without the gap-filled cells: a cell that only the full one has was reconstructed
    let measured = if table.starts_with(b"MZFEAT") {
        let mask = mzlab_core::flow::states::parse("detected,forced").ok();
        Some(load(table, name, quantity, mask)?.matrix)
    } else {
        None
    };
    let (used, left) = points(&l, samples)?;
    if used.is_empty() {
        return Err(unreadable(
            "no file has a reactor and a confirmed phase in the samples file",
        ));
    }
    let rows = (0..l.ids.len()).map(|f| feature(&l, f, &used, measured.as_deref()));
    let rows: Vec<Value> = rows.collect();
    let excluded = left.iter().map(|&(c, why)| {
        Obj::new()
            .put("file", text(&l.names[c]))
            .put("reason", text(why))
            .done()
    });
    let mut choices = vec![
        choice("basis", "relative_signal", "areas of a table are not concentrations: a removal is a change of signal and says nothing about degradation"),
        choice("missing", "absent or zero", "a cell with no area gives no ratio, neither as a baseline nor as an endpoint"),
        choice("filled", "not used", "a gap-filled area was not found by detection, so it is neither a baseline nor an endpoint"),
    ];
    choices.extend(l.left_out());
    let doc = Obj::new()
        .put("schema", text("removal/1"))
        .put("table", text(name))
        .put("table_sha256", text(&sha256_hex(table)))
        .put("samples_sha256", text(&sha256_hex(samples)))
        .put("quantity", text(quantity))
        .put("excluded", Value::Arr(excluded.collect()))
        .put("choices", Value::Arr(choices))
        .put("rows", Value::Arr(rows))
        .done();
    Ok(write(&doc) + "\n")
}

/// The observations of a `removal/1` report as a sheet: one line per feature and file, percentages with their baselines.
pub fn removal_csv(report: &str) -> Result<String> {
    use mzlab_core::csv_safe::text_cell as quoted;
    let doc = parse(report.as_bytes())?;
    let cell = |v: Option<&Value>| match v {
        Some(Value::Str(s)) => quoted(s).into_owned(),
        Some(Value::Num(n)) => write(&num(*n)),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    };
    let list = |v: &Value, k: &str| v.get(k).map(Value::arr).unwrap_or(&[]).to_vec();
    let mut out = String::from(
        "id,mz,rt_min,file,reactor,phase,adsorption_min,irradiation_min,area,reconstructed,apparent_adsorption_percent,apparent_adsorption_baseline,light_removal_percent,light_removal_baseline,total_removal_percent,total_removal_baseline\n",
    );
    for r in list(&doc, "rows") {
        for o in list(&r, "observations") {
            let mut line = ["id", "mz", "rt_min"].map(|k| cell(r.get(k))).to_vec();
            line.extend(
                [
                    "file",
                    "reactor",
                    "phase",
                    "adsorption_min",
                    "irradiation_min",
                    "area",
                    "reconstructed",
                ]
                .map(|k| cell(o.get(k))),
            );
            for k in ["apparent_adsorption", "light_removal", "total_removal"] {
                line.extend(["percent", "baseline"].map(|m| cell(o.get(k).and_then(|v| v.get(m)))));
            }
            out += &line.join(",");
            out.push('\n');
        }
    }
    Ok(out)
}
