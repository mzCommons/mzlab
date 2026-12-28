//! Agilent MassHunter batch folders: BatchLog.csv orders runs already found in the same .b folder.
//! A name in the log is never used to open a path. Other items keep their places.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use mzlab_core::{csv_out::csv_cells, csv_safe::records};

const MAX_LOG: u64 = 2 * 1024 * 1024;

fn is_log(path: &Path) -> bool {
    if !path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("BatchLog.csv"))
    {
        return false;
    }
    let Some(dir) = path.parent() else {
        return false;
    };
    // An explicit "." may itself be a batch. Resolve the directory only, never the log.
    std::path::absolute(dir)
        .is_ok_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("b")))
}

/// The first occurrence of each run basename, preserving case. Only read the actual log found by the caller.
pub fn logged_runs(log_path: &Path) -> Vec<String> {
    if !is_log(log_path) {
        return Vec::new();
    }
    let Ok(meta) = log_path.symlink_metadata() else {
        return Vec::new();
    };
    if !meta.is_file() || meta.len() > MAX_LOG {
        return Vec::new();
    }
    let mut text = String::new();
    let read = fs::File::open(log_path).and_then(|f| f.take(MAX_LOG + 1).read_to_string(&mut text));
    if !matches!(read, Ok(n) if n as u64 <= MAX_LOG) {
        return Vec::new();
    }
    let mut rows = records(text.trim_start_matches('\u{feff}')).map(|(_, line)| csv_cells(line));
    let Some(column) = rows.find_map(|row| {
        row.iter()
            .position(|s| s.trim().eq_ignore_ascii_case("File Name"))
    }) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    rows.filter_map(|row| {
        let name = row.get(column)?.trim().rsplit(['/', '\\']).next()?.trim();
        let key = name.to_lowercase();
        (key.len() > 2 && key.ends_with(".d") && seen.insert(key)).then(|| name.to_owned())
    })
    .collect()
}

/// Sort only the slots of sibling .d runs. Stable sorting keeps unlisted runs in their original order.
fn reorder<T: Clone>(items: &mut [T], log: &Path, run_name: impl Fn(&T) -> Option<&str>) {
    let ranks: HashMap<_, _> = logged_runs(log)
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n.to_lowercase(), i))
        .collect();
    if ranks.is_empty() {
        return;
    }
    let mut slots = Vec::new();
    let mut runs = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if let Some(name) = run_name(item) {
            slots.push(i);
            runs.push((
                ranks
                    .get(&name.to_lowercase())
                    .copied()
                    .unwrap_or(usize::MAX),
                item.clone(),
            ));
        }
    }
    runs.sort_by_key(|(rank, _)| *rank);
    for (i, (_, run)) in slots.into_iter().zip(runs) {
        items[i] = run;
    }
}

pub(super) fn listing(dir: &str, log: &Path, items: &mut [super::Item]) {
    reorder(items, log, |i| {
        (i.dir == dir && i.bundle == Some("d") && i.name.to_ascii_lowercase().ends_with(".d"))
            .then_some(i.name.as_str())
    });
}

pub(crate) fn conversion(entries: &mut [PathBuf]) {
    if let Some(log) = entries.iter().find(|p| is_log(p)).cloned() {
        reorder(entries, &log, |p| {
            if p.extension()?.eq_ignore_ascii_case("d") && crate::flow_set::is_set_folder(p) {
                p.file_name()?.to_str()
            } else {
                None
            }
        });
    }
}
