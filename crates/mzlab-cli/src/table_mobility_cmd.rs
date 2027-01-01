//! `mzlab-cli table mobility`: the ion mobility and the CCS of the rows of a feature table (`row-mobility/1`), read from the files of the series. The bytes
//! are those of the browser (`table_mobility` of `table`, then `api/mobility` with `ions`) and of the app: `mzlab_ops::run::table::core::mobility_json`.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::routes::Query;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{read, samples_of, series_names};
use super::Entry;
use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table mobility: the ion mobility and the CCS of the rows of a feature table (row-mobility/1).

usage: mzlab-cli table mobility TABLE.mzfeat FILE... [--ppm P] [--set z=N,gas=G,temp=T] [--samples FILE.json] [--isomers NEW.mzfeat] [--dry-run] [--format json|csv] [--json] [--out PATH]

  TABLE.mzfeat  a feature table; it is read only and never changed
  FILE...       the files the table was made from (timsTOF or Agilent .d, Waters .raw, or an mzML or mzPeak with a mobility array), found in the table by their name without the extension
  --ppm P       half the m/z window around the row (default 20 ppm)
  --set z=N     the charge of the rows that have none in the table; without it such a row has a mobility but no CCS. gas=G and temp=T as in `ion ccs` (N2, 305 K)
  --isomers NEW also write a table where a row whose ion has two or more separate tops in its mobilogram (isomers) is one row for each top, each with its part of the
                area in every file. The document and the CSV are then those of the new table; `split` has the new ids of each old row, `whole` the rows with several tops
                left as they were (a file with a peak that was not given, or without signal). With no such row NEW has the bytes of TABLE. --set valley=0.3 is the highest
                signal between two tops, as a part of the lower one, and top=0.1 the smallest top, as a part of the highest
  --dry-run     with --isomers: write no table, only the document
  --samples F   a samples/1 document, as in `table row` (default: proposed from the file names)
  --format F    json (default), or csv: the CSV of the whole table (`id,mz,rt,...`, area, height and state per file) with the columns mobility_k0 (or
                mobility_ms), mobility_width and ccs at the end
  --json        accepted: the default format is JSON
  --out PATH    write there instead of the standard output

Each row is read in the file where its area is largest, over its peak there: the mobility is the apex of the mobilogram of the ion (`trace mobility --mz`), the width
is at half its height. In row-mobility/1 `rows` has {mob,width,ccs,z,file} by row id, and `why` where the CCS is null: charge (nothing says it), or unit (a drift time in ms and no
calibration in the run). `calibrations` has the one of each file that carries it (Waters mob_cal.csv, Agilent OverrideImsCal.xml): its CCS does not use gas and temp. `missing` names the files that gave nothing and why; `empty` counts the rows without a value. The document is also the `mobility` key of a view spec.
Exit codes: 0 ok; 1 no file has ion mobility; 2 usage (no file, a file the table does not name); 4 a table, samples or file missing or unreadable; 6 --out cannot be written.";

/// The catalog entry (in `features::TABLE`, after `table tag`).
pub(super) const ENTRY: Entry = Entry::new(
    "table mobility",
    "mzlab-cli table mobility TABLE FILE...   rows' CCS",
    run,
)
.schema("row-mobility/1")
.exits(&[0, 1, 2, 4, 6]);

/// The table the isomers are written in, and what makes a top separate.
struct Split {
    to: PathBuf,
    dry: bool,
    query: Vec<(String, String)>,
}

struct Job {
    table: PathBuf,
    files: Vec<PathBuf>,
    z: u32,
    query: Vec<(String, String)>,
    samples: Option<PathBuf>,
    csv: bool,
    out: Option<PathBuf>,
    split: Option<Split>,
}

fn job(args: Vec<String>) -> std::result::Result<Option<Job>, String> {
    let valued = [
        "--ppm",
        "--set",
        "--samples",
        "--format",
        "--out",
        "--isomers",
    ];
    let Some(p) = extract::parse(args, &valued, &["--dry-run"])? else {
        return Ok(None);
    };
    let (table, files) = match p.pos.split_first() {
        None => return Err("table mobility needs a table and its files".into()),
        Some((_, [])) => return Err("table mobility needs the files of the table".into()),
        Some((t, files)) => (t.into(), files.iter().map(PathBuf::from).collect()),
    };
    let (mut z, mut query, mut tops) = (0, Vec::new(), Vec::new());
    if let Some(v) = p.num("--ppm")? {
        if v <= 0.0 {
            return Err("--ppm needs a number above 0".into());
        }
        query.push(("ppm".to_string(), v.to_string()));
    }
    for one in p.all("--set").iter().flat_map(|v| v.split(',')) {
        match one.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("z", v)) => {
                let n = v.parse::<i32>().map(i32::unsigned_abs);
                z = n
                    .ok()
                    .filter(|n| (1..=1000).contains(n))
                    .ok_or("z needs a charge (a whole number)")?;
            }
            Some((k @ ("gas" | "temp"), v)) => query.push((k.into(), v.into())),
            Some((k @ ("valley" | "top"), v)) => {
                let part = v.parse::<f64>().ok().filter(|v| *v > 0.0 && *v <= 1.0);
                part.ok_or(format!("{k} needs a part from 0 to 1"))?;
                tops.push((k.into(), v.into()));
            }
            _ => {
                return Err(format!(
                    "--set takes z=N, gas=G, temp=T, valley=V or top=T, not {one}"
                ))
            }
        }
    }
    let (split, dry) = (p.get("--isomers").map(PathBuf::from), p.flag("--dry-run"));
    if split.is_none() && (dry || !tops.is_empty()) {
        return Err("--dry-run, valley and top need --isomers NEW.mzfeat".into());
    }
    // a wrong gas is a usage error, said before any file is read
    mzlab_core::ccs::Gas::of(&Query(query.clone())).map_err(|_| "--set: gas or temp is wrong")?;
    Ok(Some(Job {
        table,
        files,
        z,
        query,
        samples: p.get("--samples").map(Into::into),
        csv: p.csv()?,
        out: p.out(),
        split: split.map(|to| Split {
            to,
            dry,
            query: tops,
        }),
    }))
}

/// The name of a file without its folder and its extension (`a.mzML.gz` is `a`).
fn stem(name: &str) -> &str {
    let base = name.trim_end_matches(['/', '\\']);
    let base = base.rsplit(['/', '\\']).next().unwrap_or(base);
    let base = base.strip_suffix(".gz").unwrap_or(base);
    base.rsplit_once('.').map_or(base, |(s, _)| s)
}

/// `/api/mobility` with the `ions` of one file, on its first sample.
fn answer_of(file: &Path, ions: &str, query: &[(String, String)]) -> Result<String> {
    extract::with_tmp("rowmobility", |tmp| {
        let mut s = extract::open_sample(file, None, tmp)?;
        let mut q = query.to_vec();
        q.push(("ions".into(), ions.into()));
        mzlab_core::mobility_map::route(&mut s.routes, &Query(q), &mut s.mzml.r)
    })
}

/// The `[{"file":K,"answer":...},...]` of the files `asked` for by the engine; `notes` gets the files that were not given.
fn answers(
    j: &Job,
    asked: &str,
    more: &[(&str, &str)],
    at: &[Option<&PathBuf>],
    notes: &mut String,
) -> Result<String> {
    let mut query = j.query.clone();
    query.extend(more.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let v = parse(asked.as_bytes())?;
    let mut req = Out::default();
    let files = v.get("files").map_or(&[][..], Value::arr);
    for (n, f) in files.iter().enumerate() {
        let k = f.get("file").and_then(Value::f64).unwrap_or(0.0) as usize;
        let name = f.get("name").and_then(Value::str).unwrap_or("");
        req.raw(if n > 0 { ",{\"file\":" } else { "[{\"file\":" })
            .int(k as i64);
        let got = match at.get(k).copied().flatten() {
            Some(p) => {
                let ions = f.get("ions").map(ions_text).unwrap_or_default();
                match answer_of(p, &ions, &query) {
                    // a file of the series without mobility is said in the document; any other failure stops the command
                    Err(e) if e.key == "err.mobility.none" => Err(e.key),
                    other => Ok(other?),
                }
            }
            None => {
                let note = format!(
                    "note.table.mobility.file: {name} was not given: its rows have no mobility\n"
                );
                if !notes.contains(&note) {
                    *notes += &note;
                }
                Err("err.cli.file")
            }
        };
        match got {
            Ok(t) => req.raw(",\"answer\":").str(&t),
            Err(key) => req.raw(",\"error\":").str(key),
        };
        req.raw("}");
    }
    req.raw(if files.is_empty() { "[]" } else { "]" });
    Ok(req.0)
}

/// The document, the new table of `--isomers` (`None` when no row was split) and the notes on the files that were not given.
fn answer(
    j: &Job,
    table: &[u8],
    samples: &str,
    at: &[Option<&PathBuf>],
) -> Result<(String, Option<Vec<u8>>, String)> {
    let size = table.len() as u64;
    let run = |req: &str| core::mobility_json(&mut table.to_vec(), size, samples, req);
    let asked = run(&format!("{{\"op\":\"ask\",\"z\":{}}}", j.z))?;
    let (z, mut notes) = (j.z, String::new());
    let Some(split) = &j.split else {
        let a = answers(j, &asked, &[], at, &mut notes)?;
        let doc = run(&format!("{{\"op\":\"join\",\"z\":{z},\"answers\":{a}}}"))?;
        return Ok((doc, None, notes));
    };
    let mut tops = vec![("tops", "1")];
    tops.extend(split.query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let a = answers(j, &asked, &tops, at, &mut notes)?;
    let asked = run(&format!("{{\"op\":\"parts\",\"z\":{z},\"answers\":{a}}}"))?;
    let b = answers(j, &asked, &[("area", "1")], at, &mut notes)?;
    let req = format!("{{\"op\":\"split\",\"z\":{z},\"answers\":{a},\"parts\":{b}}}");
    let made = core::mobility_split(&mut table.to_vec(), size, samples, &req)?;
    Ok((made.doc, made.table, notes))
}

fn ions_text(v: &Value) -> String {
    let mut o = Out::default();
    o.raw("[");
    for (n, r) in v.arr().iter().enumerate() {
        o.raw(if n > 0 { ",[" } else { "[" });
        for (i, x) in r.arr().iter().enumerate() {
            o.raw(if i > 0 { "," } else { "" }).raw(&number(x));
        }
        o.raw("]");
    }
    o.raw("]");
    o.0
}

/// A number of the request, `null` for the open end of a band.
fn number(v: &Value) -> String {
    let mut o = Out::default();
    match v.f64() {
        Some(x) => o.num(x),
        None => o.raw("null"),
    };
    o.0
}

fn made(j: &Job) -> std::result::Result<(String, String), Outcome> {
    let fail = |e: Error| crate::sample_select::fail(&e);
    let table = read(&j.table).map_err(fail)?;
    let (samples, _) = samples_of(j.samples.as_deref(), &table).map_err(fail)?;
    let names = series_names(&table, &samples).map_err(fail)?;
    let mut at: Vec<Option<&PathBuf>> = vec![None; names.len()];
    for f in &j.files {
        let own = f.to_string_lossy();
        let Some(k) = names.iter().position(|n| stem(n) == stem(&own)) else {
            let known = names.join(", ");
            return Err(Outcome::fail(&format!(
                "{own} is not a file of the table, which was made from {known}"
            )));
        };
        if at[k].replace(f).is_some() {
            return Err(Outcome::fail(&format!("{} was given twice", names[k])));
        }
    }
    let (doc, new, notes) = answer(j, &table, &samples, &at).map_err(fail)?;
    // without isomers the new table is the old one, byte for byte
    let table = new.unwrap_or(table);
    if let Some(s) = j.split.as_ref().filter(|s| !s.dry) {
        crate::emit::save(&s.to, &table).map_err(|e| Outcome::fail_error(&e))?;
    }
    if !j.csv {
        return Ok((doc + "\n", notes));
    }
    let (spec, sha) = (format!("{{\"mobility\":{doc}}}"), "");
    let size = table.len() as u64;
    core::table_file(&mut table.clone(), size, &samples, &spec, sha, 1, "full")
        .map(|t| (t, notes))
        .map_err(fail)
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Some(j)) => j,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let ins = std::iter::once(&j.table).chain(&j.files);
    let ins: Vec<String> = ins.map(|p| p.to_string_lossy().into_owned()).collect();
    let new = j.split.as_ref().map(|s| s.to.clone());
    if new.is_some() && new == j.out {
        return Outcome::fail("--isomers and --out need two files");
    }
    for to in [&j.out, &new] {
        if let Some(o) = crate::emit::over_input(to, ins.iter().map(String::as_str)) {
            return o;
        }
    }
    match made(&j) {
        Err(o) => o,
        Ok((text, notes)) => {
            let mut o = crate::emit(text, &j.out);
            if o.code == 0 {
                o.stderr += &notes;
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_mobility_cmd_tests.rs"]
mod tests;
