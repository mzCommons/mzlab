//! `mzlab-cli table tag`: free tags on the rows of a feature table (`tags/1`): add or remove a word on a row id, list, or take back the last edit. The tags sit in
//! a document beside the table, never in the `.mzfeat`; every edit is logged with its actor. The bytes are those of the browser (`table_tags` of `table`) and
//! of the app (`feat/table` `tags`): one engine, `mzlab_ops::run::table::core::tags_json`.

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_ops::run::table::core;

use super::table_row_cmd::{read, samples_of};
use super::Entry;
use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli table tag: free tags on the rows of a feature table (tags/1).

usage: mzlab-cli table tag TABLE.mzfeat [--id N] [--add WORD] [--remove WORD] [--undo] [--list] [--tags FILE] [--actor A] [--samples FILE.json] [--dry-run] [--json] [--out PATH]

Exactly one of --add, --remove, --undo, --list; --id goes with --add and --remove.

  TABLE.mzfeat  a feature table; the `id` of the first column of its CSV is --id. The table is read only to check the row and is never changed.
  --id N        the row (with --add or --remove); an id the table does not have is exit 5
  --add WORD    put a tag on the row (a word of 1 to 32 characters, no space, comma or quote: `check`, `IS`, `TP?`); a tag already there changes nothing
  --remove WORD take it off
  --undo        take back the last edit of the log
  --list        print the tags/1 document and change nothing
  --tags FILE   the tags/1 document (default: TABLE.tags.json beside the table; missing = no tags yet). It is rewritten after an edit, unless --dry-run
  --actor A     who edits: user (default; a chemist), agent (an AI agent: say so) or auto; it goes in the log of the document
  --samples F   a samples/1 document, as in `table slots` (default: proposed from the file names)
  --dry-run     print the document the edit would give and write nothing
  --json        accepted: the answer is always JSON (tags/1: {log, schema, tags}, keys sorted)
  --out PATH    write the document there instead of the file of --tags (the standard output without it and without an edit)

To filter or export by tag, put the document's `tags` in the view spec (`\"tags\": {...}`) and a rule {\"rule\":\"tag\",\"word\":\"check\",\"has\":true}; an export of a view with tags gets a last `tags` column.
Exit codes: 0 ok; 2 usage (no action, two actions, --id missing or without --add/--remove); 3 the word is not valid (err.tags.word), --tags is not a tags/1 (err.tags.read), the actor is unknown; 4 table, samples or --tags unreadable; 5 the id is not in the table; 6 the document cannot be written.";

/// The catalog entry (in `features::TABLE`, after `table slots`).
pub(super) const ENTRY: Entry = Entry::new(
    "table tag",
    "mzlab-cli table tag TABLE.mzfeat [--id N] [--add WORD] [--remove WORD] [--undo] [--list] [--dry-run]   tags on rows",
    run,
)
.schema("tags/1")
.exits(&[0, 2, 3, 4, 5, 6]);

enum Act {
    Add(String),
    Remove(String),
    Undo,
    List,
}

struct Job {
    table: std::path::PathBuf,
    act: Act,
    id: Option<u32>,
    tags: Option<std::path::PathBuf>,
    actor: String,
    samples: Option<std::path::PathBuf>,
    dry: bool,
    out: Option<std::path::PathBuf>,
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let Some(p) = extract::parse(
        args,
        &[
            "--id",
            "--add",
            "--remove",
            "--tags",
            "--actor",
            "--samples",
            "--out",
        ],
        &["--undo", "--list", "--dry-run"],
    )?
    else {
        return Ok(Err(HELP));
    };
    let table = match p.pos.as_slice() {
        [t] => std::path::PathBuf::from(t),
        [] => return Err("table tag needs a table".into()),
        _ => return Err("table tag takes one table".into()),
    };
    let acts: Vec<Act> = [
        p.get("--add").map(|w| Act::Add(w.to_string())),
        p.get("--remove").map(|w| Act::Remove(w.to_string())),
        p.flag("--undo").then_some(Act::Undo),
        p.flag("--list").then_some(Act::List),
    ]
    .into_iter()
    .flatten()
    .collect();
    let [act] = <[Act; 1]>::try_from(acts)
        .map_err(|_| "table tag needs exactly one of --add, --remove, --undo, --list")?;
    let id = p
        .get("--id")
        .map(|v| {
            v.parse::<u32>()
                .map_err(|_| "--id needs a row id (a whole number)")
        })
        .transpose()?;
    if matches!(act, Act::Add(_) | Act::Remove(_)) && id.is_none() {
        return Err("--add and --remove need --id".into());
    }
    if id.is_some() && !matches!(act, Act::Add(_) | Act::Remove(_)) {
        return Err("--id goes with --add or --remove".into());
    }
    Ok(Ok(Job {
        table,
        act,
        id,
        tags: p.get("--tags").map(Into::into),
        actor: p.get("--actor").unwrap_or("user").to_string(),
        samples: p.get("--samples").map(Into::into),
        dry: p.flag("--dry-run"),
        out: p.out(),
    }))
}

/// The tags document file: `--tags`, else `TABLE.tags.json` beside the table.
fn tags_path(j: &Job) -> std::path::PathBuf {
    j.tags
        .clone()
        .unwrap_or_else(|| j.table.with_extension("tags.json"))
}

fn answer(j: &Job) -> Result<String> {
    let table = read(&j.table)?;
    let (samples, _) = samples_of(j.samples.as_deref(), &table)?;
    let path = tags_path(j);
    let doc = match std::fs::read(&path) {
        Ok(b) => String::from_utf8(b)
            .map_err(|_| Error::new("err.cli.file").with("path", path.display().to_string()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && j.tags.is_none() => String::new(),
        Err(e) => return Err(crate::error_text::file_error(path.display(), &e)),
    };
    let mut req = Out::default();
    req.raw("{\"actor\":")
        .str(&j.actor)
        .raw(",\"doc\":")
        .str(&doc);
    match &j.act {
        Act::Add(w) | Act::Remove(w) => {
            let op = if matches!(j.act, Act::Add(_)) {
                "add"
            } else {
                "remove"
            };
            req.raw(",\"id\":")
                .int(i64::from(j.id.unwrap_or(0)))
                .raw(",\"op\":")
                .str(op)
                .raw(",\"word\":")
                .str(w);
        }
        Act::Undo => {
            req.raw(",\"op\":\"undo\"");
        }
        Act::List => {
            req.raw(",\"op\":\"list\"");
        }
    }
    req.raw("}");
    core::tags_json(&mut table.clone(), table.len() as u64, &samples, &req.0)
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let text = match answer(&j) {
        Ok(t) => t + "\n",
        Err(e) => return Outcome::fail_error(&e),
    };
    // an edit rewrites the document (or goes to --out); a list, or a dry run, only prints it
    if matches!(j.act, Act::List) || (j.dry && j.out.is_none()) {
        return crate::emit(text, &None);
    }
    if j.dry {
        return crate::emit(text, &j.out);
    }
    crate::emit(text, &Some(j.out.clone().unwrap_or_else(|| tags_path(&j))))
}

#[cfg(test)]
#[path = "table_tag_cmd_tests.rs"]
mod tests;
