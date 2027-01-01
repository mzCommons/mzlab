//! `mzlab-cli table uv`: the UV-Vis slot of one feature (`feature-uv/1`): the DAD spectrum at the apex, its difference against a blank or T0 run, the lambda-max and the other
//! rows inside the UV peak window. The bytes are those of the browser (`item_pda_uv`) and of the app (`lr_pda_uv`): one function, `mzlab_core::uvfeat`.

use mzlab_core::error::Result;

use super::table_row_cmd::{read, samples_of};
use crate::dad_read::dad_of;
use crate::dad_ms::with_ms;
use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table uv: the UV-Vis slot of one feature of a table (feature-uv/1).

usage: mzlab-cli table uv TABLE.mzfeat --id N --pda FILE [--blank FILE] [--delay auto|MIN] [--samples FILE.json] [--json] [--out PATH]

  TABLE.mzfeat  a feature table (`features`, `flow run`, `quant`): the `id` of the first column of its CSV is --id
  --pda FILE    the run with the DAD (.wiff or mzML with the matrix) in which the feature was measured
  --blank FILE  the blank or T0 run: its DAD is subtracted at the same time (no shift, no scale; the report is in `diff.sub`)
  --delay D     DAD-to-MS delay in minutes: UV time = MS time - D. `auto` (default) is the engine's estimate (`dad delay`), logged on stderr; a number is yours (source `user`)
  --samples F   a samples/1 document, as for `table slots`
  --out PATH    write there instead of the standard output

Gives the spectrum at the UV time of the apex, the lambda-max (`basis`: difference, peak_edges or apex), the UV peak at that time with its edges and, listed and never decided,
the other rows whose time lies inside the peak (`coeluting`). A time with no UV peak gives `peak` null, no list and the warning `no_uv_peak`.
`delay.source` is auto, user, or none (too few UV peaks matched the TIC: 0 used, warning `delay_unmatched`).
Exit codes: 0 ok; 1 data error (no DAD in the file, bad delay); 2 usage; 4 table or samples missing; 5 the id is not in the table; 6 --out cannot be written.";

struct Job {
    table: std::path::PathBuf,
    id: u32,
    pda: std::path::PathBuf,
    blank: Option<std::path::PathBuf>,
    delay: Option<f64>,
    samples: Option<std::path::PathBuf>,
    out: Option<std::path::PathBuf>,
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let valued = ["--id", "--pda", "--blank", "--delay", "--samples", "--out"];
    let Some(p) = extract::parse(args, &valued, &[])? else {
        return Ok(Err(HELP));
    };
    let table = match p.pos.as_slice() {
        [t] => std::path::PathBuf::from(t),
        [] => return Err("table uv needs a table".into()),
        _ => return Err("table uv takes one table".into()),
    };
    let id = p
        .get("--id")
        .ok_or("table uv needs --id")?
        .parse::<u32>()
        .map_err(|_| "--id needs a row id (a whole number)")?;
    let delay = match p.get("--delay") {
        None | Some("auto") => None,
        Some(v) => Some(
            v.parse::<f64>()
                .ok()
                .filter(|d| d.is_finite())
                .ok_or("--delay needs `auto` or minutes")?,
        ),
    };
    Ok(Ok(Job {
        table,
        id,
        pda: p.get("--pda").ok_or("table uv needs --pda FILE")?.into(),
        blank: p.get("--blank").map(Into::into),
        delay,
        samples: p.get("--samples").map(Into::into),
        out: p.out(),
    }))
}

/// The delay to use and its source: the one given, else the engine's estimate (`none` when no UV peak matches the TIC); the line for stderr says which.
fn delay_of(j: &Job, notes: &mut String) -> Result<(f64, &'static str)> {
    if let Some(d) = j.delay {
        *notes += &format!("note.table.uv.delay: {d} min, given (user)\n");
        return Ok((d, "user"));
    }
    let answer = with_ms(&j.pda, None, &mut |s| s.delay())?;
    let (min, source, peaks, corr) = mzlab_core::uvfeat::delay_from_answer(&answer);
    *notes += &if source == "auto" {
        format!(
            "note.table.uv.delay: {min} min, estimated from {peaks} peaks, corr {corr} (auto)\n"
        )
    } else {
        "note.table.uv.delay: too few UV peaks match the TIC, 0 min used (none); give --delay MIN\n"
            .to_string()
    };
    Ok((min, source))
}

fn answer(j: &Job, notes: &mut String) -> Result<String> {
    let table = read(&j.table)?;
    let (samples, proposed) = samples_of(j.samples.as_deref(), &table)?;
    let query = mzlab_ops::run::table::uv::uv_query_json(
        &mut table.clone(),
        table.len() as u64,
        &samples,
        j.id,
    )?;
    if proposed {
        *notes += "note.table.slots.samples: no --samples, the types and times come from the file names\n";
    }
    let dad = dad_of(&j.pda, None)?;
    let blank = j.blank.as_deref().map(|b| dad_of(b, None)).transpose()?;
    let (delay, source) = delay_of(j, notes)?;
    let text = mzlab_core::uvfeat::uv_feature_json(&dad, blank.as_deref(), &query, delay, source)?;
    Ok(text + "\n")
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let mut notes = String::new();
    match answer(&j, &mut notes) {
        Err(e) => Outcome::fail_error(&e),
        Ok(t) => {
            let mut o = crate::emit(t, &j.out);
            if o.code == 0 {
                o.stderr += &notes;
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_uv_cmd_tests.rs"]
mod tests;
