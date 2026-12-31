//! The index store the desktop app and `mzlab-cli` share: the app keeps its indexes between runs in `<cache dir>/<app id>/mzidx-kept` (`<name>.mzidx` and
//! a note `<name>.keep`); `--cache app` points the CLI there. The CLI reads those entries, and writes its own beside them as `idx_cache` names them
//! (SHA-256, sample, index format, engine, plus a checksum), which the app reads in turn. Native only.

use std::path::{Path, PathBuf};

/// The identifier of the desktop app (`tauri.conf.json`): its cache folder is named by it.
pub const APP_ID: &str = "io.github.freeesta.mzlab";
/// The folder of the app's index store, inside its cache folder.
pub const APP_STORE: &str = "mzidx-kept";

/// The cache folder of the operating system, where the app makes its own (what `app_cache_dir()` is built from).
fn system_cache() -> Option<PathBuf> {
    let var = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Caches"))
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache")))
    }
}

/// The index store of the desktop app on this computer, whether or not the app has run yet.
pub fn app_folder() -> Option<PathBuf> {
    system_cache().map(|c| c.join(APP_ID).join(APP_STORE))
}

/// The folder a `--cache` value (or `MZLAB_CACHE`) names: the word `app` is the app's store (a folder of that name is written `./app`).
pub(crate) fn folder(v: &str) -> Result<PathBuf, String> {
    if v == "app" {
        return app_folder().ok_or_else(|| {
            "--cache app: the cache folder of this system is not known".to_string()
        });
    }
    Ok(PathBuf::from(v))
}

/// The entry name of an index of the sample `label` (empty for a single-sample file) of the file with SHA-256 `sha`.
pub fn entry_name(sha: &str, label: &str) -> String {
    crate::idx_cache::key_of(sha, label)
}

/// The SHA-256 of the file at `path`, read now.
pub fn sha256(path: &Path) -> Option<String> {
    crate::idx_cache::sha_of(path).ok()
}

/// The index the app kept for the mzML `path`, if its note says this engine built it and it was built from that very file (size and probe, as the
/// app checks it): `<name>.mzidx` in `dir`. Sample indexes of maker files carry a fingerprint in the note and are not taken.
pub(crate) fn app_entry(dir: &Path, path: &Path) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let index = dir.join(format!("{name}.mzidx"));
    let note = std::fs::read_to_string(dir.join(format!("{name}.keep"))).ok()?;
    let mut f = note.trim_end_matches('\n').splitn(5, '\t');
    let want = format!(
        "f{}-e{}-b",
        mzlab_core::idx_newer::VERSION_MAX,
        env!("CARGO_PKG_VERSION")
    );
    let (stamp, _, _, print) = (f.next()?, f.next()?, f.next(), f.next().unwrap_or(""));
    if !stamp.starts_with(&want) || !print.is_empty() {
        return None;
    }
    let mut src = std::fs::File::open(path).ok()?;
    let size = src.metadata().ok()?.len();
    let idx = std::fs::File::open(&index).ok()?;
    let len = idx.metadata().ok()?.len();
    let ix = mzlab_core::idxread::Index::open_lean(idx, len).ok()?;
    ix.built_from(&mut src, size).ok()?.then_some(index)
}

/// Is the entry a whole index: its bytes match its checksum and its header reads?
pub fn is_sound(entry: &Path) -> bool {
    crate::idx_cache::is_sound(entry)
}

/// The checksum file of an entry.
pub fn sum_of(entry: &Path) -> PathBuf {
    crate::idx_cache::sum_of(entry)
}

/// The tail of every entry name made by this engine: index format and engine version.
pub fn current_tail() -> String {
    format!(
        "-f{}-e{}.mzidx",
        mzlab_core::idx_newer::VERSION_MAX,
        env!("CARGO_PKG_VERSION")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_id_is_the_one_of_the_app_and_the_word_app_names_its_store() {
        let conf = include_str!("../../mzlab-desktop/tauri.conf.json");
        assert!(conf.contains(&format!("\"identifier\": \"{APP_ID}\"")));
        assert!(entry_name("ab", "").ends_with(&current_tail()));
        assert_eq!(folder("./app").unwrap(), PathBuf::from("./app"));
        if let Some(f) = app_folder() {
            assert_eq!(folder("app").unwrap(), f);
            assert!(f.ends_with(format!("{APP_ID}/{APP_STORE}")));
        }
    }
}
