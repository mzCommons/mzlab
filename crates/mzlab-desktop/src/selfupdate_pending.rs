//! A new app version downloaded in the background (`selfupdate/pending/<version>.bin` + `<version>.json`). The file takes its final name
//! only once complete (written as `.part`, then renamed). It is trusted only after the caller's check passes (the updater's own signature
//! check, `Update::verify`); anything older, partial or unsigned is deleted. Pure file logic, tested without a window.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::selfupdate_channel::is_build;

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

/// Keeps `bytes` for `version` (the caller has already checked the signature) and drops every other version. `list`: the manifest that announced it.
pub fn store(dir: &Path, version: &str, bytes: &[u8], list: &serde_json::Value) -> io::Result<()> {
    fs::create_dir_all(root(dir))?;
    let part = root(dir).join(format!("{version}.part"));
    fs::write(&part, bytes)?;
    fs::write(
        meta(dir, version),
        serde_json::json!({"version": version, "size": bytes.len(), "list": list}).to_string(),
    )?;
    fs::rename(&part, bin(dir, version))?;
    prune(dir, version);
    Ok(())
}

/// Whether a whole download waits, of any version: the app that closes asks the network only then.
pub fn any(dir: &Path) -> bool {
    fs::read_dir(root(dir)).is_ok_and(|rd| {
        rd.flatten()
            .any(|e| e.path().extension().is_some_and(|x| x == "bin"))
    })
}

/// The manifest of the kept build of main, if one waits: builds follow each other several times a day, so the app that closes or relaunches by itself installs the
/// one it has instead of asking the network for the newest, which it has not downloaded. A release is always asked again: it can be withdrawn.
pub fn build(dir: &Path) -> Option<serde_json::Value> {
    let all = fs::read_dir(root(dir)).ok()?;
    all.flatten().find_map(|e| {
        let p = e.path();
        if p.extension()? != "bin" || !is_build(p.file_stem()?.to_str()?) {
            return None;
        }
        let text = fs::read_to_string(p.with_extension("json")).ok()?;
        let mut kept: serde_json::Value = serde_json::from_str(&text).ok()?;
        kept.get_mut("list")
            .map(serde_json::Value::take)
            .filter(|l| l.is_object())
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

#[cfg(test)]
#[path = "selfupdate_pending_tests.rs"]
mod tests;
