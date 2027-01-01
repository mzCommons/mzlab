//! The last session (`last-session.json` of the data folder): the paths the app held when a new run started, in the order they were registered. The start page shows
//! «Reopen last session» with the names of the files from it. Pure rules and a small file, no window system. The work of that run (integrations, notes, panels, drawing) waits in the same file
//! (`session_work.rs`). Never a path for the page.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::zip_back::{self, Zips};

pub(crate) const FILE: &str = "last-session.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Last {
    #[serde(with = "crate::path_text::list")]
    pub paths: Vec<PathBuf>,
}

/// What the page sees: how many files are on the disk, their names in order and the names of those that are gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct View {
    pub n: usize,
    pub names: Vec<String>,
    pub missing: Vec<String>,
}

impl Last {
    /// Reads `last-session.json` distinguishing missing (`Ok(None)`) from unreadable/damaged (`Err`).
    pub(crate) fn load_checked(dir: &Path) -> std::io::Result<Option<Last>> {
        let b = match std::fs::read(dir.join(FILE)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut l: Last = serde_json::from_slice(&b)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut seen = std::collections::HashSet::new();
        l.paths.retain(|p| seen.insert(p.clone()));
        Ok(Some(l))
    }

    pub fn load(dir: &Path) -> Last {
        match Last::load_checked(dir) {
            Ok(Some(l)) => l,
            Ok(None) => Last::default(),
            Err(e) => {
                eprintln!("warning: could not read {FILE}: {e}");
                Last::default()
            }
        }
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        write_whole(dir, FILE, self)
    }

    /// A run that held files becomes the last session; a run that held none leaves the earlier one (an empty run must not erase it).
    pub fn keep(dir: &Path, paths: Vec<PathBuf>) -> std::io::Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        Last { paths }.save(dir)
    }

    /// Whether a run that held `paths` becomes the last session: not a run that held none, nor one whose files are all gone from the disk while the earlier
    /// session still has files there (or cannot be read, so a damaged file is not silently overwritten). `exists` is the disk test.
    pub fn replaced_by(dir: &Path, paths: &[PathBuf], exists: &dyn Fn(&Path) -> bool) -> bool {
        if paths.is_empty() {
            return false;
        }
        if paths.iter().any(|p| exists(p)) {
            return true;
        }
        match Last::load_checked(dir) {
            Ok(Some(old)) => !old.paths.iter().any(|p| exists(p)),
            Ok(None) => true,
            Err(_) => false,
        }
    }

    /// Like `keep`, under the rule of `replaced_by`.
    pub fn keep_reopenable(
        dir: &Path,
        paths: Vec<PathBuf>,
        exists: &dyn Fn(&Path) -> bool,
    ) -> std::io::Result<()> {
        if Last::replaced_by(dir, &paths, exists) {
            return Last::keep(dir, paths);
        }
        Ok(())
    }

    /// The files still on the disk and the names of the missing ones, for the start page. A `.wiff.scan` beside its `.wiff` is one file with it.
    pub fn view(&self, exists: &dyn Fn(&Path) -> bool) -> View {
        let (here, gone): (Vec<_>, Vec<_>) = self.paths.iter().partition(|p| exists(p));
        let present: std::collections::HashSet<&Path> = here.iter().map(|p| p.as_path()).collect();
        let names: Vec<String> = here
            .iter()
            .filter(|p| !is_scan_in(p, &present))
            .map(|p| last_name(p))
            .collect();
        View {
            n: names.len(),
            names,
            missing: gone.iter().map(|p| last_name(p)).collect(),
        }
    }

    /// The files to register again, in their order.
    pub fn present(&self, exists: &dyn Fn(&Path) -> bool) -> Vec<PathBuf> {
        self.paths.iter().filter(|p| exists(p)).cloned().collect()
    }
}

/// Whether `p` is the `.scan` half of a file present in `present` (`x.wiff.scan` beside `x.wiff`).
fn is_scan_in(p: &Path, present: &std::collections::HashSet<&Path>) -> bool {
    p.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("scan"))
        && present.contains(p.with_extension("").as_path())
}

/// Stream a file atomically via a buffered temp file + `sync_all` + rename, without buffering the whole payload in RAM.
pub(crate) fn write_synced_with(
    dir: &Path,
    name: &str,
    write: impl FnOnce(&mut std::io::BufWriter<std::fs::File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.part"));
    let done = (|| {
        let f = std::fs::File::create(&tmp)?;
        let mut w = std::io::BufWriter::with_capacity(64 << 10, f);
        write(&mut w)?;
        w.flush()?;
        w.get_ref().sync_all()?;
        std::fs::rename(&tmp, dir.join(name))
    })();
    done.inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Written whole or not at all, and on the disk when it returns: the store is emptied right after, and a power cut must not find both empty.
pub(crate) fn write_whole(dir: &Path, name: &str, what: &impl Serialize) -> std::io::Result<()> {
    write_synced_with(dir, name, |w| {
        serde_json::to_writer(w, what).map_err(std::io::Error::other)
    })
}

/// The name of a file or folder without its path, the only part the page may see.
pub fn last_name(p: &Path) -> String {
    p.file_name().map_or_else(
        || p.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The folder of a dataset whose members are named from it (`x.D/AcqData/MSScan.bin` at `/s/x.D/AcqData/MSScan.bin` is the folder `/s/x.D`): reopened as a
/// folder, it keeps its grouping and its names. `None` for a dataset of plain files (its members have one-part names).
fn dataset_root(members: &[(String, PathBuf)]) -> Option<PathBuf> {
    let (name, path) = members.first()?;
    let depth = name.split('/').filter(|c| !c.is_empty()).count();
    // a Bruker data file kept alone is reopened as itself, not as the folder it happens to be in
    if depth < 2 || crate::conv_queue::lone_bruker(name, path) {
        return None;
    }
    path.ancestors().nth(depth - 1).map(Path::to_path_buf)
}

/// The files a run held, in the order they were registered, from the store's listing: a native sample counts by all its member files, a file the app made itself
/// (`own`, conversions) is left out (it goes with the session), a file unpacked from a `.zip` counts as its archive (`zips`), and the same path is kept once.
pub(crate) fn paths_of(
    mut entries: Vec<(String, crate::store::Entry, bool)>,
    own: &Path,
    zips: &Zips,
) -> Vec<PathBuf> {
    entries.sort_by_key(|(_, e, _)| e.seq);
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (_, e, _) in entries {
        let all: Vec<PathBuf> = e.nat.as_ref().map_or_else(
            || vec![e.path.clone()],
            |n| match dataset_root(&n.members) {
                Some(root) => vec![root],
                None => n.members.iter().map(|(_, p)| p.clone()).collect(),
            },
        );
        for p in all {
            let p = match crate::zip_pick::is_unpacked(&p, &std::env::temp_dir()) {
                true => zip_back::source(zips, &p),
                false => Some(p).filter(|p| !p.starts_with(own)),
            };
            out.extend(p.filter(|p| seen.insert(p.clone())));
        }
    }
    out
}

impl crate::engine::State {
    /// `lr_clear` on the store: a cold start (`keep: true`) first keeps the run's files as the last session, then the store is cleared as asked. False = the work could
    /// not be kept (a full disk): the store stays as it is and the page opens it, as after a reload.
    pub(crate) fn clear_store(&self, p: &serde_json::Value) -> mzlab_core::Result<bool> {
        let mut st = self.store.lock().unwrap_or_else(|e| e.into_inner());
        if p["keep"].as_bool() == Some(true) {
            if !self.keep_last_session(&mut st) {
                return Ok(false);
            }
        } else if p["scope"].as_str() != Some("files") {
            // a full reset forgets the last session too (it holds full local paths)
            if let Ok(dir) = st.data_dir() {
                match std::fs::remove_file(dir.join(FILE)) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        let _ = st.clear_scope(p); // the rest is cleared anyway, the failure is still told
                        return Err(mzlab_core::Error::new("err.store.write")
                            .with("name", FILE)
                            .with("detail", e.to_string()));
                    }
                    _ => {}
                }
            }
        }
        st.clear_scope(p)?;
        if let Ok(dir) = st.data_dir() {
            zip_back::clear(&dir);
        }
        Ok(true)
    }

    /// «Close the files» and «Restart app»: what a later start would offer to reopen, the last session and the kept indexes, is forgotten too.
    pub fn forget_last(&self) -> mzlab_core::Result<()> {
        let dir = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .data_dir()?;
        match std::fs::remove_file(dir.join(FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(mzlab_core::Error::new("err.store.write")
                    .with("name", FILE)
                    .with("detail", e.to_string()));
            }
            _ => {}
        }
        self.lr_kept(&serde_json::json!({ "clear": true }))
            .map(|_| ())
    }

    /// At a cold start (before the store is cleared): the files of the run that ends become the last session; the drawing of a run that held no file waits beside the
    /// earlier session. False = there was work and it could not be written.
    pub(crate) fn keep_last_session(&self, st: &mut crate::store::Store) -> bool {
        let (Ok(dir), Ok(own)) = (st.data_dir(), st.own_dir()) else {
            return true; // no folder to read from: nothing to keep
        };
        // from the entries as registered: `list` prunes the files already gone, which would drop them from the «missing» notice
        let paths = paths_of(st.entries_kept(), &own, &zip_back::read(&dir));
        if Last::replaced_by(&dir, &paths, &|p| p.exists()) {
            return crate::session_work::keep(&dir, &paths).is_ok();
        }
        !paths.is_empty() || crate::session_work::keep_drawing(&dir).is_ok()
    }
}
