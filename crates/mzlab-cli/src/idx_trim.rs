//! The size cap of the index cache: after a new entry is kept, the least recently used go until the rest fit. Only files named as this program names
//! them (`SHA256-LABELHASH[-measured]-fN-eVERSION.mzidx`, its `.sum` and `.partial`) are ever removed; anything else in the folder stays.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Most GiB the entries of a cache may hold, the cap of the desktop app for its own indexes; `MZLAB_CACHE_MAX_GB` changes it (0: no cap).
const DEFAULT_GB: u64 = 4;
const VAR: &str = "MZLAB_CACHE_MAX_GB";

/// The cap in bytes, `None` for none; an error is a value of `MZLAB_CACHE_MAX_GB` that is not a whole number.
pub(super) fn cap() -> Result<Option<u64>, String> {
    cap_of(std::env::var_os(VAR).map(|v| v.to_string_lossy().into_owned()))
}

fn cap_of(said: Option<String>) -> Result<Option<u64>, String> {
    let gb = match said.as_deref().map(str::trim) {
        None | Some("") => DEFAULT_GB,
        Some(v) => v
            .parse()
            .map_err(|_| format!("{VAR}: a whole number of GB, 0 for no limit (not {v})"))?,
    };
    Ok((gb > 0).then(|| gb.saturating_mul(1 << 30)))
}

fn is_entry(name: &str) -> bool {
    let hex = |s: &[u8]| s.iter().all(u8::is_ascii_hexdigit);
    let Some(stem) = name.strip_suffix(".mzidx") else {
        return false;
    };
    let b = stem.as_bytes();
    if b.len() < 77 || !hex(&b[..64]) || b[64] != b'-' || !hex(&b[65..77]) {
        return false;
    }
    let rest = &stem[77..];
    let rest = rest.strip_prefix("-measured").unwrap_or(rest);
    rest.strip_prefix("-f")
        .and_then(|r| r.split_once("-e"))
        .is_some_and(|(format, engine)| {
            !format.is_empty() && format.bytes().all(|c| c.is_ascii_digit()) && !engine.is_empty()
        })
}

/// The last use of `entry` is now: a reused entry is the last one to go.
pub(super) fn touch(entry: &Path) {
    if let Ok(f) = std::fs::File::options().write(true).open(entry) {
        let _ = f.set_modified(SystemTime::now());
    }
}

/// Removes the least recently used entries of `dir` until the rest hold at most `cap` bytes, and the side files an entry left behind; `newest` (the
/// one just kept) stays whatever its size. Answers how many entries went and their bytes.
pub(super) fn trim(dir: &Path, cap: u64, newest: &Path) -> (usize, u64) {
    let mut held = std::fs::metadata(newest).map_or(0, |m| m.len());
    let mut others: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // `file_type` does not follow a link: only plain files are entries
        if !e.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        let side = name
            .strip_suffix(".sum")
            .or_else(|| name.strip_suffix(".partial"));
        let Ok(m) = e.metadata() else { continue };
        let Ok(used) = m.modified() else { continue };
        if let Some(of) = side.filter(|of| is_entry(of)) {
            // a young one may be of an entry another call is writing now
            let old = used
                .elapsed()
                .is_ok_and(|age| age > Duration::from_secs(3600));
            if old && !dir.join(of).exists() {
                let _ = std::fs::remove_file(e.path());
            }
        } else if is_entry(&name) && Some(e.file_name().as_os_str()) != newest.file_name() {
            others.push((e.path(), m.len(), used));
        }
    }
    others.sort_by_key(|x| std::cmp::Reverse(x.2));
    let mut gone = (0usize, 0u64);
    for (entry, size, _) in others {
        if held.saturating_add(size) <= cap {
            held += size;
        } else if std::fs::remove_file(&entry).is_ok() {
            let _ = std::fs::remove_file(super::sum_of(&entry));
            let _ = std::fs::remove_file(super::side_of(&entry));
            gone = (gone.0 + 1, gone.1 + size);
        }
    }
    gone
}

#[cfg(test)]
#[path = "idx_trim_tests.rs"]
mod tests;
