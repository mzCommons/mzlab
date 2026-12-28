//! Updates of the web part of the desktop app (pure logic, no window; `main.rs` only wires it to commands).
//!
//! The published site (`https://mzcommons.github.io/mzlab/`, before the move `https://freeesta.github.io/mzlab/`) carries `static/manifest.json`: for every file its SHA-256 and size, the
//! commit as `version` and `desktop_min`, the oldest native binary the web part works with. The app compares that manifest with its
//! own copy (the one in `<app data>/web/static/manifest.json`, else the one embedded in the binary), downloads ONLY the files that
//! differ, checks each SHA-256 and builds the complete new folder next to the one in use; the next start shows it (`update_ready.rs`). The protocol
//! of the window serves `<app data>/web/` first and the embedded copy second (`serve_override`), so a damaged folder (`validate_web`)
//! is set aside and the embedded copy takes over. Network code lives only here, in the crate of the window.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[path = "update_apply.rs"]
mod applying;
#[path = "update_folder.rs"]
mod folder;
#[path = "update_http.rs"]
mod http;
#[path = "update_ready.rs"]
mod ready;
#[path = "update_serve.rs"]
mod serve;
#[path = "update_sign.rs"]
pub mod sign;
#[path = "update_stamp.rs"]
mod stamp;
#[path = "update_trial.rs"]
pub mod trial;
pub use applying::{apply, stage, stage_refetch};
pub use http::Http;

/// Where the site lives after the move to the mzCommons organization (`docs/agenti/org-move.md`).
pub const SITE_NEW: &str = "https://mzcommons.github.io/mzlab/";
/// The address before the move: apps built before it only know this one, and it keeps answering until the move night.
pub const SITE_OLD: &str = "https://freeesta.github.io/mzlab/";
/// The sites the program talks to, in the order it tries them (the first that answers is kept for the whole update).
pub const SITES: [&str; 2] = [SITE_NEW, SITE_OLD];
/// The address shown to the user and opened by Help; one of `SITES`.
pub const SITE: &str = SITE_NEW;
/// Manifest path, relative to the site root.
pub const MANIFEST: &str = "static/manifest.json";
/// Where the installers of the native part are found.
pub const RELEASES: &str = "https://github.com/Freeesta/mzlab/actions/workflows/desktop.yml";
/// File of `<app data>/web/` with the hash of every file as it is on the disk (checked at start).
pub const CHECK: &str = "check.json";
/// Files that belong to the native part: they come with the binary and are never downloaded.
const NATIVE: [&str; 3] = ["static/rust-worker.js", "static/desktop-shim.js", "sw.js"];
/// The site's engine and reader modules: the binary has no page for them (`desktop.yml` builds with `wasm-lib` only) because the native engine
/// answers in their place (`tests/test_app_wasm_guard.py`). An update neither downloads, copies nor keeps them; `static/wasm-lib/` stays.
const SITE_MODULES: [&str; 3] = ["static/wasm/", "static/wasm-feat/", "static/wasm-lettori/"];

/// The packages of the spectral libraries (`static/librerie/<id>/`): the app takes the ones the user asks for from the site (`download.rs`), so with the
/// pages they were 33 MB for nothing. The list `catalogo.json` stays.
const LIBRARIES: &str = "static/librerie/";

/// A file the app never reads: native part, site module or library package.
fn replaced_by_native(rel: &str) -> bool {
    NATIVE.contains(&rel)
        || SITE_MODULES.iter().any(|d| rel.starts_with(d))
        || rel.strip_prefix(LIBRARIES).is_some_and(|r| r.contains('/'))
}

const CSP_EXTRA: &str = " mzlab: http://mzlab.localhost ipc: http://ipc.localhost";
const APP_CSS: &str = "<link rel=\"stylesheet\" href=\"static/app.css\">";
const TITLEBAR_CSS: &str = "<link rel=\"stylesheet\" href=\"static/desktop-titlebar.css\">";
const BROWSER_TAG: &str = "<script src=\"static/browser.js\"></script>";
const SHIM_TAG: &str = "<script src=\"static/desktop-shim.js\"></script>\n<script src=\"static/desktop-menu.js\"></script>\n";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub desktop_min: String,
    /// The commit time of the web part (seconds since 1970), covered by the signature: an update never goes back (`older`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<u64>,
    pub files: BTreeMap<String, Entry>,
}

/// An error for the page: a key of `lang/` plus a detail for the log; never a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateError {
    pub key: &'static str,
    pub detail: String,
}

impl UpdateError {
    fn new(key: &'static str, detail: impl Into<String>) -> Self {
        UpdateError {
            key,
            detail: detail.into(),
        }
    }
    fn io(e: impl std::fmt::Display) -> Self {
        Self::new("update.error.io", e.to_string())
    }
    pub fn to_json(&self) -> String {
        serde_json::json!({ "status": "error", "error_key": self.key, "detail": self.detail })
            .to_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Check {
    /// Nothing to download.
    Uptodate { version: String },
    /// `files` changed files, `bytes` to download.
    Available {
        version: String,
        files: usize,
        bytes: u64,
    },
    /// The new web part needs a newer native binary.
    Newapp { min: String, url: &'static str },
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
    pub bytes: u64,
    pub total_bytes: u64,
}

/// Manifest size caps (bytes), ~4x the largest and ~3x the total of the site measured at 11.8 MB / 98.5 MB (largest: a vendored wasm).
const MAX_FILE: u64 = 48 << 20;
const MAX_TOTAL: u64 = 300 << 20;

/// Where the files come from (the site, or a map in the tests). `Sync`: the worker threads of `apply` share it.
pub trait Source: Sync {
    fn get(&self, rel: &str) -> Result<Vec<u8>, UpdateError>;
    /// The same file asked again with the manifest version as cache buster (a stale CDN/proxy copy); sources with no cache ignore it.
    fn get_versioned(&self, rel: &str, _version: &str) -> Result<Vec<u8>, UpdateError> {
        self.get(rel)
    }
    /// `get`/`get_versioned` (`version` is `Some`) reading at most `max` bytes of the response; the default ignores `max` (sources already in memory).
    fn get_capped(
        &self,
        rel: &str,
        version: Option<&str>,
        _max: u64,
    ) -> Result<Vec<u8>, UpdateError> {
        match version {
            Some(v) => self.get_versioned(rel, v),
            None => self.get(rel),
        }
    }
    /// The file from byte `at` on, at most up to byte `max`, given to `on(offset, bytes)` as it arrives (`false` stops). A source that cannot start in the
    /// middle gives the file from its first byte: the offset says so.
    fn get_from(
        &self,
        rel: &str,
        _at: u64,
        _max: u64,
        on: &mut dyn FnMut(u64, &[u8]) -> bool,
    ) -> Result<(), UpdateError> {
        on(0, &self.get(rel)?);
        Ok(())
    }
    /// Milliseconds before each new try of a `get_from` whose line dropped; empty = no second try.
    fn waits(&self) -> &[u64] {
        &[]
    }
    /// Does `get_versioned` ask for something other than `get` (so that a second try is worth making)?
    fn retry_differs(&self, _version: &str) -> bool {
        false
    }
}

pub fn parse_manifest(bytes: &[u8]) -> Result<Manifest, UpdateError> {
    let m: Manifest = serde_json::from_slice(bytes)
        .map_err(|e| UpdateError::new("update.error.manifest", e.to_string()))?;
    let bad = |d: String| Err(UpdateError::new("update.error.manifest", d));
    if !plain_version(&m.desktop_min) {
        return bad(format!("desktop_min {}", m.desktop_min));
    }
    // names the rest of the updater compares by exact string: no key may fold onto them by case only
    let fixed = ["index.html", CHECK, MANIFEST]
        .into_iter()
        .chain(NATIVE.iter().copied());
    let fixed: Vec<&str> = fixed.collect();
    // `check` and `download_all` add the sizes up unchecked
    match m
        .files
        .values()
        .try_fold(0u64, |t, e| t.checked_add(e.size))
    {
        None => return bad("total size overflows u64".into()),
        Some(t) if t > MAX_TOTAL => return bad(format!("total size {t} over {MAX_TOTAL}")),
        _ => {}
    }
    if let Some((rel, e)) = m.files.iter().find(|(_, e)| e.size > MAX_FILE) {
        return bad(format!("{rel}: size {} over {MAX_FILE}", e.size));
    }
    let mut seen = std::collections::BTreeSet::new();
    for rel in m.files.keys() {
        safe_rel(rel)?;
        if !seen.insert(rel.to_ascii_lowercase()) {
            return bad(format!("two keys differ only by case: {rel}"));
        }
        if fixed
            .iter()
            .any(|f| rel.eq_ignore_ascii_case(f) && rel.as_str() != *f)
        {
            return bad(format!("key {rel} differs from a fixed name only by case"));
        }
    }
    Ok(m)
}

/// `\d+\.\d+\.\d+` with each part fitting a `u64` (what `build_site.py` writes); anything else would compare as 0 in `native_ok`.
fn plain_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u64>().is_ok()
        })
}

/// A relative path with plain components only (no `..`, no root, no drive, no backslash), in the one spelling the manifest uses:
/// no empty or `.` part (`a//b`, `a/./b`, `a/`), so that exact string comparisons (`NATIVE`, `index.html`) see the file that is written.
pub fn safe_rel(rel: &str) -> Result<(), UpdateError> {
    plain_rel(rel)?;
    if rel.split('/').any(|p| p.is_empty() || p == ".") {
        return Err(UpdateError::new(
            "update.error.manifest",
            format!("non-canonical path {rel}"),
        ));
    }
    Ok(())
}

/// `safe_rel` without the canonical-form rule: a request path of the window (`/static//a.js`) is normalised by `override_rel` after this.
fn plain_rel(rel: &str) -> Result<(), UpdateError> {
    let bad = rel.is_empty()
        || rel.contains('\\')
        || rel.contains(':')
        || Path::new(rel)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)));
    if bad {
        Err(UpdateError::new(
            "update.error.manifest",
            format!("unsafe path {rel}"),
        ))
    } else {
        Ok(())
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn triple(v: &str) -> [u64; 3] {
    let mut out = [0u64; 3];
    for (i, p) in v.split('.').take(3).enumerate() {
        out[i] = p
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse()
            .unwrap_or(0);
    }
    out
}

/// True if the native binary (`native`, e.g. `0.1.0`) is at least `min`.
pub fn native_ok(native: &str, min: &str) -> bool {
    triple(native) >= triple(min)
}

/// Files of `remote` that are new or different from `local`, without the ones that come with the binary.
pub fn diff(local: &Manifest, remote: &Manifest) -> Vec<String> {
    remote
        .files
        .iter()
        .filter(|(rel, _)| !replaced_by_native(rel) && rel.as_str() != MANIFEST)
        .filter(|(rel, e)| local.files.get(*rel).is_none_or(|l| l.sha256 != e.sha256))
        .map(|(rel, _)| rel.clone())
        .collect()
}

/// `remote` was made before `local`, or says no time where `local` does (a site from before the field). The signature of an old manifest stays
/// good for ever, so this is what refuses one that is served again; a cache that is late after a deploy gives one too.
pub fn older(local: &Manifest, remote: &Manifest) -> bool {
    local
        .built
        .is_some_and(|l| remote.built.is_none_or(|r| r < l))
}

/// Compares the manifests. `native` is the version of this binary. An older web part is no update.
pub fn check(local: &Manifest, remote: &Manifest, native: &str) -> Check {
    if older(local, remote) {
        return Check::Uptodate {
            version: local.version.clone(),
        };
    }
    if !native_ok(native, &remote.desktop_min) {
        return Check::Newapp {
            min: remote.desktop_min.clone(),
            url: RELEASES,
        };
    }
    let files = diff(local, remote);
    if files.is_empty() {
        return Check::Uptodate {
            version: remote.version.clone(),
        };
    }
    let bytes = files.iter().map(|f| remote.files[f].size).sum();
    Check::Available {
        version: remote.version.clone(),
        files: files.len(),
        bytes,
    }
}

/// The page of the desktop is the page of the site with the changes `prepare.py` makes (a test compares them).
pub fn patch_index(html: &str) -> Result<String, UpdateError> {
    let key = "connect-src 'self'";
    let at = html
        .find(key)
        .ok_or_else(|| UpdateError::new("update.error.manifest", "connect-src not found"))?;
    let mut out = String::with_capacity(html.len() + 200);
    out.push_str(&html[..at + key.len()]);
    out.push_str(CSP_EXTRA);
    out.push_str(&html[at + key.len()..]);
    if !out.contains(BROWSER_TAG) {
        return Err(UpdateError::new(
            "update.error.manifest",
            "browser.js tag not found",
        ));
    }
    let out = out.replacen(
        BROWSER_TAG,
        &format!("{SHIM_TAG}{BROWSER_TAG}"),
        1,
    );
    // the title bar styles (the room for the macOS traffic lights): without this link an updated page drew them over the logo
    Ok(out.replacen(APP_CSS, &format!("{APP_CSS}{TITLEBAR_CSS}"), 1))
}

/// At start (a stamp of sizes and times skips the hashing of a folder that did not change, `update_stamp.rs`): finishes or undoes an interrupted swap, then sets `web/` aside so that the embedded copy is served when it is damaged,
/// its manifest does not parse, or it needs a newer native binary than this one (`native`, e.g. a folder left by a newer app).
pub fn recover(data: &Path, native: &str) {
    let (web, next, old, bad) = (
        data.join("web"),
        data.join("web.next"),
        data.join("web.old"),
        data.join("web.bad"),
    );
    let _ = fs::remove_dir_all(&next);
    if !web.is_dir() && old.is_dir() {
        let _ = fs::rename(&old, &web);
    }
    // the first starts after an update are a trial: too many without the engine coming up put the previous version back
    trial::on_start(data);
    // `web.old` is the last good folder until it is back in place (a locked folder on Windows can make the rename fail)
    if web.is_dir() {
        let _ = fs::remove_dir_all(&old);
    }
    // an unchanged folder (same stamp) was fully checked before: only `stat` runs, so the window opens at once
    if web.is_dir() && stamp::unchanged(data, &web, native) {
        return;
    }
    let usable = |w: &Path| {
        validate_web(w)
            && folder_manifest(w).is_some_and(|m| native_ok(native, &m.desktop_min))
    };
    if web.is_dir() && !usable(&web) {
        let _ = fs::remove_dir_all(&bad);
        if fs::rename(&web, &bad).is_err() {
            let _ = fs::remove_dir_all(&web);
        }
        stamp::clear(data);
    } else if web.is_dir() {
        stamp::store(data, &web, native);
    } else {
        stamp::clear(data);
    }
}

/// `recover` after setting aside an updated folder that does not go with this binary (`embedded` = the manifest that came with it) and showing the
/// one that waited for this start.
pub fn recover_for(data: &Path, native: &str, embedded: &[u8]) {
    stamp::drop_if_other_binary(data, native, embedded);
    ready::promote(data, native, embedded);
    recover(data, native);
}

/// Every file listed in `check.json` exists and has its hash. A folder without `check.json` is not valid.
pub fn validate_web(web: &Path) -> bool {
    let Ok(raw) = fs::read(web.join(CHECK)) else {
        return false;
    };
    let Ok(map) = serde_json::from_slice::<BTreeMap<String, Entry>>(&raw) else {
        return false;
    };
    map.iter().all(|(rel, e)| {
        safe_rel(rel).is_ok()
            && fs::read(web.join(rel))
                .is_ok_and(|b| b.len() as u64 == e.size && sha256_hex(&b) == e.sha256)
    })
}

/// The manifest of a folder of pages, if it has a good one.
fn folder_manifest(web: &Path) -> Option<Manifest> {
    parse_manifest(&fs::read(web.join(MANIFEST)).ok()?).ok()
}

/// The manifest of what the app shows now: the updated folder if there is one, else the embedded one.
pub fn local_manifest(data: &Path, embedded: &[u8]) -> Result<Manifest, UpdateError> {
    match fs::read(data.join("web").join(MANIFEST)) {
        Ok(b) => parse_manifest(&b).or_else(|_| parse_manifest(embedded)),
        Err(_) => parse_manifest(embedded),
    }
}

fn mime(rel: &str) -> &'static str {
    match rel
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "webmanifest" => "application/json",
        "wasm" => "application/wasm",
        "zip" => "application/zip",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "txt" | "md" => "text/plain; charset=utf-8",
        "mzml" | "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

/// The CSP for the drawing editor frame (`update_serve.rs`); `None` for every other file.
pub fn frame_csp(req_path: &str) -> Option<&'static str> {
    serve::frame_csp(req_path)
}

/// The file of the updated folder for a request path of the window, if it may be served (`update_serve.rs`); otherwise the embedded copy answers.
pub fn serve_override(web: &Path, req_path: &str) -> Option<(Vec<u8>, &'static str)> {
    serve::serve_override(web, req_path)
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
