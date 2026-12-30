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

/// A page folder made with another binary stays only when it is newer than the page of this one and complete with it (`ready::fits`): an older copy
/// left in the data folder opened a blank window, and dropping a newer one made the app ask for the same update twice. `web.base` holds the hash of the
/// embedded manifest the folder was last seen with and its time: a binary older than that one is a return to the previous version, which shows its own
/// page. A folder that is set aside updates again online.
pub(super) fn drop_if_other_binary(data: &Path, native: &str, embedded: &[u8]) {
    if embedded.is_empty() {
        return;
    }
    let now = sha256_hex(embedded);
    let mark = fs::read_to_string(data.join(BASE)).ok();
    let mut seen = mark.as_deref().unwrap_or_default().split_whitespace();
    if seen.next() == Some(now.as_str()) {
        return;
    }
    let own = parse_manifest(embedded).ok();
    let built = own.as_ref().and_then(|m| m.built).unwrap_or(0);
    let back = seen
        .next()
        .and_then(|t| t.parse::<u64>().ok())
        .is_some_and(|t| t > built);
    let web = data.join("web");
    // an update under trial (`trial.json`) was made by `apply` of this very binary: it only lacks the mark, which is written below
    let own_trial = mark.is_none() && data.join("trial.json").exists();
    if back {
        ready::drop_ready(data);
    }
    let mut stays = own_trial;
    if web.is_dir() && !own_trial {
        if let Some(own) = own
            .as_ref()
            .filter(|own| !back && ready::fits(&web, native, own))
        {
            // new with this binary: tried again, and what comes back if it fails is the page of the binary, never one from before it
            trial::keep_embedded(data, &own.version, &web);
            stays = true;
        } else {
            let bad = data.join("web.bad");
            let _ = fs::remove_dir_all(&bad);
            if fs::rename(&web, &bad).is_err() {
                let _ = fs::remove_dir_all(&web);
            }
            trial::forget(data);
            clear(data);
        }
    }
    // a folder that could not be moved (locked on Windows) is tried again at the next start: the mark is written only when it is gone
    if !web.exists() || stays {
        let _ = fs::write(data.join(BASE), format!("{now} {built}"));
    }
}
