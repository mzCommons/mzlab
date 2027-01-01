//! `mzlab-cli table kinetics`: the kinetics slot of one row (`kin-series/1`): per condition and time the area and height of each replicate, normalised, with mean, SD and n.
//! The bytes are those of the browser (`table_kinetics`) and of the app (`feat/table` `kinetics`): one engine, `mzlab_ops::run::table::core`.

use mzlab_core::error::Result;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{read, row_job, samples_of, RowJob};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table kinetics: area and height of one feature over time, per condition (kin-series/1).

usage: mzlab-cli table kinetics TABLE.mzfeat --id N [--samples FILE.json] [--json] [--out PATH]

  TABLE.mzfeat  the feature table of a `flow run`: the `id` of the first column of its CSV is --id
  --id N        the row; an id the table does not have is exit 5
  --samples F   a samples/1 document (`sample table`): types, groups and times of the files; without it they are proposed from the file names (noted on stderr)
  --json        accepted: the answer is always JSON
  --out PATH    write there instead of the standard output

One condition per group of the files of kind sample, dark and t0 (the kind when the group is empty); one point per time with the replicates. Area and height are each divided by the
largest value of the row. `mean`, `sd` (sample SD, null for n below 2) and `n` count the replicates with a number; `absent` is a point at 0, `na` (file does not cover the window) has no number.
`decisions` lists every choice. The kinetic fit is `quant.kinetics`.
Exit codes: 0 ok; 2 usage (no --id); 4 table or samples missing or unreadable; 5 the id is not in the table; 6 --out cannot be written.";

type Job = RowJob;

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    row_job(args, "table kinetics", HELP, &[])
}

fn answer(j: &Job) -> Result<(String, bool)> {
    let table = read(&j.table)?;
    let (samples, proposed) = samples_of(j.samples.as_deref(), &table)?;
    let name = j
        .table
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let text = core::kinetics_json(
        &mut table.clone(),
        table.len() as u64,
        &samples,
        j.id,
        &name,
    )?;
    Ok((text + "\n", proposed))
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&j) {
        Err(e) => Outcome::fail_error(&e),
        Ok((t, proposed)) => {
            let mut o = crate::emit(t, &j.out);
            if proposed && o.code == 0 {
                o.stderr += "note.table.kinetics.samples: no --samples, the types and times come from the file names\n";
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_kinetics_cmd_tests.rs"]
mod tests;
