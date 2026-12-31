//! `mzlab-cli file convert`: which datasets the inputs name. A folder is walked (never the `--out` folder and its cache); an mzML met
//! inside a folder is left aside with a reason, never converted. Split from `convert.rs` for the size limit.

use std::path::{Path, PathBuf};

use crate::flow_set::is_set_folder;

/// Why an mzML met inside a folder is not converted (an mzML named as an input is refused with exit 4 instead).
pub(crate) const MZML_REASON: &str = "already an mzML: nothing to convert";

fn lower(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().to_lowercase())
}

/// Is the file `p` one a reader of the registry takes (a `.wiff.scan` comes with its `.wiff`, an `.ibd` with its `.imzML`, the `.raw` of an Axima with its `.run`)?
fn wanted(p: &Path, known: &[&str]) -> bool {
    let n = lower(p);
    mzlab_lettori::pair::half_of(&n).is_none_or(|h| h.leads())
        && known.iter().any(|e| n.ends_with(e))
        && !mzlab_lettori::pair::is_part_in_dir(p)
}

/// The datasets in the folder `dir` in name order except for logged Agilent runs (hidden names skipped, as `file list` does), and the mzML files left aside in `left`; the folder `skip` (the output) is not looked into.
/// A link to a folder is followed; each real folder is looked into once, so links that go round end.
pub(crate) fn scan(
    dir: &Path,
    skip: &Path,
    known: &[&str],
    found: (&mut Vec<PathBuf>, &mut Vec<PathBuf>),
) -> Result<(), String> {
    walk(dir, skip, known, found, &mut Default::default())
}

fn walk(
    dir: &Path,
    skip: &Path,
    known: &[&str],
    (out, left): (&mut Vec<PathBuf>, &mut Vec<PathBuf>),
    seen: &mut std::collections::BTreeSet<PathBuf>,
) -> Result<(), String> {
    if dir.canonicalize().is_ok_and(|real| !seen.insert(real)) {
        return Ok(());
    }
    let list = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut entries: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    entries.sort();
    crate::folder_cmd::batch_order::conversion(&mut entries);
    for p in entries {
        if crate::folder_cmd::hidden(&lower(&p)) || p.canonicalize().is_ok_and(|c| c == skip) {
            continue;
        }
        // only when the reader list leaves mzML out (`file convert`; `quant targets` takes mzML as input)
        let aside = !known.iter().any(|e| e.eq_ignore_ascii_case(".mzml"));
        if aside && p.is_file() && lower(&p).ends_with(".mzml") {
            left.push(p);
        } else if is_set_folder(&p) || (p.is_file() && wanted(&p, known)) {
            out.push(p);
        } else if p.is_dir() {
            walk(&p, skip, known, (out, left), seen)?;
        }
    }
    Ok(())
}

/// The datasets the inputs name (`repick`: `--peaks` was given), each once (files and maker's folders as given, other folders looked through), and the mzML files left aside.
pub(crate) fn gather(
    inputs: &[PathBuf],
    skip: &Path,
    repick: bool,
) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let mut known = mzlab_lettori::found_in_folders();
    // with `--peaks` an mzML of a folder is read again to re-pick its peaks, so it stays a dataset
    if !repick {
        known.retain(|e| !e.eq_ignore_ascii_case(".mzml"));
    }
    let (mut out, mut left) = (Vec::new(), Vec::new());
    for p in inputs {
        if !p.exists() {
            return Err(format!("{}: no such file or folder", p.display()));
        }
        if p.is_dir() && !is_set_folder(p) {
            let mut found = Vec::new();
            scan(p, skip, &known, (&mut found, &mut left))?;
            // a plain mzML has no reader to read it again, even to re-pick its peaks
            let (plain, rest): (Vec<_>, Vec<_>) = found
                .into_iter()
                .partition(|p| lower(p).ends_with(".mzml") && !has_reader(p));
            left.extend(plain);
            out.extend(rest);
        } else {
            out.push(p.clone());
        }
    }
    let mut seen = Vec::new();
    out.retain(|p| {
        let c = p.canonicalize().unwrap_or_else(|_| p.clone());
        !seen.contains(&c) && {
            seen.push(c);
            true
        }
    });
    if out.is_empty() && left.is_empty() {
        return Err(match inputs.iter().find_map(|p| zip_under(p, 0)) {
            Some(z) => format!(
                "nothing to convert in the inputs; {} is an archive: unpack it first with `mzlab-cli file unzip`",
                z.display()
            ),
            None => "nothing to convert in the inputs".into(),
        });
    }
    left.sort();
    left.dedup();
    Ok((out, left))
}

/// Whether a reader takes the file `p` (of the mzML, only a numpress or zstd one, or one of SRM scans alone).
fn has_reader(p: &Path) -> bool {
    crate::flow_set::file_set(p).map_or(true, |mut fs| {
        let takes = |e: &&mzlab_core::readers::ReaderEntry| {
            (e.riconosci)(&mut fs) != mzlab_core::readers::Fiducia::No
        };
        mzlab_lettori::registry().iter().any(takes)
    })
}

/// The first `.zip` in the folder `dir`, a few folders deep.
fn zip_under(dir: &Path, depth: usize) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    found.sort();
    let zip = found
        .iter()
        .find(|p| p.is_file() && lower(p).ends_with(".zip"));
    zip.cloned().or_else(|| {
        let deeper = found.iter().filter(|p| depth < 4 && p.is_dir());
        deeper.into_iter().find_map(|p| zip_under(p, depth + 1))
    })
}

/// One `note:` line per mzML left aside, for the stderr of the run (the dry run says the same).
pub(crate) fn notes(left: &[PathBuf]) -> String {
    left.iter()
        .map(|p| format!("note: {}: {MZML_REASON}\n", p.display()))
        .collect()
}

#[cfg(test)]
#[path = "convert_mzml_tests.rs"]
mod mzml_tests;

/// The run when the folders held only mzML files: every one left aside, nothing to run (report and notes as in a full run).
pub(crate) fn only_left(
    left: &[PathBuf],
    out: &Path,
    (report, json, dry): (Option<&Path>, bool, bool),
) -> crate::Outcome {
    use crate::convert_report::{summary, write_report, Item};
    let items: Vec<Item> = left
        .iter()
        .map(|p| Item::Left {
            input: p.display().to_string(),
            reason: MZML_REASON.into(),
        })
        .collect();
    let o = if dry {
        crate::convert_dry::outcome(&[], left, out, json)
    } else if let Some(o) = write_report(report, &items, out) {
        o
    } else {
        summary(&items, out, json)
    };
    crate::convert_entries::lead(&notes(left), o)
}

/// The mzML files left aside as items after the converted ones.
pub(crate) fn append_left(items: &mut Vec<crate::convert_report::Item>, left: &[PathBuf]) {
    items.extend(left.iter().map(|p| crate::convert_report::Item::Left {
        input: p.display().to_string(),
        reason: MZML_REASON.into(),
    }));
}
