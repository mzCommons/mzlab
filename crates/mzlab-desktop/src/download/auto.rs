//! The weekly update of the packages already installed (LIB-UPDATE-AUTO, #5928). `plan` only decides: the download itself is `download_package`, so every piece, the whole
//! file and the index are checked as for a click, and the old file stays until the new one is verified. The page does the same in `libreria-scarica.js` (`SCARICA.auto`).
//! State of the folder: `.mzlab/autoupdate.json` = `{v, checked}` (`checked` in ms since 1970); no file = never checked. The update is always on, there is no switch: an
//! `on: false` that an earlier version saved is ignored (nothing may switch the update off without saying so).
//! No network call when the last check is less than a week old, or when no package of the site is installed. Everything is fetched from the site itself (`Source`).

use std::fs;

use serde::{Deserialize, Serialize};

use super::{fetch_catalog, Catalog, DlError, READER};
use crate::libraries::{Folder, META};
use crate::update::Source;

/// One week in milliseconds: the time between two checks and the age at which a leftover piece is removed.
pub const WEEK_MS: i64 = 7 * 24 * 3600 * 1000;
const STATE: &str = ".mzlab/autoupdate.json";

/// The time of the last check of one folder (an `on` field of an older file is not read).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub struct AutoState {
    #[serde(default)]
    pub checked: i64,
}

/// What `plan` decided: why nothing is to be done (`skipped`: `recent`, `none`, `offline`, `error`), or the packages to download again.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct AutoPlan {
    pub skipped: String,
    pub ids: Vec<String>,
    /// leftover pieces of an interrupted download that were older than a week and are gone
    pub removed: usize,
}

pub fn read_state(folder: &Folder) -> AutoState {
    folder
        .stat(STATE)
        .ok()
        .filter(|e| e.size <= 4096)
        .and_then(|e| folder.read(STATE, 0, e.size).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn write_state(folder: &Folder, s: &AutoState) -> Result<(), DlError> {
    let body = serde_json::json!({"v": 2, "checked": s.checked}).to_string();
    folder
        .put(STATE, 0, body.len() as u64, body.as_bytes())
        .map(|_| ())
        .map_err(|e| DlError::new("lib.dl.err.io", e.key))
}

/// A file a download leaves behind: `<id>.NNN.piece`, `<id>.new`, `<name>.part`, `<name>.import.tmp`.
fn is_leftover(name: &str) -> bool {
    let piece = name.strip_suffix(".piece").is_some_and(|s| {
        s.rsplit_once('.')
            .is_some_and(|(_, n)| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
    });
    piece || name.ends_with(".new") || name.ends_with(".part") || name.ends_with(".import.tmp")
}

/// Removes the leftovers of `.mzlab/` older than a week (an interrupted download is resumed within days or not at all). Returns how many.
pub fn sweep(folder: &Folder, now_ms: i64) -> usize {
    let Ok(rd) = fs::read_dir(folder.root().join(META)) else {
        return 0;
    };
    let mut n = 0;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(m) = e.metadata() else { continue };
        let age_ok = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .is_some_and(|d| now_ms - d.as_millis() as i64 > WEEK_MS);
        if m.is_file() && is_leftover(&name) && age_ok && fs::remove_file(e.path()).is_ok() {
            n += 1;
        }
    }
    n
}

/// The packages of the site in the folder: `(id, sha256 of the installed file)` from the sidecars `.mzlab/<id>.mzlib.pkg.json`.
pub fn installed(folder: &Folder) -> Vec<(String, String)> {
    #[derive(Deserialize)]
    struct Side {
        id: String,
        #[serde(default)]
        sha256: String,
    }
    let mut out = Vec::new();
    for f in folder.list(META).unwrap_or_default() {
        if !f.name.ends_with(".mzlib.pkg.json") || f.size > 1 << 20 {
            continue;
        }
        let rel = format!("{META}/{}", f.name);
        if let Some(s) = folder
            .read(&rel, 0, f.size)
            .ok()
            .and_then(|b| serde_json::from_slice::<Side>(&b).ok())
        {
            out.push((s.id, s.sha256));
        }
    }
    out
}

/// The installed packages whose file differs from the catalog (the SHA-256 of the complete file: `full` of a slim package) and that this app can read.
pub fn changed(installed: &[(String, String)], cat: &Catalog) -> Vec<String> {
    let mut ids: Vec<String> = installed
        .iter()
        .filter_map(|(id, sha)| {
            let p = cat.libraries.iter().find(|p| &p.id == id)?;
            let want = p.full.as_ref().map_or(&p.sha256, |f| &f.sha256);
            (want != sha && p.reader_min <= READER).then(|| id.clone())
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Sweeps the old leftovers, then decides whether to download. The time is written when the catalog was asked (an answer or an error from the server), not when the
/// network was down: a week without a connection does not use up the week.
pub fn plan(folder: &Folder, src: &dyn Source, now_ms: i64) -> AutoPlan {
    let st = read_state(folder);
    let mut out = AutoPlan {
        removed: sweep(folder, now_ms),
        ..AutoPlan::default()
    };
    let have = installed(folder);
    let due = st.checked > now_ms || now_ms - st.checked >= WEEK_MS;
    out.skipped = if !due {
        "recent"
    } else if have.is_empty() {
        "none"
    } else {
        ""
    }
    .to_string();
    if !out.skipped.is_empty() {
        return out;
    }
    let cat = fetch_catalog(src);
    if cat
        .as_ref()
        .err()
        .is_some_and(|e| e.key == "lib.dl.err.offline")
    {
        out.skipped = "offline".into();
        return out;
    }
    let _ = write_state(folder, &AutoState { checked: now_ms });
    match cat {
        Ok(c) => out.ids = changed(&have, &c),
        Err(_) => out.skipped = "error".into(),
    }
    out
}
