//! `mzlab-cli search commands TEXT --items FILE|- [--recent ID,...] [--out PATH]`: which commands of a list a typed text finds
//! (`cmd-fuzzy/1`, `mzlab_core::cmdfuzzy::route`), byte for byte what the search box of the site and of the app gets for the same request.

use std::path::PathBuf;

use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb::{text, write, Obj};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli search commands: the commands of a list that a typed text finds, as the search box of the pages orders them (cmd-fuzzy/1).

usage: mzlab-cli search commands TEXT --items FILE|- [--recent ID,...] [--out PATH]

  TEXT            the typed words; every word must find the command: a piece of a name, its letters in order, or one with a typo
  --items FILE    the commands, a JSON array of {id, name, label?, kw?, group?} (or {\"items\": [...]}): name, short label, keywords and the number
                  of the group, which orders equal hits; - reads the standard input
  --recent ID,... the commands used last, newest first: each gets a few more points
  --out PATH      write there instead of the standard output

The answer is {schema \"cmd-fuzzy/1\", q, n, hits: [{id, class, rank, score}]}, best first. Exit 0 with an answer (hits may be empty), 2 for a
wrong use, 4 for a FILE that is missing. For the commands of this program use `mzlab-cli commands --find TEXT`.";

/// The list of `--items`: an array, or an object holding one under `items`.
fn items(path: &str) -> Result<Value, String> {
    let t = crate::emit::text_in(path)?;
    let v = parse(t.as_bytes()).map_err(|_| format!("--items {path}: not JSON"))?;
    let list = match &v {
        Value::Arr(_) => Some(&v),
        _ => v.get("items").filter(|i| matches!(i, Value::Arr(_))),
    };
    list.cloned()
        .ok_or_else(|| format!("--items {path}: not a JSON array of commands"))
}

/// The request of the arguments and the `--out` path; `Ok(None)` = help.
pub(crate) fn request(args: Vec<String>) -> Result<Option<(String, Option<PathBuf>)>, String> {
    let (mut pos, mut out, mut list, mut recent) = (Vec::new(), None, None, None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut next = |what: &str| it.next().ok_or(format!("{a} needs {what}"));
        match a.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => {}
            "--items" => list = Some(next("a path")?),
            "--recent" => recent = Some(next("a list of ids")?),
            "--out" => out = Some(PathBuf::from(next("a path")?)),
            f if f.starts_with("--") => return Err(format!("unknown option {f}")),
            _ => pos.push(a),
        }
    }
    if pos.is_empty() {
        return Err("search commands needs a TEXT".into());
    }
    let list = list.ok_or("search commands needs --items FILE")?;
    let mut o = Obj::new()
        .put("q", text(&pos.join(" ")))
        .put("items", items(&list)?);
    if let Some(r) = recent {
        let ids = r.split(',').map(str::trim).filter(|i| !i.is_empty());
        o.set("recent", Value::Arr(ids.map(text).collect()));
    }
    Ok(Some((write(&o.done()), out)))
}

pub fn run(args: Vec<String>) -> Outcome {
    let (req, out) = match request(args) {
        Ok(Some(r)) => r,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(m) => return Outcome::fail(&m),
    };
    match mzlab_core::cmdfuzzy::route(&req) {
        Ok(j) => crate::emit(format!("{j}\n"), &out),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "search_commands_cmd_tests.rs"]
mod tests;
