//! `mzlab-cli table slots`: the fixed slots of the feature view of one row (`feature-slots/1`): per slot filled, empty or na, the source of the evidence or the step and
//! command that fill it. The bytes are those of the browser (`table_slots`) and of the app (`feat/table` `slots`): one engine, `mzlab_ops::run::table::core`.

use mzlab_core::error::Result;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{links_of, read, row_job, samples_of, RowJob};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table slots: what fills each slot of the feature view of one row (feature-slots/1).

usage: mzlab-cli table slots TABLE.mzfeat --id N [--samples FILE.json] [--links MS2LINKS.json] [--pillars PILLARS.json] [--estimates SEMI.csv] [--json] [--out PATH]

  TABLE.mzfeat  a feature table (`features`, `flow run`, `quant`): the `id` of the first column of its CSV is --id
  --id N        the row; an id the table does not have is exit 5
  --samples F   a samples/1 document (`sample table`): types and times of the files; without it they are proposed from the file names (noted on stderr)
  --links F     the ms2links/1 of features.ms2_link (`flow run`) for this table: the ms2 slot lists the links of the row (file, index SHA-256, CE, apex RT, scans, N-rule parity, auto/user)
  --pillars F   the pillars/1 of tp.pillars (`flow run`) for this table: the link slot shows the row's three pillars of the link to its parent (MS2, RT shift, kinetics: sign, reason, numbers)
  --estimates F the CSV of quant.semi_estimate (`quant semi`) for this table: the semi slot shows the estimate of the row with its 90 % interval, never calibrated; without it the slot is empty (no standards)
  --json        accepted: the answer is always JSON
  --out PATH    write there instead of the standard output

Slots in a fixed order: structure, xic, kinetics, ms2, isotopes, uv, sim, link, semi. Each has `state` (filled: the table holds evidence; empty: nothing yet; na: this table cannot hold it, `reason` says why),
`evidence` (the numbers the table has, else null), `source` (output, step that writes it, input files with SHA-256) when filled, and `fill` (the Flow step and the command) when not.
Exit codes: 0 ok; 2 usage (no --id); 3 --links, --pillars or --estimates is not of this table (err.ms2links.table, err.pillars.table, err.semi.table); 4 table, samples, links, pillars or semi missing or unreadable; 5 the id is not in the table; 6 --out cannot be written.";

type Job = RowJob;

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    row_job(
        args,
        "table slots",
        HELP,
        &["--links", "--pillars", "--estimates"],
    )
}

fn answer(j: &Job) -> Result<(String, bool)> {
    let table = read(&j.table)?;
    let (samples, proposed) = samples_of(j.samples.as_deref(), &table)?;
    let name = j
        .table
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let text = core::slots_json(
        &mut table.clone(),
        table.len() as u64,
        &samples,
        j.id,
        &name,
        &links_of(j.parsed.get("--links").map(std::path::Path::new))?,
        &links_of(j.parsed.get("--pillars").map(std::path::Path::new))?,
        &links_of(j.parsed.get("--estimates").map(std::path::Path::new))?,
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
                o.stderr += "note.table.slots.samples: no --samples, the types and times come from the file names\n";
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_slots_cmd_tests.rs"]
mod tests;
