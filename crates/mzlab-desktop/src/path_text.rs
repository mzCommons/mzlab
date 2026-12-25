//! Paths that passed through text. Linux allows names that are not UTF-8 (an old disk, an archive made on an old PC): as text (the page, a drop, JSON) each bad byte
//! is U+FFFD and the path leads nowhere. `real` finds the file again, so the app opens and remembers it like any other.

use serde::{Deserialize, Deserializer, Serializer};
use std::path::{Path, PathBuf};

const LOST: char = '\u{FFFD}';

/// The path on the disk that `p` is the text of; `p` itself when it exists, has no lost byte, or when none or more than one name fits.
pub fn real(p: PathBuf) -> PathBuf {
    if !p.to_string_lossy().contains(LOST) || p.exists() {
        return p;
    }
    let mut at = PathBuf::new();
    for c in p.components() {
        let next = at.join(c);
        let text = c.as_os_str().to_string_lossy();
        if text.contains(LOST) && !next.exists() {
            let Some(name) = only_one(&at, &text) else {
                return p;
            };
            at.push(name);
        } else {
            at = next;
        }
    }
    if at.exists() {
        at
    } else {
        p
    }
}

/// The one name of the folder whose text is `text`.
fn only_one(dir: &Path, text: &str) -> Option<std::ffi::OsString> {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let mut fits = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.file_name())
        .filter(|n| n.to_string_lossy() == text);
    let one = fits.next()?;
    fits.next().is_none().then_some(one)
}

/// The text of each path, for a JSON file: `serde` refuses a path that is not UTF-8.
pub fn texts(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// `#[serde(with)]` of a list of paths: written as text, read as the paths on the disk.
pub mod list {
    use super::*;

    pub fn serialize<S: Serializer>(v: &[PathBuf], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(texts(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PathBuf>, D::Error> {
        let v = Vec::<PathBuf>::deserialize(d)?;
        Ok(v.into_iter().map(real).collect())
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "path_text_tests.rs"]
mod tests;
