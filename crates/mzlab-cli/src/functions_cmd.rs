//! `mzlab-cli file functions FILE [--sample ID] [--json] [--out PATH]`: the functions of a Waters file that can be a lock mass and how each is read, as `functions/1`
//! (`mzlab_core::functions`, the bytes the site and the app give). With the global `--function` the reading asked is beside the automatic one.

use std::path::{Path, PathBuf};

use mzlab_core::error::Result;
use mzlab_core::functions;

use crate::items_cmd::{io, sample_id};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli file functions: how each function of a Waters file is read, as scans of the sample (MS1 or MS2) or as the lock mass (the reference scans), as JSON (functions/1).

usage: mzlab-cli file functions FILE [--sample ID] [--json] [--out PATH] [--function N=ms2]

  FILE        an mzML of a Waters file, or any single file the app reads
  --sample ID the sample of a file with several, by its id from `sample list`; default the first
  --function  N=lock, or N=ms1 or N=ms2 by the level of its scans: the reading you want for function N, for this and every other command that reads the scans (flow auto writes it in the plan)
  --json      accepted for scripts: the output is always JSON
  --out PATH  write there instead of the standard output

functions[]: function (its number), scans, level (1 or 2), auto (the automatic reading: ms1, ms2 or lock), read (the one in use), by_user (true when --function changed it).
The main survey (the MS1 function with the most scans) is not listed; a file with no function to correct gives an empty list.
exit codes: 0 ok, 2 usage, 4 file unreadable, 5 a sample id or a function the file does not have, 6 --out not writable";

fn document(file: &Path, id: Option<u32>, tmp: &Path) -> Result<String> {
    let name = file
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let label = id.map_or(String::new(), |i| format!("{name}@{i}"));
    if let Some(i) = id {
        crate::sample_select::resolve(file, &[i])?;
    }
    let idx = tmp.join("0.mzidx");
    let budget = mzlab_core::budget_auto::native_index_budget();
    crate::flow_pace::build_index_of(file, &label, &idx, budget)?;
    let ix = crate::open(&idx)?;
    Ok(functions::list_json(&functions::list(&ix.scans, &ix.run)))
}

pub fn run(args: Vec<String>) -> Outcome {
    let (mut file, mut out, mut id) = (None, None, None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Outcome::ok(format!("{HELP}\n").into_bytes()),
            "--json" => {}
            "--sample" => match sample_id(it.next()) {
                Ok(i) => id = Some(i),
                Err(e) => return Outcome::fail(&e),
            },
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Outcome::fail("--out needs a path"),
            },
            o if o.starts_with('-') => return Outcome::fail(&format!("unknown option {o}")),
            _ if file.is_none() => file = Some(PathBuf::from(a)),
            _ => return Outcome::fail("file functions takes one file"),
        }
    }
    let Some(file) = file else {
        return Outcome::fail("file functions needs a file");
    };
    if id.is_some() && crate::extract::is_mzml(&file) {
        return Outcome::fail("--sample is for a file of several samples, an mzML holds one");
    }
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("mzlab-cli-{}-functions{k}", std::process::id()));
    let r = std::fs::create_dir_all(&tmp)
        .map_err(io)
        .and_then(|_| document(&file, id, &tmp));
    let _ = std::fs::remove_dir_all(&tmp);
    match r {
        Ok(t) => crate::emit(t + "\n", &out),
        Err(e) => crate::sample_select::fail(&e),
    }
}

#[cfg(test)]
#[path = "functions_cmd_tests.rs"]
mod tests;
