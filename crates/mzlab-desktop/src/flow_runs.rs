//! The runs of the Flow page kept side by side: `runs/<run>/` of the Flow folder has the output folder of `flow batch` (`out/`) and the card of the run
//! (`run.json`, the label of the user and when it was made). A start without a name writes the last batch, `batch/`, and leaves these as they are.
//! A step that another run has done is taken from its folder.

use std::path::{Path, PathBuf};

use mzlab_core::{Error, Result};
use serde_json::{json, Value};

use crate::rpc::io_error;

const RUNS: &str = "runs";
const LAST: &str = "batch";
const CARD: &str = "run.json";

/// The run a request names, empty for the last batch. The page has the same rule (`named` of `flow-web-batch.js`): one folder, the same on every disk.
pub(crate) fn named(p: &Value) -> Result<&str> {
    let run = p["run"].as_str().unwrap_or("");
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let fits = run.len() <= 64 && run.bytes().all(|b| plain(b) || b == b'-' || b == b'_');
    if run.is_empty() || fits && plain(run.as_bytes()[0]) {
        return Ok(run);
    }
    Err(Error::new("err.file.notAccepted").with("name", run))
}

/// The output folder of a run.
pub(crate) fn out(root: &Path, run: &str) -> PathBuf {
    match run {
        "" => root.join(LAST),
        _ => root.join(RUNS).join(run).join("out"),
    }
}

/// The output folders of the other runs, whose finished steps count.
pub(crate) fn others(root: &Path, run: &str) -> Vec<PathBuf> {
    let mut names = names(root);
    names.push(String::new());
    names.retain(|n| n != run);
    names.iter().map(|n| out(root, n)).collect()
}

fn names(root: &Path) -> Vec<String> {
    let dirs = std::fs::read_dir(root.join(RUNS)).into_iter().flatten();
    let mut all: Vec<String> = dirs
        .flatten()
        .filter(|d| d.path().is_dir())
        .filter_map(|d| d.file_name().into_string().ok())
        .filter(|n| named(&json!({ "run": n })).is_ok_and(|n| !n.is_empty()))
        .collect();
    all.sort();
    all
}

/// Writes the card of a run that starts and takes away the document of the one before: a run that does not end has none.
pub(crate) fn begin(root: &Path, run: &str, p: &Value) -> Result<()> {
    if run.is_empty() {
        return Ok(());
    }
    let to = out(root, run);
    std::fs::create_dir_all(&to).map_err(|e| io_error(&e))?;
    let _ = std::fs::remove_file(to.join("batch.json"));
    let word = |k: &str| p[k].as_str().unwrap_or("");
    let card = json!({ "label": word("label"), "made": word("made") });
    std::fs::write(to.with_file_name(CARD), card.to_string()).map_err(|e| io_error(&e))
}

/// The kept runs, `[{run, label, made, done}]`. A card that is damaged hides no result.
pub(crate) fn list(root: &Path) -> Value {
    let of = |run: String| {
        let to = out(root, &run);
        let card = std::fs::read(to.with_file_name(CARD)).unwrap_or_default();
        let card: Value = serde_json::from_slice(&card).unwrap_or_default();
        let word = |k: &str| card[k].as_str().unwrap_or("").to_string();
        json!({ "run": run, "label": word("label"), "made": word("made"), "done": to.join("batch.json").is_file() })
    };
    names(root).into_iter().map(of).collect()
}

/// Deletes a kept run; one that is not there is not an error. The files other runs share with it stay (each has its own link).
pub(crate) fn forget(root: &Path, run: &str) -> Result<()> {
    if run.is_empty() {
        return Err(Error::new("err.file.notAccepted").with("name", run));
    }
    match std::fs::remove_dir_all(root.join(RUNS).join(run)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_error(&e)),
        _ => Ok(()),
    }
}
