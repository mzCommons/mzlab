//! `mzlab-cli campaign decide`: the Banco 2b save from the command line. One decision (the JSON of the Banco, with `actor`) is checked with the Banco rules,
//! added to the campaign's `feature_decisions.csv` and the file is written in the folder: the bytes of the site (`decision_to`) and of the app
//! (`feat/attributio/review` `decision`), one engine, `mzlab_feat::attributio::review::save`.

use std::path::{Component, Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::json::Out;
use mzlab_feat::attributio::error::{CampaignError, Kind};
use mzlab_feat::attributio::io::{Entry, Io};
use mzlab_feat::attributio::readers::feature_decisions::ERR_USER_DECISION;
use mzlab_feat::attributio::review::save::{decision_text, Saved};

use crate::extract;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli campaign decide: save one decision of the Banco 2b in the campaign's feature_decisions.csv (decision-saved/1).

usage: mzlab-cli campaign decide FOLDER --decision JSON|FILE|- [--dry-run] [--json]

  FOLDER        a campaign folder (campaign.toml); the decisions file is the one it declares under [curation] feature_decisions
  --decision    the decision as JSON (inline when it starts with `{`, else a file, - for standard input):
                {pol, id, level, name, group, justification, decided_by, decided_on, rt_check, actor, checklist, evidence, plan_sha256, engine_version}
                actor: user (default), auto or agent
  --dry-run     check and merge, write nothing (written: false)
  --json        accepted: the answer is always JSON

The file is a history: a row of the same feature, day and reviewer is replaced, an identical decision is unchanged, any other is added. Only the user
changes a user decision: an agent or auto decision on a feature whose last row is the user's is refused and nothing is written.
Exit codes: 0 ok; 1 refused (err.flow.review.user_decision); 2 usage or a decision the Banco rules refuse (error.attributio); 4 folder, campaign.toml or
decision file missing (err.cli.file); 5 the feature is not in the table (error.rowNotFound); 6 the file cannot be written or lies outside the folder (err.cli.out).";

struct Job {
    folder: PathBuf,
    decision: String,
    dry: bool,
}

fn job(args: Vec<String>) -> std::result::Result<std::result::Result<Job, &'static str>, String> {
    let Some(p) = extract::parse(args, &["--decision"], &["--dry-run"])? else {
        return Ok(Err(HELP));
    };
    let folder = match p.pos.as_slice() {
        [f] => PathBuf::from(f),
        [] => return Err("campaign decide needs a campaign folder".into()),
        _ => return Err("campaign decide takes one folder".into()),
    };
    let d = p
        .get("--decision")
        .ok_or("campaign decide needs --decision")?;
    let decision = if d.trim_start().starts_with('{') {
        d.to_string()
    } else {
        let bytes =
            crate::argv::read_input(d).map_err(|e| format!("err.cli.file path={d}: {e}"))?;
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok(Ok(Job {
        folder,
        decision,
        dry: p.flag("--dry-run"),
    }))
}

/// A path of the engine on disk: relative to the folder (an absolute path is read as it is).
fn on_disk(folder: &Path, rel: &str) -> PathBuf {
    if Path::new(rel).is_absolute() {
        PathBuf::from(rel)
    } else {
        folder.join(rel)
    }
}

fn listing(folder: &Path, dir: &str) -> Vec<Entry> {
    let at = on_disk(folder, dir);
    let mut out: Vec<Entry> = std::fs::read_dir(&at)
        .into_iter()
        .filter(|_| crate::fence::allowed(&at))
        .flatten()
        .flatten()
        .map(|e| Entry {
            name: e.file_name().to_string_lossy().into_owned(),
            is_dir: e.file_type().is_ok_and(|t| t.is_dir()),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// The engine error as the CLI's: refused is data, a missing feature a selector, a missing file an input, any other a decision the rules refuse.
fn cli_error(e: &CampaignError) -> Error {
    let m = e.msg.clone();
    if m.starts_with(ERR_USER_DECISION) {
        Error::new(ERR_USER_DECISION).with("detail", m)
    } else if let Some(id) = m
        .strip_prefix("feature ")
        .and_then(|r| r.strip_suffix(" is not in the table"))
    {
        Error::new("error.rowNotFound").with("id", id.to_string())
    } else if e.kind == Kind::FileNotFound {
        Error::new("err.cli.file").with("path", m)
    } else {
        Error::new("error.attributio").with("detail", m)
    }
}

/// The decisions file inside the folder (plain names, a `.csv`), the rule of the app's `write_in`.
fn inside(folder: &Path, rel: &str) -> Option<PathBuf> {
    let p = Path::new(rel);
    let plain = p.components().all(|c| {
        matches!(c, Component::Normal(n) if n.to_str().is_some_and(|n| !n.starts_with('.') && !n.contains(':')))
    });
    let csv = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
    (plain && csv).then(|| folder.join(p))
}

fn summary(s: &Saved, written: bool) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"decision-saved/1\",\"path\":")
        .str(&s.path);
    o.raw(",\"added\":").int(s.added as i64);
    o.raw(",\"replaced\":").int(s.replaced as i64);
    o.raw(",\"unchanged\":").int(s.unchanged as i64);
    o.raw(",\"written\":")
        .raw(if written { "true" } else { "false" });
    o.raw("}\n");
    o.0
}

fn answer(j: &Job) -> mzlab_core::error::Result<String> {
    if !j.folder.join("campaign.toml").is_file() {
        let toml = j.folder.join("campaign.toml");
        return Err(Error::new("err.cli.file").with("path", toml.display().to_string()));
    }
    let read = |p: &str| {
        let at = on_disk(&j.folder, p);
        crate::fence::allowed(&at)
            .then(|| std::fs::read(&at).ok())
            .flatten()
    };
    let list = |d: &str| listing(&j.folder, d);
    let io = Io::new(&read, &list);
    let root = j
        .folder
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let s = decision_text(&io, &root, &j.decision).map_err(|e| cli_error(&e))?;
    let write = !j.dry && s.unchanged == 0;
    if write {
        let to = inside(&j.folder, &s.path).ok_or_else(|| {
            Error::new("err.cli.out")
                .with("path", &s.path)
                .with("detail", "outside the campaign folder")
        })?;
        if let Some(dir) = to.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        crate::emit::write_whole(&to, s.text.as_bytes()).map_err(|e| {
            Error::new("err.cli.out")
                .with("path", to.display())
                .with("detail", e)
        })?;
    }
    Ok(summary(&s, write))
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Ok(j)) => j,
        Ok(Err(h)) => return Outcome::ok(format!("{h}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&j) {
        Ok(t) => Outcome::ok(t.into_bytes()),
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "campaign_decide_cmd_tests.rs"]
mod tests;
