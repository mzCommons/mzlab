//! `mzlab-cli table evidence`: what mzLab knows of a row in one short record, or a shortlist that keeps what it leaves out (`row-evidence/1`). The bytes are those
//! of the browser (`table_row_evidence`) and of the app (`feat/table`, kind `row_evidence`): one engine, `mzlab_ops::run::table::core`.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_ops::run::table::core;

use super::table_products_cmd::proposed_of;
use super::table_row_cmd::{read, samples_of};
use super::Entry;
use crate::{extract, Outcome};

pub(super) const ENTRY: Entry = Entry::new(
    "table evidence",
    "mzlab-cli table evidence TABLE.mzfeat [--rows IDS] [--shortlist]   evidence of a row",
    run,
)
.schema("row-evidence/1")
.exits(&[0, 2, 3, 4, 6]);

const HELP: &str = "mzlab-cli table evidence: what mzLab already knows of a row, joined by its id in one short record, or a shortlist (row-evidence/1).

usage: mzlab-cli table evidence TABLE.mzfeat --rows ID[,ID...] [--candidates FILE.json]... [--formulas FILE.json]... [--samples FILE.json] [--json] [--out PATH]
       mzlab-cli table evidence TABLE.mzfeat --shortlist [--keep ID[,ID...]] [the same options]

  TABLE.mzfeat    a feature table (`features`, `flow run`)
  --rows IDS      the ids of the rows (the first column of the CSV)
  --candidates F  library matches of the rows (candidates/1, `table.match`); it can be repeated
  --formulas F    formula candidates of the rows (formulas/1, `formula.ms1` or `formula.ms2`); it can be repeated
  --shortlist     propose the rows to look at first; with --rows, among those only
  --keep IDS      rows the shortlist never leaves out
  --samples F     a samples/1 document (`sample table`); without it the types and times are proposed from the file names (noted on stderr)
  --json          accepted: the answer is always JSON
  --out PATH      write there instead of the standard output

A source without the row is null, never zero. Each part has a `link` to where it came from (`FILE#/hits/3`, `tptab/1#id=7`).
agreement: `agree` or `disagree` (the product table and the library give a formula, equal or not), `not_comparable` (both have the row, one has no formula or the
match is an analogue), `product_only`, `library_only`; null when neither has the row.
--shortlist deletes nothing: `kept` and `left_out`, in groups by the first reason that applies: in_source (a fragment made in the source), blank, dark, t0 (seen
in that control), no_evidence (no product, library match or formula), formula_far (under half of the heavy atoms in common with the parent and no rule), same_ion
(the m/z of `kept_id`, a stronger row at another time). A row in --keep stays, with that reason in `put_back`.
Exit codes: 0 ok; 2 usage; 3 a row that is not in the table, or a document of another format; 4 a file missing or unreadable; 6 --out cannot be written.";

/// The ids of a list `1,2,3`.
fn ids(p: &extract::Parsed, key: &str) -> std::result::Result<Option<String>, String> {
    let Some(text) = p.get(key) else {
        return Ok(None);
    };
    let one = |x: &str| x.trim().parse::<u32>().map(|n| n.to_string());
    let all: std::result::Result<Vec<_>, _> = text.split(',').map(one).collect();
    let all = all.map_err(|_| format!("{key} needs ids of rows, as 3,12"))?;
    Ok(Some(all.join(",")))
}

/// The documents of `key` as `[{"name","doc"}]`: the name is the one of the file.
fn documents(p: &extract::Parsed, key: &str) -> Result<String> {
    let mut o = Out::default();
    o.raw("[");
    for (i, path) in p.all(key).into_iter().enumerate() {
        let path = std::path::Path::new(path);
        let bad = |_| Error::new("err.cli.file").with("path", path.display().to_string());
        let doc = String::from_utf8(read(path)?).map_err(bad)?;
        let name = path.file_name().map(|n| n.to_string_lossy());
        o.raw(if i > 0 { ",{\"name\":" } else { "{\"name\":" });
        o.str(&name.unwrap_or_default());
        o.raw(",\"doc\":").raw(doc.trim_start_matches('\u{feff}'));
        o.raw("}");
    }
    o.raw("]");
    Ok(o.0)
}

fn answer(p: &extract::Parsed, table: &str, request: &str) -> Result<(String, bool)> {
    let table = read(table.as_ref())?;
    let (samples, proposed) = match p.get("--samples") {
        Some(s) => samples_of(Some(s.as_ref()), &table)?,
        None => (proposed_of(&table)?, true),
    };
    let (hits, formulas) = (documents(p, "--candidates")?, documents(p, "--formulas")?);
    let asked = format!("{{\"candidates\":{hits},\"formulas\":{formulas},{request}}}");
    let size = table.len() as u64;
    let text = core::row_evidence_json(&mut table.clone(), size, &samples, &asked)?;
    Ok((text + "\n", proposed))
}

/// The part of the request the options give: the rows, the shortlist and the rows to keep.
fn request(p: &extract::Parsed) -> std::result::Result<String, String> {
    let (rows, keep, shortlist) = (ids(p, "--rows")?, ids(p, "--keep")?, p.flag("--shortlist"));
    if rows.is_none() && !shortlist {
        return Err("table evidence needs --rows or --shortlist".into());
    }
    if keep.is_some() && !shortlist {
        return Err("--keep goes with --shortlist".into());
    }
    Ok(format!(
        "\"ids\":[{}],\"keep\":[{}],\"shortlist\":{shortlist}",
        rows.unwrap_or_default(),
        keep.unwrap_or_default()
    ))
}

fn run(args: Vec<String>) -> Outcome {
    let valued = [
        "--samples",
        "--rows",
        "--keep",
        "--candidates",
        "--formulas",
        "--out",
    ];
    let p = match extract::parse(args, &valued, &["--shortlist"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [table] = p.pos.as_slice() else {
        return Outcome::fail("table evidence takes one table");
    };
    let request = match request(&p) {
        Ok(r) => r,
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&p, table, &request) {
        Err(e) => {
            let mut o = Outcome::fail_error(&e);
            if matches!(
                e.key,
                "err.row_evidence.row" | "err.flow.format" | "error.badSamples"
            ) {
                o.code = 3;
            }
            o
        }
        Ok((t, proposed)) => {
            let mut o = crate::emit(t, &p.out());
            if proposed && o.code == 0 {
                o.stderr += "note.table.evidence.samples: no --samples, the types, series and times come from the file names\n";
            }
            o
        }
    }
}

#[cfg(test)]
#[path = "table_evidence_cmd_tests.rs"]
mod tests;
