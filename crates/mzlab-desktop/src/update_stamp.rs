//! Start-up shortcut for `recover`: hashing every file of `web/` delays the first paint on a slow disk, so after a full check passes a stamp
//! (names, sizes and modification times, plus the native version) is stored next to the folder; while the stamp still matches only `stat` runs.

use super::folder::walk;
use super::*;

const STAMP: &str = "web.stamp";

/// Fingerprint of the folder from metadata only (no file is read); `None` when it cannot be listed.
fn fingerprint(web: &Path, native: &str) -> Option<String> {
    let mut names = Vec::new();
    walk(web, web, &mut names).ok()?;
    names.sort();
    let mut buf = native.to_string();
    for n in names {
        let m = fs::symlink_metadata(web.join(&n)).ok()?;
        let t = m
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        buf.push_str(&format!("\n{n}\t{}\t{}", m.len(), t.as_nanos()));
    }
    Some(sha256_hex(buf.as_bytes()))
}

/// True when the folder is the one a full check accepted (same files, sizes and times, same native version).
pub(super) fn unchanged(data: &Path, web: &Path, native: &str) -> bool {
    match (
        fs::read_to_string(data.join(STAMP)),
        fingerprint(web, native),
    ) {
        (Ok(s), Some(f)) => s == f,
        _ => false,
    }
}

/// Stores the stamp after a full check passed.
pub(super) fn store(data: &Path, web: &Path, native: &str) {
    if let Some(f) = fingerprint(web, native) {
        let _ = fs::write(data.join(STAMP), f);
    }
}

/// Drops the stamp (the folder was set aside or replaced).
pub(super) fn clear(data: &Path) {
    let _ = fs::remove_file(data.join(STAMP));
}

const BASE: &str = "web.base";

/// A page folder is only good for the binary it was made for: a new install (an older app updated in place, or a reinstall) must show the page
/// that came with it, not an older updated copy left in the data folder (that mix opened a blank window). `web.base` holds the hash of the
/// embedded manifest the folder was last seen with; when it differs (or is missing) the folder is set aside and the page updates again online.
pub(super) fn drop_if_other_binary(data: &Path, embedded: &[u8]) {
    if embedded.is_empty() {
        return;
    }
    let now = sha256_hex(embedded);
    if fs::read_to_string(data.join(BASE)).is_ok_and(|s| s == now) {
        return;
    }
    let web = data.join("web");
    // an update under trial (`trial.json`) was made by `apply` of this very binary: it only lacks the mark, which is written below
    let own_trial = !data.join(BASE).exists() && data.join("trial.json").exists();
    if web.is_dir() && !own_trial {
        let bad = data.join("web.bad");
        let _ = fs::remove_dir_all(&bad);
        if fs::rename(&web, &bad).is_err() {
            let _ = fs::remove_dir_all(&web);
        }
        clear(data);
    }
    // a folder that could not be moved (locked on Windows) is tried again at the next start: the mark is written only when it is gone
    if !web.exists() || own_trial {
        let _ = fs::write(data.join(BASE), now);
    }
}
