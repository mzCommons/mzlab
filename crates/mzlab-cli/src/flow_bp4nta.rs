//! `mzlab-cli flow bp4nta RECORD [--pfas PFAS.json] [--fields FIELDS.json] [--min-fragments N] [--format json|csv] [--out PATH]`: the BP4NTA reporting
//! sheet of a run (`bp4nta/1`, `mzlab_core::bp4nta`), the same bytes as the `.wasm` `flowtab` (`bp4nta_sheet`). Beside `flow record`: the sheet is
//! built from the record, which exists only once the run has ended, so it is not a Flow step.

use mzlab_core::bp4nta::{sheet_csv, sheet_text, Inputs, MIN_FRAGMENTS};
use mzlab_core::error::{Error, Result};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli flow bp4nta: the BP4NTA Study Reporting Tool sheet of a run, with the PFAS confidence level of each feature.

usage: mzlab-cli flow bp4nta RECORD [--pfas PFAS.json] [--fields FIELDS.json] [--min-fragments N] [--format json|csv] [--json] [--out PATH]

  RECORD            the mzrun/2 record of the run (`flow record`)
  --pfas F          a pfas/1 document (`table pfas --json`): each feature gets its PFAS level (Charbonnet et al. 2022, only 4 and 5b are set
                    by mzLab) beside its Schymanski level, with the reasons and what the next level needs
  --fields F        a JSON object field id -> text (your notes), for what the record cannot say (chromatography, instrument, sample_prep, ...);
                    the ids are those of `fields` in the output
  --min-fragments N fluorinated diagnostic fragments for PFAS level 5b (default 2)
  --format F        json (default, bp4nta/1) or csv (one row per field, then one per feature)
  --out PATH        write there instead of the standard output

Every field is `filled` (from the record), `filled_by_note` or `missing`; `missing` lists the ids to complete.
Exit codes: 0 ok; 2 usage; 4 a file missing or unreadable, not the document named (err.bp4nta.input), or a --fields id the sheet has not (err.bp4nta.field); 6 --out cannot be written.";

fn read(p: &str) -> Result<Vec<u8>> {
    std::fs::read(p).map_err(|e| {
        Error::new("err.bp4nta.input")
            .with("what", p)
            .with("detail", e.to_string())
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(
        args,
        &["--pfas", "--fields", "--min-fragments", "--format", "--out"],
        &[],
    ) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let usage = || -> std::result::Result<(String, bool, u32), String> {
        let [rec] = p.pos.as_slice() else {
            return Err("flow bp4nta takes one record".into());
        };
        let csv = p.csv()?;
        if json && csv {
            return Err("--json and --format csv exclude each other".into());
        }
        let min = match p.get("--min-fragments") {
            None => MIN_FRAGMENTS,
            Some(v) => v
                .parse::<u32>()
                .map_err(|_| "--min-fragments needs a whole number".to_string())?,
        };
        Ok((rec.clone(), csv, min))
    };
    let (rec, csv, min) = match usage() {
        Ok(u) => u,
        Err(e) => return Outcome::fail(&e),
    };
    let go = || -> Result<String> {
        let record = read(&rec)?;
        let pfas = p.get("--pfas").map(read).transpose()?;
        let notes = p.get("--fields").map(read).transpose()?;
        let i = Inputs {
            record: &record,
            pfas: pfas.as_deref(),
            notes: notes.as_deref(),
            min_fragments: min,
        };
        if csv {
            sheet_csv(&i)
        } else {
            sheet_text(&i)
        }
    };
    match go() {
        Ok(t) => crate::emit(t, &p.out()),
        Err(e) if e.key == "err.bp4nta.field" => Outcome::fail_error(&e)
            .with_hint("the field ids are the `id` of each entry of `fields` in the JSON output"),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "flow_bp4nta_tests.rs"]
mod tests;
