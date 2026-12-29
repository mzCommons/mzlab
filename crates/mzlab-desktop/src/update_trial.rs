//! Safety net of the web-part update: the folder shown before an update is kept as `web.prev/` (or noted as the embedded copy),
//! and the first starts after an update are a trial (`trial.json`). The window confirms the trial once the engine is up
//! (`confirm`); a trial that fails (`roll_back`) or two starts without a confirmation (`on_start`) put the previous version back
//! and leave `rolled.json` for the page to tell the user once. The user can also go back by hand (`roll_back` with `"manual"`).

use super::*;

const TRIAL: &str = "trial.json";
const PREV: &str = "web.prev.json";
const ROLLED: &str = "rolled.json";
/// Starts allowed without a confirmation: the app closed (or crashed) before its engine came up this many times = the update is broken.
const MAX_STARTS: u32 = 2;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    /// Version (commit) of the updated web part under trial.
    pub version: String,
    /// Starts since the update without a confirmation.
    pub starts: u32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Prev {
    /// Version of the web part shown before the last update.
    pub version: String,
    /// True when that was the copy embedded in the binary (no `web.prev/` folder).
    pub embedded: bool,
}

/// What happened when the app went back: `from` the version set aside, `to` the version shown again, `reason` `starts` | `failed` | `manual`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Rolled {
    pub from: String,
    pub to: String,
    pub reason: String,
}

fn read<T: serde::de::DeserializeOwned>(data: &Path, name: &str) -> Option<T> {
    serde_json::from_slice(&fs::read(data.join(name)).ok()?).ok()
}

fn write<T: Serialize>(data: &Path, name: &str, v: &T) {
    if let Ok(b) = serde_json::to_vec(v) {
        let _ = fs::write(data.join(name), b);
    }
}

/// After `swap_dirs` (`web.old/` = the folder shown until now, absent when the embedded copy was shown): keeps it as `web.prev/`,
/// notes what it was and opens the trial of `version`.
pub(super) fn keep_previous(data: &Path, prev_version: &str, version: &str) {
    let (old, prev) = (data.join("web.old"), data.join("web.prev"));
    let _ = fs::remove_dir_all(&prev);
    let embedded = !old.is_dir() || fs::rename(&old, &prev).is_err();
    if embedded {
        let _ = fs::remove_dir_all(&old);
    }
    write(
        data,
        PREV,
        &Prev {
            version: prev_version.to_string(),
            embedded,
        },
    );
    write(
        data,
        TRIAL,
        &Trial {
            version: version.to_string(),
            starts: 0,
        },
    );
}

/// The updated folder `web` goes on with a new binary: it is tried again, and the page to go back to is the one of that binary (`own`).
pub(super) fn keep_embedded(data: &Path, own: &str, web: &Path) {
    let version = folder_manifest(web).map(|m| m.version).unwrap_or_default();
    let _ = fs::remove_dir_all(data.join("web.old"));
    keep_previous(data, own, &version);
}

/// The version to go back to and the trial belonged to a binary that is gone.
pub(super) fn forget(data: &Path) {
    let _ = fs::remove_dir_all(data.join("web.prev"));
    let _ = fs::remove_file(data.join(PREV));
    let _ = fs::remove_file(data.join(TRIAL));
}

/// The version the user can go back to, if any.
pub fn previous(data: &Path) -> Option<Prev> {
    let p: Prev = read(data, PREV)?;
    (p.embedded || data.join("web.prev").is_dir()).then_some(p)
}

/// The trial in progress, if any.
pub fn pending(data: &Path) -> Option<Trial> {
    read(data, TRIAL)
}

/// At start, before the folder is checked: counts one more start of the trial, and goes back after `MAX_STARTS` without a confirmation.
pub(super) fn on_start(data: &Path) {
    let Some(mut t) = pending(data) else {
        return;
    };
    if !data.join("web").is_dir() {
        // the updated folder is gone (set aside as damaged): nothing to try
        let _ = fs::remove_file(data.join(TRIAL));
        return;
    }
    if t.starts >= MAX_STARTS {
        let _ = roll_back(data, "starts");
        return;
    }
    t.starts += 1;
    write(data, TRIAL, &t);
}

/// The engine came up on the updated web part: the trial ends (the previous version stays available for a manual return).
pub fn confirm(data: &Path) {
    let _ = fs::remove_file(data.join(TRIAL));
}

/// Puts the previous version back: the current `web/` goes to `web.bad/`, `web.prev/` becomes `web/` (or the embedded copy is shown
/// again). Writes `rolled.json` and returns it; `None` when there is nothing to go back to. Takes effect at the next start.
pub fn roll_back(data: &Path, reason: &str) -> Option<Rolled> {
    let prev = previous(data)?;
    ready::drop_ready(data); // made over the folder that goes
    let (web, back, bad) = (
        data.join("web"),
        data.join("web.prev"),
        data.join("web.bad"),
    );
    let from = folder_manifest(&web).map(|m| m.version).unwrap_or_default();
    let _ = fs::remove_dir_all(&bad);
    if web.is_dir() && fs::rename(&web, &bad).is_err() {
        // a locked folder (Windows): without the rename the old folder cannot come back, so the current one stays
        fs::remove_dir_all(&web).ok()?;
    }
    if !prev.embedded && fs::rename(&back, &web).is_err() {
        // `web/` is empty now: the embedded copy answers, which is still an older, working version
        let _ = fs::remove_dir_all(&back);
    }
    stamp::clear(data);
    let _ = fs::remove_file(data.join(TRIAL));
    let _ = fs::remove_file(data.join(PREV));
    let r = Rolled {
        from,
        to: prev.version,
        reason: reason.to_string(),
    };
    write(data, ROLLED, &r);
    Some(r)
}

/// The last return to a previous version, once: the file is removed as it is read (the page shows it a single time).
pub fn take_rolled(data: &Path) -> Option<Rolled> {
    let r = read(data, ROLLED);
    let _ = fs::remove_file(data.join(ROLLED));
    r
}
