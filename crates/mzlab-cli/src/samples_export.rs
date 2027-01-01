//! `mzlab-cli sample export`: the metadata table of a `samples/1`, the bytes the site and the app download (`samples::route_all("export")`).
//! `sample import` reads it back with nothing lost.

use std::path::Path;

use mzlab_core::error::Error;
use mzlab_core::json::{parse, Value};

use crate::samples_import::engine;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli sample export: the metadata table of a samples/1, as the site and the app download it.

usage: mzlab-cli sample export SAMPLES.json [--csv] [--out PATH] [--json]

  SAMPLES.json  the samples/1 (`sample table`, `sample import`)
  --csv         comma-separated (default: tab-separated)
  --out PATH    write the table there (the table, also with --json), whole or not at all, instead of stdout; never the input
  --json        {\"text\": the table} on stdout
The columns are filename, sample_type, time, time_unit, concentration, concentration_unit, replicate, time_confirmed, then every other field some file
holds (sha256, matrix, batch, ...), the free columns as `name` or `name (unit)` and `provenance`; a `# mzlab-columns:` line declares the free columns.
`sample import TABLE --samples SAMPLES.json` reads it back and changes nothing.
Exit codes: 0 written; 2 usage; 3 the samples file is not a valid samples/1; 4 a file missing or unreadable; 6 --out cannot be written.";

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(args, &["--out"], &["--csv"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [input] = p.pos.as_slice() else {
        return Outcome::fail("sample export needs one SAMPLES.json");
    };
    let out = p.get("--out");
    let doc = match std::fs::read_to_string(input) {
        Ok(t) => t,
        Err(e) => return Outcome::fail_error(&crate::error_text::unread(input, &e)),
    };
    if parse(doc.as_bytes()).is_err() {
        return engine(&Error::new("error.badSamples"));
    }
    let separator = if p.flag("--csv") { "," } else { "\\t" };
    let body = format!("{{\"separator\":\"{separator}\",\"samples\":{doc}}}");
    let answer = match mzlab_core::samples::route_all("export", &body) {
        Ok(a) => a,
        Err(e) => return engine(&e),
    };
    let table = || {
        let v = parse(answer.as_bytes()).unwrap_or(Value::Null);
        v.get("text").and_then(Value::str).unwrap_or("").to_string()
    };
    // `--out` is the table itself, also with `--json` (MCP always sends it): the file must go back into `sample import`
    let Some(path) = out else {
        let shown = if json { answer + "\n" } else { table() };
        return Outcome::ok(shown.into_bytes());
    };
    match crate::emit::save(Path::new(path), table().as_bytes()) {
        Ok(()) => Outcome::ok(Vec::new()),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "samples_export_tests.rs"]
mod tests;
