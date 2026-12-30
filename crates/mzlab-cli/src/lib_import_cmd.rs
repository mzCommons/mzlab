//! Publish searchable libraries from a mixed local selection. Preserve input order
//! and parse counters without returning spectra or the original input text.
use crate::{extract, fence::import_allowed, Outcome};
use mzlab_core::error::Error;
use mzlab_lib::import::{publish_paths, Origin, PathReport, Report};
use mzlab_lib::parse::Format;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const HELP: &str = "mzlab-cli lib import: index files and folders for spectrum match --lib.

usage: mzlab-cli lib import FILE... --dir OUTPUT_DIR

  FILE...            local MSP, MGF, MassBank, JSON or mzlib files and folders, recursively in name order
  --dir OUTPUT_DIR   existing folder for numbered .mzlib archives. Existing files are never replaced.

The lib-import/1 JSON lists each input, its zero-based argument (source) and its result.
For duplicates, first is the zero-based row of the first successful import, including skipped
rows in the numbering. Use each imported output with spectrum match --lib.
Exit codes: 0 batch completed (check skipped), 2 usage, 4 missing input, 6 invalid destination.";

fn row(report: PathReport) -> Value {
    let mut item = json!({"source": report.source, "input": report.input.to_string_lossy()});
    match report.result {
        Err(e) => {
            item["status"] = json!("skipped");
            item["error"] = json!(e.key);
            // Only numeric diagnostics travel through MCP, never input text.
            for (name, value) in e.params {
                if name == "dropped"
                    && let Ok(n) = value.parse::<u64>()
                {
                    item["stats"] = json!({"dropped": n});
                }
            }
        }
        Ok(Report::Duplicate { first }) => {
            item["status"] = json!("duplicate");
            item["first"] = json!(first);
        }
        Ok(Report::Imported {
            origin,
            spectra,
            digest,
        }) => {
            item["status"] = json!("imported");
            item["output"] = json!(report.destination.map(|p| p.to_string_lossy().into_owned()));
            item["spectra"] = json!(spectra);
            item["sha256"] = json!(digest);
            let format = match origin {
                Origin::Indexed => "indexed",
                Origin::Slim => "slim",
                Origin::Text(format, s) => {
                    item["stats"] = json!({
                        "read": s.read, "dropped": s.dropped, "no_prec": s.no_prec,
                        "no_peaks": s.no_peaks, "broken": s.broken, "cut": s.cut,
                        "comma_ambig": s.comma_ambig, "comma_mixed": s.comma_mixed,
                        "count_mismatch": s.count_mismatch, "half_peak": s.half_peak,
                        "charge_conflict": s.charge_conflict
                    });
                    match format {
                        Format::Msp => "msp",
                        Format::Mgf => "mgf",
                        Format::MassBank => "massbank",
                        Format::Json => "json",
                    }
                }
            };
            item["format"] = json!(format);
        }
    }
    item
}

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--dir"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let destinations = p.all("--dir");
    let [dest] = destinations.as_slice() else {
        return Outcome::fail("lib import needs one --dir OUTPUT_DIR");
    };
    let inputs: Vec<_> = p.pos.iter().map(PathBuf::from).collect();
    if inputs.is_empty() {
        return Outcome::fail("lib import needs at least one file or folder");
    }
    let output = Path::new(dest);
    let denied =
        || Outcome::fail_error(&Error::new("err.mcp.path.outside").with("path", "lib import"));
    if !import_allowed(output) || !inputs.iter().all(|p| import_allowed(p)) {
        return denied();
    }
    if inputs.iter().all(|p| p.symlink_metadata().is_err()) {
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", &p.pos[0]));
    }
    if !output.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Outcome::fail_error(
            &Error::new("err.cli.out")
                .with("path", dest)
                .with("detail", "expected an existing directory"),
        );
    }
    let Ok(batch) = publish_paths(&inputs, output, import_allowed) else {
        return denied();
    };
    let rows: Vec<_> = batch.into_iter().map(row).collect();
    let count = |status: &str| rows.iter().filter(|r| r["status"] == status).count();
    let answer = json!({"schema":"lib-import/1", "imported":count("imported"),
        "duplicates":count("duplicate"), "skipped":count("skipped"), "files":rows});
    Outcome::ok(format!("{answer}\n").into_bytes())
}
