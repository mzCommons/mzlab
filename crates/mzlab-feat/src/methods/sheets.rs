//! The sheets of `report.methods_sheet@1`: everything a methods section needs, as tables instead of prose (owner, 24 Dec 2026). From the
//! `run-report/2` record of a run, the `samples/1` list of its files and the `step/1` registry it ran with, it builds the seven sheets of one
//! workbook: parameters with their defaults and what the user changed, files with roles and times, libraries, versions, steps, levels and
//! references. It states what was set and what the run counted, never a verdict. One function for the CLI, the app and the browser.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::write;
use mzlab_core::xlsx::{text, word, Cell, Sheet};

/// Where the value of a parameter comes from.
const ESTIMATED: &str = "estimated from the data";
const USER: &str = "changed by you";
const PLAN: &str = "set by the plan";
/// Not the default, in a record of a version that did not keep who gave the value.
const UNKNOWN: &str = "not the default";
const DEFAULT: &str = "default";
const NO_DEFAULT: &str = "no default";

fn field(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::str).unwrap_or("").to_string()
}

fn number(v: &Value, key: &str) -> Cell {
    match v.get(key) {
        Some(Value::Num(x)) => Cell::Num(*x),
        _ => Cell::Empty,
    }
}

/// A value of the record as a cell: a number stays a number, anything else is its canonical JSON text without the quotes of a plain string.
fn cell(v: Option<&Value>) -> Cell {
    match v {
        None | Some(Value::Null) => Cell::Empty,
        Some(Value::Num(x)) => Cell::Num(*x),
        Some(Value::Str(s)) => Cell::Text(s.clone()),
        Some(Value::Bool(b)) => word(if *b { "on" } else { "off" }),
        Some(other) => Cell::Text(write(other)),
    }
}

/// Two values of a parameter are the same value.
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => write(x) == write(y),
        _ => false,
    }
}

/// The step id without its version (`features.detect@2` is `features.detect`).
fn bare(full: &str) -> &str {
    full.split('@').next().unwrap_or(full)
}

/// The descriptor of the step `id` in the registry.
fn descriptor<'a>(registry: &'a [Value], id: &str) -> Option<&'a Value> {
    registry.iter().find(|s| field(s, "id") == id)
}

/// The properties of a `params` object of a descriptor.
fn properties(owner: Option<&Value>) -> &[(String, Value)] {
    match owner
        .and_then(|o| o.get("params"))
        .and_then(|p| p.get("properties"))
    {
        Some(Value::Obj(o)) => o,
        _ => &[],
    }
}

/// The description of the parameter `name`: the step's own, else the one of the algorithm that ran.
fn param_desc<'a>(step: Option<&'a Value>, algorithm: &str, name: &str) -> Option<&'a Value> {
    let own = properties(step).iter().find(|(k, _)| k == name);
    if let Some((_, v)) = own {
        return Some(v);
    }
    step?
        .get("algorithms")?
        .arr()
        .iter()
        .find(|a| field(a, "id") == bare(algorithm))
        .and_then(|a| {
            properties(Some(a))
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v)
        })
}

/// The value the preset `preset` of the step gives to `name`, when it names it.
fn preset_value<'a>(step: Option<&'a Value>, preset: &str, name: &str) -> Option<&'a Value> {
    step?.get("presets")?.get(preset)?.get("params")?.get(name)
}

/// The header of a sheet.
fn head(names: &[&str]) -> Vec<Cell> {
    names.iter().map(|n| word(n)).collect()
}

/// One row of the parameters sheet.
fn param_row(s: &Value, step: Option<&Value>, p: &Value, file: &str) -> Vec<Cell> {
    let full = field(s, "step");
    let algorithm = field(s, "algorithm");
    let preset = field(s, "preset");
    let name = field(p, "name");
    let value = p.get("value");
    let desc = param_desc(step, &algorithm, &name);
    let fallback =
        preset_value(step, &preset, &name).or_else(|| desc.and_then(|d| d.get("default")));
    let source = if field(p, "state") == "estimated" {
        ESTIMATED
    } else if same(value, fallback) {
        DEFAULT
    } else {
        match field(p, "origin").as_str() {
            "user" => USER,
            "plan" => PLAN,
            _ if fallback.is_none() => NO_DEFAULT,
            _ => UNKNOWN,
        }
    };
    vec![
        text(bare(&full)),
        text(full.split('@').nth(1).unwrap_or("")),
        text(&field(s, "instance")),
        text(&algorithm),
        text(&preset),
        text(&name),
        text(file),
        cell(value),
        text(desc.map_or("", |d| d.get("x-unit").and_then(Value::str).unwrap_or(""))),
        cell(fallback),
        word(source),
        cell(p.get("proof")),
    ]
}

/// Sheet 1: one row per parameter of every step, with its unit, its default and where the value comes from. A step that did not all
/// use the same value for its files (`by_file`) gets one row per file.
fn parameters(doc: &Value, registry: &[Value]) -> Sheet {
    let mut rows = vec![head(&[
        "step",
        "step version",
        "instance",
        "algorithm",
        "preset",
        "parameter",
        "file",
        "value",
        "unit",
        "default",
        "source",
        "evidence",
    ])];
    for s in doc.get("steps").map_or(&[][..], Value::arr) {
        let step = descriptor(registry, bare(&field(s, "step")));
        for p in s.get("params").map_or(&[][..], Value::arr) {
            rows.push(param_row(s, step, p, ""));
        }
        if let Some(Value::Obj(by)) = s.get("by_file") {
            for (name, list) in by {
                for one in list.arr() {
                    let p = Value::Obj(vec![
                        ("name".into(), Value::Str(name.clone())),
                        (
                            "value".into(),
                            one.get("value").cloned().unwrap_or(Value::Null),
                        ),
                        ("state".into(), Value::Str("estimated".into())),
                        (
                            "proof".into(),
                            one.get("proof").cloned().unwrap_or(Value::Null),
                        ),
                    ]);
                    rows.push(param_row(s, step, &p, &field(one, "file")));
                }
            }
        }
    }
    Sheet::new("Parameters", rows)
}

/// The entry of `samples/1` for a file of the record: the same SHA-256, else the same name.
fn sample_of<'a>(samples: &'a [Value], name: &str, sha: &str) -> Option<&'a Value> {
    samples
        .iter()
        .find(|s| !sha.is_empty() && field(s, "sha256") == sha)
        .or_else(|| samples.iter().find(|s| field(s, "file") == name))
}

/// Sheet 2: the data files of the run with the role, time and condition of the sample list.
fn files(doc: &Value, samples: &[Value]) -> Sheet {
    let mut rows = vec![head(&[
        "file",
        "type",
        "bytes",
        "SHA-256",
        "role",
        "blank kind",
        "time",
        "time unit",
        "time (min)",
        "series",
        "replicate",
        "polarity",
        "matrix",
        "batch",
        "sample",
        "concentration",
        "concentration unit",
        "injection order",
        "acquired",
    ])];
    for f in doc.get("inputs").map_or(&[][..], Value::arr) {
        let (name, sha) = (field(f, "name"), field(f, "sha256"));
        let s = sample_of(samples, &name, &sha);
        let of = |key: &str| s.map_or(Cell::Empty, |v| cell(v.get(key)));
        rows.push(vec![
            text(&name),
            text(&field(f, "type")),
            number(f, "bytes"),
            text(&sha),
            of("kind"),
            of("blank_kind"),
            of("time"),
            of("time_unit"),
            of("time_min"),
            of("series"),
            of("replicate"),
            of("polarity"),
            of("matrix"),
            of("batch"),
            of("sample_id"),
            of("concentration"),
            of("concentration_unit"),
            // 0 is "not known" in samples/1, not a position
            s.and_then(|v| v.get("injection_order"))
                .filter(|v| v.f64() != Some(0.0))
                .map_or(Cell::Empty, |v| cell(Some(v))),
            of("acquired"),
        ]);
    }
    Sheet::new("Files", rows)
}

/// Sheet 3: the libraries and other lists the run read.
fn libraries(doc: &Value) -> Sheet {
    let mut rows = vec![head(&["list", "type", "bytes", "SHA-256"])];
    for f in doc.get("lists").map_or(&[][..], Value::arr) {
        rows.push(vec![
            text(&field(f, "name")),
            text(&field(f, "type")),
            number(f, "bytes"),
            text(&field(f, "sha256")),
        ]);
    }
    Sheet::new("Libraries", rows)
}

/// Sheet 4: the versions of the program, its modules and the fingerprints of the run.
fn versions(doc: &Value) -> Sheet {
    let mut rows = vec![head(&["what", "value"])];
    let engine = doc.get("engine");
    for key in [
        "name",
        "version",
        "commit",
        "platform",
        "target",
        "rustc",
        "cargo_lock_sha256",
    ] {
        if let Some(v) = engine.and_then(|e| e.get(key)) {
            rows.push(vec![word(key), cell(Some(v))]);
        }
    }
    for key in ["plan_sha256", "digest", "total_ms"] {
        if let Some(v) = doc.get(key) {
            rows.push(vec![word(key), cell(Some(v))]);
        }
    }
    if let Some(Value::Obj(mods)) = engine.and_then(|e| e.get("modules")) {
        for (name, sha) in mods {
            rows.push(vec![text(&format!("module {name}")), cell(Some(sha))]);
        }
    }
    Sheet::new("Versions", rows)
}

/// Sheet 5: what each step did: its state, its time, the memory it asked for and its warnings.
fn step_rows(doc: &Value) -> Sheet {
    let mut rows = vec![head(&[
        "instance",
        "step",
        "step version",
        "algorithm",
        "preset",
        "state",
        "seconds",
        "memory (MB)",
        "memory via",
        "warnings",
        "error",
        "parameter fingerprint",
    ])];
    for s in doc.get("steps").map_or(&[][..], Value::arr) {
        let full = field(s, "step");
        let warnings: Vec<&str> = s
            .get("warnings")
            .map_or(&[][..], Value::arr)
            .iter()
            .filter_map(Value::str)
            .collect();
        rows.push(vec![
            text(&field(s, "instance")),
            text(bare(&full)),
            text(full.split('@').nth(1).unwrap_or("")),
            text(&field(s, "algorithm")),
            text(&field(s, "preset")),
            text(&field(s, "status")),
            match s.get("ms") {
                Some(Value::Num(x)) => Cell::Num(mzlab_core::jsonround::round(x / 1000.0, 3)),
                _ => Cell::Empty,
            },
            number(s, "mem_mb"),
            text(&field(s, "via")),
            text(&warnings.join(", ")),
            text(&field(s, "error_key")),
            text(&field(s, "params_sha256")),
        ]);
    }
    Sheet::new("Steps", rows)
}

/// Sheet 6: the rows the run counted at each identification level, the automatic ones apart from the decided ones.
fn levels(doc: &Value) -> Sheet {
    let mut rows = vec![head(&["level", "rows", "origin"])];
    let levels = doc.get("levels");
    for (key, origin) in [("auto", "automatic"), ("other", "decided or imported")] {
        if let Some(Value::Obj(counts)) = levels.and_then(|l| l.get(key)) {
            for (level, n) in counts {
                rows.push(vec![text(level), cell(Some(n)), word(origin)]);
            }
        }
    }
    for key in ["files", "rows"] {
        if let Some(v) = levels.and_then(|l| l.get(key)) {
            rows.push(vec![text(&format!("{key} with a level")), cell(Some(v))]);
        }
    }
    Sheet::new("Levels", rows)
}

/// Sheet 7: the papers behind the steps that ran, and the citation of mzLab itself.
fn references(doc: &Value, registry: &[Value]) -> Sheet {
    let mut rows = vec![head(&["step", "algorithm", "DOI", "citation key", "note"])];
    let mut add = |step: &str, algorithm: &str, list: &Value| {
        for r in list.arr() {
            rows.push(vec![
                text(step),
                text(algorithm),
                text(&field(r, "doi")),
                text(&field(r, "citation_key")),
                text(&field(r, "note")),
            ]);
        }
    };
    for s in doc.get("steps").map_or(&[][..], Value::arr) {
        let id = field(s, "step");
        let (id, algorithm) = (bare(&id).to_string(), field(s, "algorithm"));
        let Some(step) = descriptor(registry, &id) else {
            continue;
        };
        if let Some(list) = step.get("references") {
            add(&id, "", list);
        }
        let used = step
            .get("algorithms")
            .map_or(&[][..], Value::arr)
            .iter()
            .find(|a| field(a, "id") == bare(&algorithm));
        if let Some(list) = used.and_then(|a| a.get("references")) {
            add(&id, bare(&algorithm), list);
        }
    }
    rows.push(vec![
        word("mzLab"),
        Cell::Empty,
        word(mzlab_core::cite::DOI.unwrap_or("")),
        Cell::Empty,
        text(&mzlab_core::cite::text()),
    ]);
    Sheet::new("References", rows)
}

/// The members of a JSON array argument, none when it is absent or not an array.
fn array(bytes: Option<&[u8]>, key: Option<&str>) -> Result<Vec<Value>> {
    let Some(bytes) = bytes else {
        return Ok(Vec::new());
    };
    let doc = parse(bytes)?;
    Ok(match key {
        Some(k) => doc.get(k).map_or(&[][..], Value::arr).to_vec(),
        None => doc.arr().to_vec(),
    })
}

/// The seven sheets of the run `run`, with the `samples/1` of its files and the `step/1` registry it ran with.
pub fn methods_sheets(
    run: &[u8],
    samples: Option<&[u8]>,
    registry: Option<&[u8]>,
    products: Option<&[u8]>,
) -> Result<Vec<Sheet>> {
    let doc = parse(run)?;
    if doc.get("schema").and_then(Value::str) != Some("run-report/2") {
        return Err(Error::new("err.run_report.prov"));
    }
    let samples = array(samples, Some("samples"))?;
    let registry = array(registry, None)?;
    // the results first: whoever opens the workbook wants the products, and the methods are behind them
    let mut sheets = super::results::result_sheets(products)?;
    sheets.extend([
        parameters(&doc, &registry),
        files(&doc, &samples),
        libraries(&doc),
        versions(&doc),
        step_rows(&doc),
        levels(&doc),
        references(&doc, &registry),
    ]);
    Ok(sheets)
}

/// The workbook of `methods_sheets`.
pub fn methods_workbook(
    run: &[u8],
    samples: Option<&[u8]>,
    registry: Option<&[u8]>,
    products: Option<&[u8]>,
) -> Result<Vec<u8>> {
    Ok(mzlab_core::xlsx::workbook(&methods_sheets(
        run, samples, registry, products,
    )?))
}

/// The same sheets as JSON (`methods-sheets/1`), for the page and for agents: a number stays a number, an empty cell is `null`.
pub fn methods_tables(
    run: &[u8],
    samples: Option<&[u8]>,
    registry: Option<&[u8]>,
    products: Option<&[u8]>,
) -> Result<String> {
    let value = |c: Cell| match c {
        Cell::Empty => Value::Null,
        Cell::Num(x) => Value::Num(x),
        Cell::Word(s) | Cell::Text(s) => Value::Str(s),
    };
    let sheets = methods_sheets(run, samples, registry, products)?
        .into_iter()
        .map(|s| {
            let rows = s
                .rows
                .into_iter()
                .map(|r| Value::Arr(r.into_iter().map(value).collect()));
            Value::Obj(vec![
                ("name".into(), Value::Str(s.name)),
                ("rows".into(), Value::Arr(rows.collect())),
            ])
        });
    Ok(write(&Value::Obj(vec![
        ("schema".into(), Value::Str("methods-sheets/1".into())),
        ("sheets".into(), Value::Arr(sheets.collect())),
    ])))
}

#[cfg(test)]
#[path = "sheets_tests.rs"]
mod tests;
