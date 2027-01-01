//! `mzlab-cli peak alkanes FILE`: the n-alkane series of a GC-MS run (`ri-ladder/1`, the bytes of `api/riladder`), and the series a command
//! takes with `--alkanes`: such a document or the alkane run itself.

use std::path::Path;

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out};
use mzlab_core::ri::{Ladder, Method};
use mzlab_core::routes::Query;

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli peak alkanes: the n-alkane series of a GC-MS (EI) run of an alkane standard, as JSON (ri-ladder/1), to compute retention indices.

usage: mzlab-cli peak alkanes FILE [--first N] [--method linear|log] [--t0 MIN] [--sample ID] [--out PATH]

  FILE          the run of the alkane standard (a vendor file or an mzML)
  --first N     carbon number of the first alkane of the series; without it the molecular ions (14n+2) give the numbers
  --method M    linear (default): van den Dool and Kratz, for a temperature programme; log: Kovats, isothermal
  --t0 MIN      dead time in minutes, needed by --method log
  --sample ID   the sample of a file of several
  --out PATH    write there instead of the standard output

The answer lists each alkane (carbons, rt_min, molecular_ion: whether it was seen) and the retention times of the alkane-like peaks left out
(left_out, e.g. branched alkanes). No index is given outside the series. `peak table --alkanes` and `spectrum match --alkanes` take this
document (it can be edited by hand) or the alkane run itself. Exit codes: 0 done, 1 no series in the run, 2 usage, 4 file missing or
unreadable, 5 unknown sample, 6 --out not writable.";

const VALUED: [&str; 5] = ["--first", "--method", "--t0", "--sample", "--out"];

/// The `api/riladder` query of the options.
fn query_of(p: &Parsed) -> std::result::Result<String, String> {
    let mut q = String::new();
    if let Some(n) = p.num("--first")? {
        if !(1.0..=200.0).contains(&n) || n.fract() != 0.0 {
            return Err("--first needs a carbon number from 1 to 200".into());
        }
        q.push_str(&format!("&first={n}"));
    }
    match p.get("--method") {
        None | Some("linear") => {}
        Some("log") => q.push_str("&method=log"),
        Some(_) => return Err("--method takes linear or log".into()),
    }
    if let Some(t) = p.num("--t0")? {
        q.push_str(&format!("&t0={t}"));
    }
    Ok(q)
}

/// The document of the series of the run `file` and what stderr says of the read.
fn document(file: &Path, sample: Option<u32>, query: &str) -> Result<(String, String)> {
    extract::with_tmp("alkanes", |tmp| {
        let mut s = extract::open_sample(file, sample, tmp)?;
        let doc = s.routes.ri_ladder(&Query::parse(query))?;
        Ok((doc, s.note.clone()))
    })
}

/// The series of `--alkanes PATH`: a `ri-ladder/1` file (`.json`) or an alkane run, whose series is found with the defaults.
pub(crate) fn ladder_of(path: &str) -> Result<Ladder> {
    let file = Path::new(path);
    let json = file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let text = if json {
        std::fs::read(file).map_err(|e| {
            Error::new("err.cli.file")
                .with("path", path)
                .with("detail", e)
        })?
    } else {
        document(file, None, "")?.0.into_bytes()
    };
    Ladder::parse(&text)
}

/// The one line that says which series gives the indices.
pub(crate) fn note(l: &Ladder) -> String {
    let (a, b) = (l.members[0], l.members[l.members.len() - 1]);
    format!(
        "note: retention index from {} n-alkanes, C{} to C{} ({}); none outside {} to {} min",
        l.members.len(),
        a.carbons,
        b.carbons,
        match l.method {
            Method::Linear => "van den Dool and Kratz",
            Method::Log => "Kovats",
        },
        a.rt,
        b.rt
    )
}

pub fn run(args: Vec<String>) -> Outcome {
    match extract::parse(args, &VALUED, &[]) {
        Ok(Some(p)) => answer(&p).unwrap_or_else(|o| o),
        Ok(None) => Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => Outcome::fail(&e),
    }
}

fn answer(p: &Parsed) -> std::result::Result<Outcome, Outcome> {
    let [file] = p.pos.as_slice() else {
        return Err(Outcome::fail("peak alkanes needs one file (see --help)"));
    };
    let file = Path::new(file);
    let query = query_of(p).map_err(|e| Outcome::fail(&e))?;
    let sample = p.sample(file).map_err(|e| Outcome::fail(&e))?;
    let (doc, note) = document(file, sample, &query).map_err(|e| crate::sample_select::fail(&e))?;
    let mut o = crate::emit(format!("{doc}\n"), &p.out());
    if o.code == 0 {
        o.stderr.push_str(&note);
    }
    Ok(o)
}

/// `--alkanes`: the series as the `alkanes` member of the request, with `ei=true`. The engine takes the index of the scan time from it (`query_ri`).
pub(crate) fn with_alkanes(
    mut set: Vec<(String, String)>,
    alkanes: Option<&str>,
) -> Result<(Vec<(String, String)>, String)> {
    let Some(path) = alkanes else {
        return Ok((set, String::new()));
    };
    let ladder = ladder_of(path)?;
    if !set.iter().any(|(k, _)| k == "ei") {
        set.push(("ei".into(), "true".into()));
    }
    let mut o = Out::default();
    o.raw("{\"schema\":\"ri-ladder/1\",");
    ladder.write_members(&mut o);
    o.raw("}");
    set.push(("alkanes".into(), o.0));
    let mut said = format!("{}\n", note(&ladder));
    if set.iter().any(|(k, _)| k == "ri") {
        said.push_str("note: --set ri wins over the alkane series\n");
    }
    Ok((set, said))
}

/// What stderr says of the index the engine took from the series.
pub(crate) fn index_note(doc: &str) -> String {
    let Ok(v) = parse(doc.as_bytes()) else {
        return String::new();
    };
    match v.get("query_ri") {
        Some(x) => match x.f64() {
            Some(ri) => format!("note: retention index {ri} of the scan\n"),
            None => "warning: no retention index (the scan is outside the alkane series or has no time): searched without it\n".into(),
        },
        None => String::new(),
    }
}

#[cfg(test)]
#[path = "alkanes_cmd_tests.rs"]
mod tests;
