//! `mzlab-cli file convert --dry-run`: what would be converted (input, output, reader, bytes) without writing anything, and the refusal of an mzML named
//! as an input. Split from `convert.rs` for the size limit.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::convert_entries::Entry;
use crate::convert_report::{Info, Item};
use crate::Outcome;

/// `err.file.alreadyMzml` (exit 4) for the first input that is an mzML file.
pub(crate) fn refuse_mzml(inputs: &[PathBuf]) -> Option<Outcome> {
    let e = inputs
        .iter()
        .find_map(|p| crate::sample_select::refuse_mzml(p).err())?;
    Some(
        Outcome::fail_error(&e)
            .with_hint("an mzML is read as it is; `mzlab-cli file validate` checks it"),
    )
}

/// The failure (exit 4, the hint names `file unzip`) for the first input that is a `.zip`: `err.file.notAccepted`, or `err.file.renamed` for one under the name of a run.
pub(crate) fn refuse_zip(inputs: &[PathBuf]) -> Option<Outcome> {
    let e = inputs.iter().filter(|p| p.is_file()).find_map(|p| {
        let name = p.file_name()?.to_string_lossy();
        if p.extension()?.eq_ignore_ascii_case("zip") {
            return Some(mzlab_core::Error::new("err.file.notAccepted").with("name", p.display()));
        }
        let start = || {
            let mut b = Vec::new();
            let _ = File::open(p).and_then(|f| f.take(4).read_to_end(&mut b));
            b
        };
        mzlab_core::zipread::named_as_run(&name, start).then(|| {
            mzlab_core::Error::new("err.file.renamed")
                .with("name", &name)
                .with("kind", "zip")
        })
    })?;
    Some(Outcome::fail_error(&e))
}

/// The usage failure of an `--out` that names an mzML file: it would become a folder of that name with the mzML inside. A folder that is there stays usable.
pub(crate) fn refuse_file_out(out: &Path) -> Option<Outcome> {
    let mzml = out
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("mzml"));
    if !mzml || out.is_dir() {
        return None;
    }
    let parent = match out.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.display().to_string(),
        _ => ".".to_string(),
    };
    Some(crate::convert_report::fail(
        2,
        &format!("--out is a folder, and {} names a file", out.display()),
        &format!("--out {parent} writes the mzML there, called after its input"),
    ))
}

/// What every item says of its sample, and (second) the error that opening the dataset gives: the real run fails the same file with the same cause.
pub(crate) fn infos(list: &[Entry]) -> Vec<(Info, Option<String>)> {
    let mut seen: HashMap<PathBuf, (Option<&'static str>, u64, Option<String>)> = HashMap::new();
    list.iter()
        .map(|e| {
            let (reader, input_bytes, cause) = if e.reader.is_some() {
                (e.reader, e.input_bytes, None)
            } else {
                seen.entry(e.input.clone())
                    .or_insert_with(|| {
                        let fs = match crate::flow_set::file_set(&e.input) {
                            Ok(fs) => fs,
                            Err(err) => return (None, 0, Some(err.to_string())),
                        };
                        let bytes = fs.members.iter().map(|m| m.dim).sum();
                        match mzlab_lettori::open_listing(
                            fs,
                            &mzlab_core::readers::Limits::desktop(),
                        ) {
                            Ok(l) => (Some(l.format().id()), bytes, None),
                            Err(err) => (None, bytes, Some(err.to_string())),
                        }
                    })
                    .clone()
            };
            let sample_id = e.label.rsplit_once('@').and_then(|(_, id)| id.parse().ok());
            let info = Info {
                label: e.label.clone(),
                sample_id,
                reader,
                input_bytes,
                empty: e.empty,
            };
            (info, cause)
        })
        .collect()
}

/// The dry run as an outcome: the `convert/1` document or one line per mzML on stdout, the count on stderr; exit 1 (the real run's) when a file will fail.
pub(crate) fn outcome(list: &[Entry], left: &[PathBuf], out: &Path, json: bool) -> Outcome {
    let mut items: Vec<Item> = list
        .iter()
        .zip(infos(list))
        .map(|(e, (info, cause))| {
            let input = e.input.display().to_string();
            match cause {
                Some(cause) => Item::Failed {
                    input,
                    info: Box::new(info),
                    cause,
                },
                None => Item::Planned {
                    input,
                    output: out.join(&e.out).display().to_string(),
                    info: Box::new(info),
                    rename: e.note.clone(),
                },
            }
        })
        .collect();
    let failed = items
        .iter()
        .filter(|i| matches!(i, Item::Failed { .. }))
        .count();
    let planned = items.len() - failed;
    crate::convert_scan::append_left(&mut items, left);
    let stdout = if json {
        crate::convert_report::report(&items, out, true)
    } else {
        dry_text(&items)
    };
    let aside = if left.is_empty() {
        String::new()
    } else {
        format!("; {} mzML left aside", left.len())
    };
    let mut stderr = String::new();
    for i in &items {
        if let Item::Failed { input, cause, .. } = i {
            stderr += &format!("error: {input}: {}\n", crate::error_text::human(cause));
        }
    }
    let to = out.display();
    if failed == 0 {
        stderr += &format!("dry run: {planned} mzML would be written to {to}{aside}\n");
        return Outcome {
            code: 0,
            stdout: stdout.into_bytes(),
            stderr,
            error: None,
        };
    }
    let total = list.len();
    let message = format!("{failed} of {total} would fail ({planned} would be written)");
    stderr += &format!("dry run: {message}; outputs in {to}{aside}\nhint: {HINT}\n");
    Outcome {
        code: 1,
        stdout: stdout.into_bytes(),
        stderr,
        error: Some(crate::convert_report::failure(
            &[failed, total, planned, 0],
            message,
            HINT,
        )),
    }
}

/// The hint of a dry run that predicts failures.
const HINT: &str =
    "the files named above fail the same way in a real run; the others would be written";

/// The text of `--dry-run` without `--json`: one line per file, `INPUT -> OUTPUT (reader, N bytes)`, `INPUT -> fails (CAUSE)` or `INPUT -> left aside (REASON)`.
fn dry_text(items: &[Item]) -> String {
    items
        .iter()
        .map(|i| match i {
            Item::Planned {
                input,
                output,
                info,
                ..
            } => format!(
                "{input} -> {output} ({}, {} bytes)\n",
                info.reader.unwrap_or("no reader"),
                info.input_bytes
            ),
            Item::Failed { input, cause, .. } => {
                format!("{input} -> fails ({})\n", crate::error_text::human(cause))
            }
            Item::Left { input, reason } => format!("{input} -> left aside ({reason})\n"),
            Item::Done { .. } => String::new(),
        })
        .collect()
}

#[cfg(test)]
#[path = "convert_dry_tests.rs"]
mod tests;
