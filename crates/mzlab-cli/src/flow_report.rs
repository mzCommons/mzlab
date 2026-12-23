//! `mzlab-cli flow report RUNDIR [--out FILE]`: the `run-report/2` report of a run folder, the one `examples/flow.rs` leaves (`prov.json` next to the files the steps made).

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{run_report_build, Output};
use mzlab_core::json::{parse, Value};

use crate::Outcome;

/// `flow tables`: the feature tables of the same run folder.
#[path = "flow_tables.rs"]
pub mod tables;

/// A file or folder that cannot be read: the input failure of the contract (`err.cli.file`, exit 4) naming the path.
fn io(path: &Path) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| crate::error_text::file_error(path.display(), &e)
}

/// The `run-report/2` text of the folder: `prov.json` and every `.json` file beside it.
pub fn report(dir: &Path) -> Result<String> {
    let prov_path = dir.join("prov.json");
    let prov = std::fs::read(&prov_path).map_err(io(&prov_path))?;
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
        .map(|(n, b)| Output { name: n, bytes: b })
        .collect();
    Ok(run_report_build(&parse(&prov)?, &outputs)?.json())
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

/// The methods text (Markdown) of a run: from its `run-report/2`, or from its folder. The text of `report.methods@1` in its default layout.
pub fn methods(run: &Path) -> Result<String> {
    let report = match run.is_dir() {
        true => report(run)?.into_bytes(),
        false => std::fs::read(run).map_err(io(run))?,
    };
    mzlab_feat::methods::methods_text(&[], &report)
}

/// `flow report RUNDIR|FILE [--methods] [--inclusion ID] [--out FILE]`: the report of a run folder or of a request file, its methods text, or the inclusion list of one MS2 action.
pub fn run(args: Vec<String>) -> Outcome {
    let (mut inputs, mut map, mut words) = (false, false, false);
    let mut it = args.into_iter();
    let (mut dir, mut out, mut action) = (None, None, None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--inputs" if !inputs => inputs = true,
            "--map" if !map => map = true,
            "--methods" if !words => words = true,
            "--inclusion" => match it.next() {
                Some(id) => action = Some(id),
                None => {
                    return Outcome::fail("--inclusion needs the id of a recommended MS2 action")
                }
            },
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Outcome::fail("--out needs a path"),
            },
            s if s.starts_with("--") => return Outcome::fail(&format!("unknown option {s}")),
            _ if dir.is_none() => dir = Some(a),
            _ => return Outcome::fail("one run folder only"),
        }
    }
    let Some(dir) = dir else {
        return Outcome::fail("usage: mzlab-cli flow report RUNDIR|REQUEST.json [--out FILE] | RUNDIR|REPORT.json --methods [--out FILE] | REQUEST.json|REPORT.json --inclusion ID [--out FILE]");
    };
    if map && !inputs {
        return Outcome::fail("--map needs --inputs");
    }
    if map && action.is_some() {
        return Outcome::fail("--map and --inclusion cannot be used together");
    }
    if words {
        if inputs || action.is_some() {
            return Outcome::fail("--methods takes a run and --out only");
        }
        return match methods(Path::new(&dir)) {
            Ok(text) => crate::emit(text, &out),
            Err(e) => Outcome::fail_error(&e),
        };
    }
    if inputs || action.is_some() || Path::new(&dir).is_file() {
        // MCP removes trailing whitespace. Emit exactly the same payload
        // across all transports, leaving the old folder mode untouched.
        let path = Path::new(&dir);
        let answer = std::fs::read(path)
            .map_err(io(path))
            .and_then(|bytes| match map {
                // the tracks of the emerging-signals report (`emerging-map/1`), not the readiness of the reports
                true => mzlab_feat::flow_reports::emerging_map(&bytes),
                false => reports(&bytes, inputs || action.is_none()),
            })
            .and_then(|doc| match (&action, map) {
                // the reviewed action of the follow-up report, as an inclusion list
                (Some(id), false) => mzlab_feat::flow_reports::inclusion(&doc, id),
                _ => Ok(doc),
            });
        return match answer {
            Ok(text) => crate::emit(text, &out),
            Err(e) => Outcome::fail_error(&e),
        };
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
