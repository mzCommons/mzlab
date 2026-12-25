//! Offline install of the library packages from the release asset `mzLab-libraries-<version>.zip` (LIB-OFFLINE-ZIP, #5238): the zip holds the files of the
//! site's `static/librerie/` folder (`catalogo.json`, `<id>/NNN.bin` pieces, `<id>/LICENSE.txt`). `ZipSource` serves them as a `Source`, so `download_package`
//! checks every piece, the whole file and the Flash index exactly as it does for a network download; nothing else is read from the archive.

use std::fs::File;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use mzlab_core::pack_read::FileSink;
use mzlab_core::zipread::{self, Entry};

use super::{download_package, parse_catalog, DlError, Progress, CATALOG, LIBS_DIR};
use crate::libraries::Folder;
use crate::update::{sha256_hex, Source, UpdateError};

/// The largest member read into memory (a piece is 4 MiB; the catalogue is far smaller).
const MAX_MEMBER: u64 = 16 << 20;

struct Mem(Vec<u8>);

impl FileSink for Mem {
    fn exists(&mut self, _: &str) -> mzlab_core::Result<bool> {
        Ok(false)
    }
    fn begin(&mut self, _: &str) -> mzlab_core::Result<()> {
        self.0.clear();
        Ok(())
    }
    fn write(&mut self, b: &[u8]) -> mzlab_core::Result<()> {
        self.0.extend_from_slice(b);
        Ok(())
    }
    fn end(&mut self, keep: bool) -> mzlab_core::Result<()> {
        if !keep {
            self.0.clear();
        }
        Ok(())
    }
}

pub struct ZipSource {
    file: Mutex<File>,
    len: u64,
    entries: Vec<Entry>,
}

impl ZipSource {
    pub fn open(path: &Path) -> Result<Self, DlError> {
        let mut file = File::open(path).map_err(DlError::io)?;
        let len = file.metadata().map_err(DlError::io)?.len();
        let entries = zipread::list(&mut file, len)
            .map_err(|e| DlError::new("lib.dl.err.catalog", e.key.to_string()))?;
        Ok(Self {
            file: Mutex::new(file),
            len,
            entries,
        })
    }
}

impl Source for ZipSource {
    /// `rel` is a path of the site (`static/librerie/<name>`); the member is `<name>`. Nothing outside that folder is served.
    fn get(&self, rel: &str) -> Result<Vec<u8>, UpdateError> {
        let name = rel.strip_prefix(LIBS_DIR).unwrap_or(rel);
        let miss = || UpdateError {
            key: "update.error.offline",
            detail: name.to_string(),
        };
        let e = self
            .entries
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(miss)?;
        if e.size > MAX_MEMBER {
            return Err(miss());
        }
        let mut f = self.file.lock().unwrap_or_else(|x| x.into_inner());
        let mut sink = Mem(Vec::new());
        zipread::extract(&mut *f, self.len, e, name, &mut sink).map_err(|x| UpdateError {
            key: "update.error.offline",
            detail: x.key.to_string(),
        })?;
        Ok(sink.0)
    }
}

/// Installs every package of the zip. Returns the ids done and the SHA-256 of the zip (shown so the user can compare it with the release page).
/// `lib.dl.err.catalog` = not a readable zip, or no `catalogo.json` of `libraries/2` in it; the others are those of `download_package`.
pub fn install_zip(
    folder: &Folder,
    path: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<(Vec<String>, String), DlError> {
    let src = ZipSource::open(path)?;
    let cat = parse_catalog(
        &src.get(CATALOG)
            .map_err(|e| DlError::new("lib.dl.err.catalog", e.detail))?,
    )?;
    let mut done = Vec::new();
    for pkg in &cat.libraries {
        // only the user turns these on, one by one in the window
        if ["mzlab-expanded-", "msnlib-", "mzlab-gnps-"]
            .iter()
            .any(|p| pkg.id.starts_with(p))
        {
            continue;
        }
        let mut original = pkg.clone();
        original.transport = None;
        download_package(folder, &src, &original, cancel, progress)?;
        done.push(pkg.id.clone());
    }
    let bytes = std::fs::read(path).map_err(DlError::io)?;
    Ok((done, sha256_hex(&bytes)))
}
