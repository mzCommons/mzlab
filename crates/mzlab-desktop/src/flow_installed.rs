//! The installed libraries of a Flow plan: the page sends `installed:ID` as the content of a library input, never its bytes. Here the ID becomes the `.mzlib` file of the
//! Libraries folder (the rule of `blobPath` in `mzlab/web/libreria-cartella.js`), and the file must still be the one the plan names by its SHA-256.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use mzlab_core::{Error, Result};

use crate::libraries::{Folder, META};

/// What the page writes in front of the ID of an installed library.
pub(crate) const PREFIX: &str = "installed:";

/// The SHA-256 of a library file and the size and date it had: a plan is staged again at every change, a library of hundreds of MB is hashed once.
struct Seen {
    path: PathBuf,
    size: u64,
    date: SystemTime,
    sha: String,
}

static SEEN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());

/// The file of the installed library `id` that the input `input` names. Not in the folder: `err.flow.library.missing`; another content than `sha` (empty: the plan
/// states none): `err.flow.library.changed`.
pub(crate) fn file_of(libs: &Folder, id: &str, input: &str, sha: &str) -> Result<PathBuf> {
    let missing = || Error::new("err.flow.library.missing").with("input", input);
    // `f:NAME` is an entry of the folder: a package is the file itself, any other source is read through its index
    let name = id.strip_prefix("f:").ok_or_else(missing)?;
    let rel = if name.to_ascii_lowercase().ends_with(".mzlib") {
        name.to_string()
    } else {
        format!("{META}/{name}.mzlib")
    };
    let path = libs.resolve(&rel).map_err(|_| missing())?;
    if !path.is_file() {
        return Err(missing());
    }
    if !sha.is_empty() && sha_of(&path).map_err(|_| missing())? != sha {
        return Err(Error::new("err.flow.library.changed").with("input", input));
    }
    Ok(path)
}

fn sha_of(path: &Path) -> std::io::Result<String> {
    let m = std::fs::metadata(path)?;
    let (size, date) = (m.len(), m.modified()?);
    let lock = || SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let known = lock()
        .iter()
        .find(|s| s.path == path && s.size == size && s.date == date)
        .map(|s| s.sha.clone());
    if let Some(sha) = known {
        return Ok(sha);
    }
    let sha = mzlab_core::budget::sha256_hex_read(std::fs::File::open(path)?)?;
    let mut seen = lock();
    seen.retain(|s| s.path != path);
    seen.push(Seen {
        path: path.to_path_buf(),
        size,
        date,
        sha: sha.clone(),
    });
    Ok(sha)
}

#[cfg(test)]
#[path = "flow_installed_tests.rs"]
mod tests;
