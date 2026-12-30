//! Check handwritten assignments without importing them into a catalogue.
//! Leave parsing and all findings to the molecules route used by the app and site.

use crate::{argv, emit, error_text, samples_import::table_text, Outcome};
use serde_json::json;

const HELP: &str =
    "mzlab-cli table check: review handwritten assignments without changing the table.

usage: mzlab-cli table check FILE|- [--ppm P] [--json] [--out PATH]

  FILE        CSV or pasted table (- reads standard input). Include name, ion, mz and
              formula or SMILES. RT and fragments are optional.
  --ppm P     tolerance from 0 to 100 ppm (default 5)
  --json      print the JSON report (default)
  --out PATH  save the report instead of printing it

The report preserves the header and original cells. Inspect rows[].findings for problems.
Exit 0 means the check ran, even with findings. Exit 1 means invalid table columns,
2 invalid arguments, 4 unreadable input and 6 an output write failure.";

pub(crate) const ENTRY: crate::cmd::Entry = crate::cmd::Entry::new(
    "table check",
    "mzlab-cli table check FILE|- [--ppm P] [--out PATH]   check handwritten assignments",
    run,
)
.exits(&[0, 1, 2, 4, 6]);

fn run(args: Vec<String>) -> Outcome {
    let a = match argv::split(args, HELP, &[("--ppm", "a tolerance")]) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let [src] = a.pos.as_slice() else {
        return emit::usage("table check needs one table file or -");
    };
    if let Some(o) = emit::over_input(&a.out, [src.as_str()]) {
        return o;
    }
    let mut request = json!({});
    if let Some(raw) = a.last("--ppm") {
        let Ok(ppm) = raw.parse::<f64>() else {
            return Outcome::fail_error(&mzlab_core::Error::new("err.subxic.ppm"));
        };
        request["ppm"] = json!(ppm);
    }
    let table = argv::read_input(src)
        .map_err(|e| error_text::unread(src, &e))
        .and_then(|bytes| {
            table_text::decode_text(&bytes).map_err(|e| error_text::file_error(src, e))
        });
    request["csv"] = match table {
        Ok(csv) => csv.into(),
        Err(e) => return Outcome::fail_error(&e),
    };
    match mzlab_core::molecules::route("check_assignments", &request.to_string()) {
        Ok(report) => emit::emit(format!("{report}\n"), &a.out),
        Err(e) => Outcome::fail_error(&e),
    }
}
