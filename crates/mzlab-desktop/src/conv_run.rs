//! Runs one dataset of the conversion queue through `mzlab-cli file convert --json` and reads each sample's outcome from its `convert/1` report
//! (not from the exit code); keeps the cache of an unchanged dataset and says why a sample has no mzML.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde_json::Value;

use crate::conv_queue::Job;

/// What one dataset gave: the mzML files written and the cause of each sample that failed.
#[derive(Default)]
pub(crate) struct Converted {
    pub(crate) files: Vec<PathBuf>,
    /// (plan label, cause) of each sample the report lists as failed
    pub(crate) causes: Vec<(String, String)>,
}

/// What `mzlab-cli file convert --json` does with one dataset: the outcome of each sample is read from its `convert/1` report (the files written and
/// the cause of each failure), not from the exit code; the cache of the folder makes a second run free. No report (usage, missing input, a plan that is
/// not valid) means the whole dataset failed, with the first line of stderr.
fn convert(
    root: &Path,
    out: &Path,
    fresh: bool,
    stop: &Arc<AtomicBool>,
) -> std::result::Result<Converted, String> {
    let mut args = vec![
        root.to_string_lossy().into_owned(),
        "--out".into(),
        out.to_string_lossy().into_owned(),
        "--workers".into(),
        "1".into(),
        "--json".into(),
    ];
    // Only the queue owns this per-source cache. Older versions left no CLI ownership table.
    if fresh {
        args.push("--fresh".into());
    }
    let o = mzlab_cli::convert::run_stoppable(args, stop.clone());
    let report: Option<Value> = serde_json::from_slice(&o.stdout)
        .ok()
        .filter(|v: &Value| v["schema"] == "convert/1" && v["items"].is_array());
    let Some(report) = report else {
        let why: String = o
            .stderr
            .lines()
            .find(|l| !l.is_empty())
            .unwrap_or("conversion failed")
            .chars()
            .take(600)
            .collect();
        return Err(why);
    };
    let mut c = Converted::default();
    for it in report["items"].as_array().into_iter().flatten() {
        if let Some(f) = it["output"].as_str() {
            c.files.push(PathBuf::from(f));
        } else {
            let why = it["cause"].as_str().unwrap_or("conversion failed");
            let label = it["label"].as_str().unwrap_or_default().to_string();
            c.causes.push((label, why.chars().take(600).collect()));
        }
    }
    c.files.sort();
    Ok(c)
}

/// The marker in the output folder that says which bytes its mzML files come from.
fn marker(out: &Path) -> PathBuf {
    out.join(".stamp")
}

/// `convert` for a dataset whose output folder may hold files of other bytes: they are removed only when the dataset changed,
/// and only after every replacement succeeded. Keep the last good files on failure.
pub(crate) fn convert_fresh(
    root: &Path,
    out: &Path,
    stamp: Option<(u64, u64)>,
    stop: &Arc<AtomicBool>,
) -> std::result::Result<Converted, String> {
    let now = stamp.map(|(a, b)| format!("{a} {b}"));
    let same = now.is_some() && std::fs::read_to_string(marker(out)).ok() == now;
    if !same {
        let _ = std::fs::remove_file(marker(out));
    }
    if crate::conv_stamp::stamp(root) != stamp {
        let _ = std::fs::remove_file(marker(out));
        return Err("The file changed in the queue. Wait for the acquisition or copy to finish and try again.".into());
    }
    let done = convert(root, out, !same, stop)?;
    if !done.causes.is_empty() || done.files.is_empty() {
        let _ = std::fs::remove_file(marker(out));
        return Ok(done);
    }
    if crate::conv_stamp::stamp(root) != stamp {
        let _ = std::fs::remove_file(marker(out));
        return Err("The file changed during conversion. Wait for the acquisition or copy to finish and try again.".into());
    }
    if !same {
        // by name: the report resolves the folder (a link, `\\?\` on Windows), so its paths are not the text of `out` and none would be found
        let made: Vec<_> = done.files.iter().filter_map(|f| f.file_name()).collect();
        for e in std::fs::read_dir(out).into_iter().flatten().flatten() {
            let path = e.path();
            if path.extension().is_some_and(|x| x == "mzML")
                && !path.file_name().is_some_and(|n| made.contains(&n))
            {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    if let Some(now) = now {
        let _ = std::fs::write(marker(out), now);
    }
    Ok(done)
}

/// Why sample `id` has no mzML: the failed item of the report names its sample by plan label (`NAME@ID`, with a `K/` lead when names clash), so the
/// cause is looked up by id; a label with no id belongs to a dataset of one sample. Without a match every cause is shown.
pub(crate) fn cause_of(j: &Job, id: u32) -> String {
    let tail = format!("@{id}");
    let own = j.causes.iter().find(|(l, _)| l.ends_with(&tail));
    let lone = || j.causes.iter().find(|(l, _)| !l.contains('@'));
    match own.or_else(|| lone().filter(|_| j.names.len() == 1)) {
        Some((_, c)) => c.clone(),
        None if j.causes.is_empty() => "no mzML for this sample".into(),
        None => j
            .causes
            .iter()
            .map(|(_, c)| c.as_str())
            .collect::<Vec<_>>()
            .join("; "),
    }
}
