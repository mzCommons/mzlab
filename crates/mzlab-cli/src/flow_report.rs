//! `mzlab-cli flow report RUNDIR [--out FILE]`: the `run-report/2` report of a run folder, the one `examples/flow.rs` leaves (`prov.json` next to the files the steps made).

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{run_report_build, Output};
use mzlab_core::json::{parse, parse_members, Value};
use mzlab_feat::methods::sheets::{methods_tables, methods_workbook};

use crate::Outcome;

/// `flow tables`: the feature tables of the same run folder.
#[path = "flow_tables.rs"]
pub mod tables;

/// A file or folder that cannot be read: the input failure of the contract (`err.cli.file`, exit 4) naming the path.
fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| crate::error_text::file_error(path.display(), &e)
}

/// The `run-report/2` text of the folder: `prov.json` and the JSON outputs of this run.
pub fn report(dir: &Path) -> Result<String> {
    let prov_path = dir.join("prov.json");
    let prov = std::fs::read(&prov_path).map_err(io(&prov_path))?;
    let prov = parse(&prov)?;
    let current: std::collections::BTreeSet<_> = prov
        .get("entity")
        .map_or(&[][..], Value::entries)
        .iter()
        .filter(|(id, _)| !id.starts_with("file:"))
        .filter_map(|(_, entity)| entity.get("label")?.str())
        .collect();
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(io(dir))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json") && !p.ends_with("prov.json"))
        .collect();
    names.sort();
    let mut kept = Vec::new();
    for p in &names {
        let bytes = std::fs::read(p).map_err(io(p))?;
        kept.push((
            p.file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
            bytes,
        ));
    }
    // the old `report/1` of a table is refused here (the CLI reads run folders; the site passes no output files), never read as "no table report"
    if kept
        .iter()
        .any(|(_, b)| b.starts_with(b"{\"schema\":\"report/1\""))
    {
        return Err(Error::new("err.flow.format.reportOld"));
    }
    let outputs: Vec<Output> = kept
        .iter()
        // A table report can be saved beside the run without a provenance label.
        .filter(|(name, bytes)| {
            current.contains(name.as_str())
                || parse_members(bytes, &["schema"])
                    .is_ok_and(|v| v.get("schema").and_then(Value::str) == Some("report/2"))
        })
        .map(|(n, b)| Output { name: n, bytes: b })
        .collect();
    Ok(run_report_build(&prov, &outputs)?.json())
}

/// The `flow-reports/1` of a request, or the one already saved in the file. A request says so in its `schema`: `--inputs` is not needed for it.
fn reports(bytes: &[u8], request: bool) -> Result<String> {
    let named = || {
        parse(bytes)
            .is_ok_and(|d| d.get("schema").and_then(Value::str) == Some("flow-report-input/1"))
    };
    if request || named() {
        let ready = mzlab_feat::flow_reports::run(bytes)?;
        return mzlab_feat::flow_reports::with_payloads(&ready);
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| Error::new("err.flow.followUp.missing"))
}

/// What writes the sheets: `methods_workbook` or `methods_tables`, from the run, the sample list, the registry and the products of the run.
type Sheets<T> = fn(&[u8], Option<&[u8]>, Option<&[u8]>, Option<&[u8]>) -> Result<T>;

/// The instance of the first step `tp.link` of the run: the table it left carries the block of the products.
pub(crate) fn linked(run: &str) -> Option<String> {
    let doc = parse(run.as_bytes()).ok()?;
    doc.get("steps")?
        .arr()
        .iter()
        .find_map(|s| {
            let step = s.get("step").and_then(Value::str)?;
            let bare = step.split('@').next().unwrap_or(step);
            (bare == "tp.link").then(|| s.get("instance").and_then(Value::str))?
        })
        .map(str::to_string)
}

/// The products of the run, the same bytes `table products` writes (`tptab/1`), when a step `tp.link` left its table in the folder. A run with
/// no such step, a table the folder no longer holds or a table whose block is unreadable adds no sheet: the workbook is the methods alone.
fn products(dir: &Path, run: &str, samples: Option<&Path>) -> Option<Vec<u8>> {
    let table = dir.join(format!("{}.mzfeat", linked(run)?));
    match table.is_file() {
        true => crate::cmd::features::products_answer(&table, samples)
            .ok()
            .map(|(text, _)| text.into_bytes()),
        false => None,
    }
}

/// The methods sheets of a run folder: the `run-report/2` of the folder as the sheets of `mzlab_feat::methods::sheets`, with the roles and
/// times of `samples` when the caller names that file and the defaults of the step registry of this build.
fn sheet<T>(dir: &Path, samples: Option<&Path>, make: Sheets<T>) -> Result<T> {
    let run = report(dir)?;
    let products = products(dir, &run, samples);
    let samples = match samples {
        Some(p) => Some(std::fs::read(p).map_err(io(p))?),
        None => None,
    };
    let registry = mzlab_core::step::json::registry_json(&crate::flow::steps());
    make(
        run.as_bytes(),
        samples.as_deref(),
        Some(registry.as_bytes()),
        products.as_deref(),
    )
}

/// The reports of a request or saved file: the readiness and payloads of `flow-reports.md`, the tracks of the emerging signals (`--map`) or the
/// inclusion list of one reviewed MS2 action. MCP removes trailing whitespace, so every transport emits the same payload.
fn of_file(
    path: &Path,
    inputs: bool,
    map: bool,
    action: Option<&str>,
    out: &Option<PathBuf>,
) -> Outcome {
    let answer = std::fs::read(path)
        .map_err(io(path))
        .and_then(|bytes| match map {
            true => mzlab_feat::flow_reports::emerging_map(&bytes),
            false => reports(&bytes, inputs || action.is_none()),
        })
        .and_then(|doc| match (action, map) {
            (Some(id), false) => mzlab_feat::flow_reports::inclusion(&doc, id),
            _ => Ok(doc),
        });
    match answer {
        Ok(text) => crate::emit(text, out),
        Err(e) => Outcome::fail_error(&e),
    }
}

/// `flow report RUNDIR|FILE [--inclusion ID] [--sheet FILE.xlsx] [--tables] [--out FILE]`: the report of a run folder or of a request file, the
/// methods sheets of a run folder (a workbook, or JSON), or the inclusion list of one MS2 action.
pub fn run(args: Vec<String>) -> Outcome {
    let (mut inputs, mut map, mut tables) = (false, false, false);
    let mut it = args.into_iter();
    let (mut dir, mut out, mut action) = (None, None, None);
    let (mut book, mut samples) = (None, None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--inputs" if !inputs => inputs = true,
            "--map" if !map => map = true,
            "--tables" if !tables => tables = true,
            "--inclusion" => match it.next() {
                Some(id) => action = Some(id),
                None => {
                    return Outcome::fail("--inclusion needs the id of a recommended MS2 action")
                }
            },
            "--sheet" => match it.next() {
                Some(p) => book = Some(PathBuf::from(p)),
                None => return Outcome::fail("--sheet needs a path for the workbook"),
            },
            "--samples" => match it.next() {
                Some(p) => samples = Some(PathBuf::from(p)),
                None => return Outcome::fail("--samples needs a path"),
            },
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Outcome::fail("--out needs a path"),
            },
            "--old-lib" | "--in" | "--search" => {
                return Outcome::fail(&format!("{a} is read only with --lib"))
            }
            s if s.starts_with("--") => return Outcome::fail(&format!("unknown option {s}")),
            _ if dir.is_none() => dir = Some(a),
            _ => return Outcome::fail("one run folder only"),
        }
    }
    let Some(dir) = dir else {
        return Outcome::fail("usage: mzlab-cli flow report RUNDIR|REQUEST.json [--out FILE] | REQUEST.json|REPORT.json --inclusion ID [--out FILE]");
    };
    if map && !inputs {
        return Outcome::fail("--map needs --inputs");
    }
    if map && action.is_some() {
        return Outcome::fail("--map and --inclusion cannot be used together");
    }
    if let Some(book) = book {
        if action.is_some() || inputs || map || tables || out.is_some() {
            return Outcome::fail("--sheet reads a run folder and names its own file: not with --inclusion, --inputs, --map, --tables or --out");
        }
        let made = sheet(Path::new(&dir), samples.as_deref(), methods_workbook);
        return match made.and_then(|b| crate::emit::save(&book, &b)) {
            Ok(()) => Outcome::ok(Vec::new()),
            Err(e) => Outcome::fail_error(&e),
        };
    }
    if tables {
        if action.is_some() || inputs {
            return Outcome::fail("--tables reads a run folder: not with --inclusion or --inputs");
        }
        return match sheet(Path::new(&dir), samples.as_deref(), methods_tables) {
            Ok(text) => crate::emit(text + "\n", &out),
            Err(e) => Outcome::fail_error(&e),
        };
    }
    if samples.is_some() {
        return Outcome::fail("--samples goes with --sheet or --tables");
    }
    if inputs || action.is_some() || Path::new(&dir).is_file() {
        return of_file(Path::new(&dir), inputs, map, action.as_deref(), &out);
    }
    match report(Path::new(&dir)) {
        Ok(mut text) => {
            // one trailing newline, whether or not the document already ends with one
            if !text.ends_with('\n') {
                text.push('\n');
            }
            crate::emit(text, &out)
        }
        Err(e) => Outcome::fail_error(&e),
    }
}
