//! `mzlab-cli table attrib`: the attribution table (`attrib/1`) of a feature table, and the decisions of the chemist on its rows. The decisions sit in a document
//! beside the table (the run file), never in the `.mzfeat`. The bytes are those of the browser (`table_attrib` of `table`) and of the app (`feat/table`
//! `attrib`): one engine, `mzlab_ops::run::table::core::attrib_json`.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, write_value, Out, Value};
use mzlab_feat::attrib::decide::Decisions;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{read, samples_of};
use super::Entry;
use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table attrib: the attribution table of a feature table (attrib/1) and the decisions on its rows.

usage: mzlab-cli table attrib TABLE.mzfeat [--decide ID --level L --reason TEXT --date D] [--clear ID] [--decisions FILE] [--identities FILE] [--annot FILE] [--hits FILE] [--return FILE...] [--from-sirius [--name NAME] [--port N]] [--actor A] [--samples FILE.json] [--order table|evidence] [--dry-run] [--json] [--out PATH]

One row per aligned ion signal; the views Overview, Measures, Evidence and Review share the rows. Rows and files have stable keys (row_uid, file_uid): a decision follows its row through a sort, a filter, a rename and a gap fill, and no longer counts, with a notice, when the evidence of the row changes; it stays in the decisions file, set aside, and counts again when that evidence is back.

  TABLE.mzfeat      a feature table; it is read and never changed
  --decide ID       decide the level of the row ID (needs --level); a row the table does not have is exit 5
  --level L         L1 to L5, or rejected
  --reason TEXT     why (kept in the Review view)
  --date D          the date to record (the program has no clock of its own; default: empty)
  --clear ID        take away the decision of the row ID
  --decisions FILE  the attrib-decisions/1 document (default: TABLE.attrib.json beside the table; missing = none yet). It is rewritten after --decide or --clear, unless --dry-run
  --identities FILE a JSON list [{id, level, name, alternatives, polarity}] from an identification step (default: TABLE.identities.json beside the table, when it is there); a row it does not name is Unknown
  --annot FILE      the annot/1 of annot.level (level and name of each row; the query is the row id)
  --hits FILE       a candidates/1 file: its other names are the alternatives of a row
  --return FILE     read back a result table of SIRIUS 6 (structure_identifications, formula_identifications, canopus_structure_summary, spectral_matches) or GNPS2 (merged_results_with_gnps); repeat for each file. The answer is a candidates/1 (its `report` counts the ids that are not rows of TABLE), not an attrib/1; give it to a later run as `hits`, or write it to TABLE.hits.json (--out) and `flow save` keeps it
  --from-sirius     read back what the SIRIUS 6 open on this computer found (best formula, structure and compound classes) for the rows sent with `sirius send`; the same answer as --return. It starts no computation there
  --name NAME       with --from-sirius: the project of SIRIUS; without it the only one open, else the project mzLab
  --port N          with --from-sirius: the port of the service; without it the one SIRIUS writes in .sirius/sirius-6.port of the home folder
  --actor A         who decides: user (default), agent (an AI agent: say so) or auto; only the user changes or clears a decision of the user
  --samples F       a samples/1 document (default: proposed from the file names)
  --order O         the order of the rows: table (default) or evidence (the rows detected in two or more files first, then the others; the highest first in both)
  --dry-run         print the document and write nothing
  --json            accepted: the answer is always JSON (attrib/1; its `decisions` is the text kept in the run file)
  --out PATH        write the attrib/1 there instead of the standard output
Exit codes: 0 ok; 1 refused: the decision of the row is the user's (err.flow.review.user_decision), or SIRIUS has no result yet or no project that can be told (err.sirius.noresult, err.sirius.which); 2 usage; 3 --level is not a level (err.attrib.level), a document or a --return file is not valid (err.attrib.read, err.attrib.return), the actor is unknown; 4 table, samples or --decisions file not readable; 5 the row does not exist; 6 SIRIUS is not open, not logged in or without access to its API, and other errors.";

/// The catalog entry (in `features::TABLE`, after `table tag`).
pub(super) const ENTRY: Entry = Entry::new(
    "table attrib",
    "mzlab-cli table attrib TABLE.mzfeat [--decide ID --level L] [--clear ID]   attribution table",
    run,
)
.schema("attrib/1")
.exits(&[0, 1, 2, 3, 4, 5, 6]);

struct Job {
    table: std::path::PathBuf,
    decide: Option<u32>,
    clear: Option<u32>,
    level: String,
    reason: String,
    date: String,
    decisions: Option<std::path::PathBuf>,
    identities: Option<std::path::PathBuf>,
    annot: Option<std::path::PathBuf>,
    hits: Option<std::path::PathBuf>,
    returns: Vec<std::path::PathBuf>,
    /// The project and the port of the SIRIUS to read, with `--from-sirius`.
    sirius: Option<(Option<String>, Option<u16>)>,
    actor: String,
    samples: Option<std::path::PathBuf>,
    order: String,
    dry: bool,
    out: Option<std::path::PathBuf>,
}

fn id_of(v: Option<&str>) -> std::result::Result<Option<u32>, String> {
    v.map(|v| {
        v.parse::<u32>()
            .map_err(|_| "an id is a whole number".to_string())
    })
    .transpose()
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let names = [
        "--decide",
        "--level",
        "--reason",
        "--date",
        "--clear",
        "--decisions",
        "--identities",
        "--annot",
        "--hits",
        "--return",
        "--name",
        "--port",
        "--actor",
        "--samples",
        "--order",
        "--out",
    ];
    let Some(p) = extract::parse(args, &names, &["--dry-run", "--from-sirius"])? else {
        return Ok(Err(HELP));
    };
    let table = match p.pos.as_slice() {
        [t] => std::path::PathBuf::from(t),
        [] => return Err("table attrib needs a table".into()),
        _ => return Err("table attrib takes one table".into()),
    };
    let (decide, clear) = (id_of(p.get("--decide"))?, id_of(p.get("--clear"))?);
    if decide.is_some() && clear.is_some() {
        return Err("--decide and --clear are two actions: give one".into());
    }
    if decide.is_some() != p.get("--level").is_some() {
        return Err("--decide and --level go together".into());
    }
    let s = |k: &str| p.get(k).unwrap_or("").to_string();
    let order = p.get("--order").unwrap_or("table");
    if !["table", "evidence"].contains(&order) {
        return Err("--order is table or evidence".into());
    }
    let port = match p.get("--port").map(str::parse::<u16>) {
        None => None,
        Some(Ok(n)) if n > 0 => Some(n),
        Some(_) => return Err("--port needs a number from 1 to 65535".into()),
    };
    let name = p.get("--name").map(str::to_string);
    let sirius = p.flag("--from-sirius");
    if !sirius && (name.is_some() || port.is_some()) {
        return Err("--name and --port go with --from-sirius".into());
    }
    if (sirius || p.get("--return").is_some()) && (decide.is_some() || clear.is_some()) {
        return Err(
            "results are read back in a run of their own, without --decide or --clear".into(),
        );
    }
    Ok(Ok(Job {
        table,
        decide,
        clear,
        level: s("--level"),
        reason: s("--reason"),
        date: s("--date"),
        decisions: p.get("--decisions").map(Into::into),
        identities: p.get("--identities").map(Into::into),
        annot: p.get("--annot").map(Into::into),
        hits: p.get("--hits").map(Into::into),
        returns: p.all("--return").into_iter().map(Into::into).collect(),
        sirius: sirius.then_some((name, port)),
        actor: p.get("--actor").unwrap_or("user").to_string(),
        samples: p.get("--samples").map(Into::into),
        order: order.to_string(),
        dry: p.flag("--dry-run"),
        out: p.out(),
    }))
}

/// The decisions file: `--decisions`, else `TABLE.attrib.json` beside the table.
fn decisions_path(j: &Job) -> std::path::PathBuf {
    j.decisions
        .clone()
        .unwrap_or_else(|| j.table.with_extension("attrib.json"))
}

fn text_of(path: &std::path::Path, missing_ok: bool) -> Result<String> {
    match std::fs::read(path) {
        Ok(b) => String::from_utf8(b)
            .map_err(|_| Error::new("err.cli.file").with("path", path.display().to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && missing_ok => Ok(String::new()),
        Err(e) => Err(crate::error_text::file_error(path.display(), &e)),
    }
}

/// The request of the engine route: the text of the identities file is a JSON list, spliced in as the `identities` array.
/// Without `--identities`, the list beside the table: the decisions were made on its names, so leaving it out would set them all aside.
fn request(j: &Job, doc: &str) -> Result<String> {
    let mut req = Out::default();
    req.raw("{\"actor\":")
        .str(&j.actor)
        .raw(",\"order\":")
        .str(&j.order)
        .raw(",\"decisions\":")
        .str(doc);
    if !j.returns.is_empty() || j.sirius.is_some() {
        let mut files = match &j.sirius {
            Some((name, port)) => crate::cmd::sirius::result_tables(name.as_deref(), *port)?,
            None => Vec::new(),
        };
        for p in &j.returns {
            files.push(text_of(p, false)?);
        }
        req.0.clear();
        req.raw("{\"op\":\"return\",\"files\":[");
        for (i, f) in files.iter().enumerate() {
            req.raw(if i > 0 { "," } else { "" }).str(f);
        }
        req.raw("]}");
        return Ok(req.0);
    }
    let beside = Some(j.table.with_extension("identities.json")).filter(|p| p.is_file());
    if let Some(p) = j.identities.as_ref().or(beside.as_ref()) {
        let v = parse(text_of(p, false)?.as_bytes()).map_err(|_| Error::new("err.attrib.read"))?;
        req.raw(",\"identities\":");
        write_value(&mut req, &v);
    }
    for (key, path) in [("annot", &j.annot), ("hits", &j.hits)] {
        if let Some(p) = path {
            req.raw(",\"").raw(key).raw("\":").str(&text_of(p, false)?);
        }
    }
    if let Some(id) = j.decide {
        req.raw(",\"op\":\"decide\",\"id\":")
            .int(i64::from(id))
            .raw(",\"level\":")
            .str(&j.level);
        req.raw(",\"reason\":")
            .str(&j.reason)
            .raw(",\"date\":")
            .str(&j.date);
    } else if let Some(id) = j.clear {
        req.raw(",\"op\":\"clear\",\"id\":").int(i64::from(id));
    } else {
        req.raw(",\"op\":\"build\"");
    }
    req.raw("}");
    Ok(req.0)
}

/// The `attrib/1`, and the decisions of the file it was made with.
fn answer(j: &Job) -> Result<(String, String)> {
    let table = read(&j.table)?;
    let (samples, _) = samples_of(j.samples.as_deref(), &table)?;
    let path = decisions_path(j);
    let doc = text_of(&path, j.decisions.is_none())?;
    let text = core::attrib_json(
        &mut table.clone(),
        table.len() as u64,
        &samples,
        &request(j, &doc)?,
    )?;
    Ok((text, doc))
}

/// How many decisions the notices of an `attrib/1` name as set aside.
pub(crate) fn set_aside(answer: &str) -> usize {
    let v = parse(answer.as_bytes()).ok();
    let notices = v.as_ref().and_then(|v| v.get("notices"));
    let code = |n: &&Value| n.get("code").and_then(Value::str) == Some("decision.dropped");
    notices.map_or(0, |n| n.arr().iter().filter(code).count())
}

/// The text to keep: the decisions of the answer, and those of the file that its notices name. The evidence of a row changes also by a forgotten
/// `--identities`: what the user decided is not erased for that.
fn kept(answer: &str, held: &str) -> Result<String> {
    let now = decisions_of(answer)?;
    if set_aside(answer) == 0 {
        return Ok(now);
    }
    let v = parse(answer.as_bytes()).map_err(|_| Error::new("err.attrib.read"))?;
    let uids: Vec<&str> = v
        .get("notices")
        .map_or(&[][..], Value::arr)
        .iter()
        .filter_map(|n| n.get("row_uid").and_then(Value::str))
        .collect();
    let mut all = Decisions::parse(held)?;
    all.0.retain(|d| uids.contains(&d.row_uid.as_str()));
    all.0.extend(Decisions::parse(&now)?.0);
    Ok(all.to_json() + "\n")
}

/// The `decisions` text of an answer, the part kept in the run file.
pub(crate) fn decisions_of(answer: &str) -> Result<String> {
    let v = parse(answer.as_bytes()).map_err(|_| Error::new("err.attrib.read"))?;
    let mut o = Out::default();
    write_value(
        &mut o,
        v.get("decisions")
            .ok_or_else(|| Error::new("err.attrib.read"))?,
    );
    Ok(o.0 + "\n")
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let (text, held) = match answer(&j) {
        Ok(t) => t,
        Err(e) => return Outcome::fail_error(&e),
    };
    if (j.decide.is_some() || j.clear.is_some()) && !j.dry {
        let saved = match kept(&text, &held) {
            Ok(s) => s,
            Err(e) => return Outcome::fail_error(&e),
        };
        if let Err(e) = crate::emit::write_whole(&decisions_path(&j), saved.as_bytes()) {
            return Outcome::fail(&format!("cannot write the decisions: {e}"));
        }
    }
    let aside = set_aside(&text);
    let mut o = crate::emit(text + "\n", &j.out);
    if aside > 0 {
        o.stderr += &format!("note: {aside} decision(s) do not count now: the rows have another evidence than when they were decided (other names, level or MS2). They stay in the decisions file; the --identities of then bring them back\n");
    }
    o
}

#[cfg(test)]
#[path = "table_attrib_cmd_tests.rs"]
mod tests;
