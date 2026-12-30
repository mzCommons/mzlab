//! Which `.zip` each unpacked folder came from (`zips.json` of the data folder, folder -> archive), so that the work done on the files of an archive is kept like any other: the
//! last session names the archive (`session_last.rs`), and reopening it unpacks again a folder that the system has cleared, at the same paths (`session_work.rs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::zip_pick::{unpack, ZIP_DIR};

pub(crate) const ZIPS: &str = "zips.json";

/// Unpacked folder -> its archive.
pub(crate) type Zips = BTreeMap<String, String>;

pub(crate) fn read(dir: &Path) -> Zips {
    let text = std::fs::read(dir.join(ZIPS)).unwrap_or_default();
    serde_json::from_slice(&text).unwrap_or_default()
}

pub(crate) fn add(dir: &Path, more: Zips) -> std::io::Result<()> {
    let mut all = read(dir);
    all.extend(more);
    crate::session_last::write_whole(dir, ZIPS, &all)
}

/// The files of the run are forgotten: so are their archives (the names are full paths).
pub(crate) fn clear(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(ZIPS));
}

/// The folder of one archive that `p` is in: `mzlab-zip-<pid>/<n>`.
fn root(p: &Path) -> Option<&Path> {
    let ours = |a: &&Path| {
        let base = a.parent().and_then(Path::file_name);
        base.is_some_and(|n| n.to_string_lossy().starts_with(ZIP_DIR))
    };
    p.ancestors().filter(ours).last() // the outermost: a folder of the archive may have such a name
}

/// The archive that `p` was unpacked from.
pub(crate) fn source(zips: &Zips, p: &Path) -> Option<PathBuf> {
    let zip = zips.get(&*root(p)?.to_string_lossy())?;
    Some(crate::path_text::real(zip.into()))
}

/// Unpacks again the archives with a file of `held` that is gone. An archive that is gone too is left out: the start page has named it.
pub(crate) fn unpack_again(zips: &Zips, held: &[PathBuf]) -> crate::engine::Result<()> {
    for folder in zips.keys().map(Path::new) {
        let mut mine = held.iter().filter(|p| root(p) == Some(folder));
        let Some(gone) = mine.find(|p| !p.exists()) else {
            continue;
        };
        if let Some(zip) = source(zips, gone).filter(|z| z.is_file()) {
            let _ = std::fs::remove_dir_all(folder);
            unpack(&zip, folder)?;
        }
    }
    Ok(())
}
