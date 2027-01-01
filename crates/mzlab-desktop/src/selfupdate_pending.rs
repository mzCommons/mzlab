//! A new app version downloaded in the background (`selfupdate/pending/<version>.bin` + `<version>.json`). The file takes its final name
//! only once complete (written as `.part`, then renamed). It is trusted only after the caller's check passes (the updater's own signature
//! check, `Update::verify`); anything older, partial or unsigned is deleted, and a write that fails leaves nothing behind. Pure file logic,
//! tested without a window.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const PENDING: &str = "pending";

fn root(dir: &Path) -> PathBuf {
    dir.join(PENDING)
}
fn bin(dir: &Path, version: &str) -> PathBuf {
    root(dir).join(format!("{version}.bin"))
}
fn meta(dir: &Path, version: &str) -> PathBuf {
    root(dir).join(format!("{version}.json"))
}

/// Keeps `bytes` for `version` (the caller has already checked the signature) and drops every other version.
pub fn store(dir: &Path, version: &str, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(root(dir))?;
    // a cut file is no download, and on a full disk it would keep the disk full
    write(dir, version, bytes).inspect_err(|_| discard(dir, version))?;
    prune(dir, version);
    Ok(())
}

fn write(dir: &Path, version: &str, bytes: &[u8]) -> io::Result<()> {
    let part = root(dir).join(format!("{version}.part"));
    fs::write(&part, bytes)?;
    fs::write(
        meta(dir, version),
        serde_json::json!({"version": version, "size": bytes.len()}).to_string(),
    )?;
    fs::rename(&part, bin(dir, version))
}

/// Whether a whole download waits, of any version: the app that closes asks the network only then.
pub fn any(dir: &Path) -> bool {
    fs::read_dir(root(dir)).is_ok_and(|rd| {
        rd.flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "bin"))
    })
}

/// The kept bytes of `version`, if whole (size as recorded) and accepted by `verify`; otherwise the files are deleted and `None`.
pub fn take(dir: &Path, version: &str, verify: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    let bytes = fs::read(bin(dir, version)).ok()?;
    let size = fs::read_to_string(meta(dir, version))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v["size"].as_u64());
    if size == Some(bytes.len() as u64) && verify(&bytes) {
        return Some(bytes);
    }
    discard(dir, version);
    None
}

/// Whether a kept file for `version` is whole and accepted (does not delete a good one).
pub fn ready(dir: &Path, version: &str, verify: impl Fn(&[u8]) -> bool) -> bool {
    take(dir, version, verify).is_some()
}

/// Deletes everything kept for `version`.
pub fn discard(dir: &Path, version: &str) {
    for p in [
        bin(dir, version),
        meta(dir, version),
        root(dir).join(format!("{version}.part")),
    ] {
        let _ = fs::remove_file(p);
    }
}

/// Deletes the downloads that did not end (the app was ended in the middle of a write). Only while nothing downloads: at the start.
pub fn drop_partial(dir: &Path) {
    let Ok(rd) = fs::read_dir(root(dir)) else {
        return;
    };
    for e in rd.flatten() {
        if e.path().extension().is_some_and(|x| x == "part") {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Deletes every file of another version (older downloads, abandoned `.part` files).
pub fn prune(dir: &Path, keep: &str) {
    let Ok(rd) = fs::read_dir(root(dir)) else {
        return;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name
            .strip_suffix(".bin")
            .or(name.strip_suffix(".json"))
            .is_none_or(|v| v != keep)
            && name != format!("{keep}.part")
        {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// An update step failed for lack of space, so the page says to free some. Read from the system's number: the words before it may be translated.
pub fn disk_full(message: &str) -> bool {
    let codes: &[&str] = if cfg!(windows) {
        &["(os error 39)", "(os error 112)"]
    } else if cfg!(target_os = "macos") {
        &["(os error 28)", "(os error 69)"]
    } else {
        &["(os error 28)", "(os error 122)"]
    };
    message.contains("No space left on device") || codes.iter().any(|c| message.contains(c))
}

#[cfg(test)]
#[path = "selfupdate_pending_tests.rs"]
mod tests;
