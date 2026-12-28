//! `mzlab-cli table qc`: the quality control of a feature table (`qc/2`). The bytes are those of the browser (`table_qc`) and of the app (`feat/table`, kind `qc`):
//! one engine, `mzlab_ops::run::table::core`.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::parse;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{read, samples_of};
use super::Entry;
use crate::{extract, Outcome};

pub(super) const ENTRY: Entry = Entry::new(
    "table qc",
    "mzlab-cli table qc TABLE.mzfeat   quality control",
    run,
)
.schema("qc/2")
.exits(&[0, 2, 3, 4, 6]);

const HELP: &str = "mzlab-cli table qc: the quality control of a feature table, by file and by feature (qc/2).

usage: mzlab-cli table qc TABLE.mzfeat [--samples FILE.json] [--view VIEW.json] [--json] [--out PATH]

  TABLE.mzfeat  a feature table (`features`, `flow run`)
  --samples F   a samples/1 document (`sample table`): types and injection order of the files; without it they are proposed from the file names (noted on stderr)
  --view F      the output of `table.filter` (`flow run`), or a view spec: only the rows it keeps, with its normalisation
  --json        accepted: the answer is always JSON
  --out PATH    write there instead of the standard output

file: per file its type, injection order, peaks detected, targeted, filled and absent, and total area. groups: median CV of the replicates of a condition.
filled_qc: the rows with filled QC areas (`qc_n` areas, `filled` of them filled).
blank_peaks: the rows with a peak in a blank: the highest one and the injection before it. `carryover_pct` = area in the blank / area before it x 100, null without a peak
before it. `column` and `previous_column` are places in `file`, from 0.
Areas in these two lists are measured ones, without normalisation. `id` is the first column of the CSV.
Exit codes: 0 ok; 2 usage; 3 the samples or the view are not of this table; 4 a file missing or unreadable; 6 --out cannot be written.";

/// The view spec of `--view`: the one a view of `table.filter` was made with (of this table: SHA-256 checked), else the text itself.
fn spec_of(given: Option<&str>, table: &[u8]) -> Result<String> {
    let Some(path) = given else {
        return Ok(String::new());
    };
    let text = String::from_utf8(read(path.as_ref())?).map_err(|_| Error::new("error.badView"))?;
    let doc = parse(text.as_bytes()).map_err(|_| Error::new("error.badView"))?;
    if doc.get("origin").is_none() && doc.get("origine").is_none() {
        return Ok(text);
    }
    let (made_from, spec) = core::view_origin(&text)?;
    if made_from != mzlab_core::budget::sha256_hex(table) {
        return Err(Error::new("err.flow.export.view"));
    }
    Ok(spec)
}

/// Samples or a view that are not of this table are exit 3.
fn refused(e: &Error) -> Outcome {
    let mut o = Outcome::fail_error(e);
    if matches!(
        e.key,
        "error.badSamples" | "error.badView" | "err.flow.export.view"
    ) {
        o.code = 3;
    }
    o
}

fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, &["--samples", "--view", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [path] = p.pos.as_slice() else {
        return Outcome::fail("table qc takes one table");
    };
    let made = || -> Result<(String, bool)> {
        let table = read(path.as_ref())?;
        let (samples, proposed) = samples_of(p.get("--samples").map(AsRef::as_ref), &table)?;
        mzlab_core::samples::from_json(samples.as_bytes())
            .map_err(|_| Error::new("error.badSamples"))?;
        let spec = spec_of(p.get("--view"), &table)?;
        let size = table.len() as u64;
        let text = core::qc_json(&mut table.clone(), size, &samples, &spec)?;
        Ok((text + "\n", proposed))
    };
    match made() {
        Err(e) => refused(&e),
        Ok((t, proposed)) => {
            let mut o = crate::emit(t, &p.out());
            if proposed && o.code == 0 {
                o.stderr += "note.table.qc.samples: no --samples, the types and the order come from the file names\n";
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_qc_cmd_tests.rs"]
mod tests;
