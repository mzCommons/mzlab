//! A `.zip` given to the app by path (file dialog, a drop on the window, the command line): its mass-spectrometry files are inflated by
//! `mzlab_core::zipread` into a folder of the system temp dir and registered like the files of a picked folder (docs/agenti/zip-open.md).
//! The same code, hence the same bytes, as `mzlab-cli file unzip` and the page's `.wasm`.

use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

use mzlab_core::error::Error;
use mzlab_core::idxread::ReadAt;
use mzlab_core::pack_read::FileSink;
use mzlab_core::zipread::{self, Limit};

use crate::engine::{Result, State};
use crate::opening;
use crate::zip_back::{self, Zips};

/// The most the kept files may inflate to (`err.zip.tooBig` beyond), as the command's default.
const MAX_BYTES: Limit = Limit::Usual(64 << 30);
/// Folders of earlier runs older than this are removed at the first `.zip` of a run.
const STALE: Duration = Duration::from_secs(24 * 3600);

static COUNT: AtomicU32 = AtomicU32::new(0);

struct Disk(File);

impl ReadAt for Disk {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        let io = |e: std::io::Error| Error::new("err.run.input").with("detail", e);
        self.0.seek(SeekFrom::Start(off)).map_err(io)?;
        self.0.read_exact(buf).map_err(io)
    }
}

/// Files written under a folder, kept only when the CRC matched.
struct Files {
    root: PathBuf,
    cur: Option<(PathBuf, BufWriter<File>)>,
}

fn out(e: impl ToString) -> Error {
    Error::new("err.run.output").with("detail", e)
}

impl FileSink for Files {
    fn exists(&mut self, path: &str) -> Result<bool> {
        Ok(self.root.join(path).exists())
    }
    fn begin(&mut self, path: &str) -> Result<()> {
        let to = self.root.join(path);
        if let Some(d) = to.parent() {
            fs::create_dir_all(d).map_err(out)?;
        }
        self.cur = Some((
            to.clone(),
            BufWriter::with_capacity(1 << 20, File::create(&to).map_err(out)?),
        ));
        Ok(())
    }
    fn write(&mut self, bytes: &[u8]) -> Result<()> {
        match self.cur.as_mut() {
            Some((_, w)) => w.write_all(bytes).map_err(out),
            None => Ok(()),
        }
    }
    fn end(&mut self, keep: bool) -> Result<()> {
        let Some((path, mut w)) = self.cur.take() else {
            return Ok(());
        };
        let flushed = w.flush();
        drop(w);
        if !keep {
            let _ = fs::remove_file(&path);
        }
        flushed.map_err(out)
    }
    fn room(&mut self, need: u64) -> Result<()> {
        mzlab_lettori::open::room(&self.root, need)
    }
}

/// Removes the old folders of `base`'s kind, not the ones a reopened session still reads (`held`).
fn sweep(base: &Path, held: &Zips) {
    let Ok(rd) = fs::read_dir(base.parent().unwrap_or(base)) else {
        return;
    };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|d| d > STALE);
        let used = held
            .keys()
            .any(|root| Path::new(root).starts_with(e.path()));
        if n.starts_with(ZIP_DIR) && e.path() != base && old && !used {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

/// The start of the folder name the members of a `.zip` are unpacked into (inside the system temp dir): the last session names their archive instead.
pub(crate) const ZIP_DIR: &str = "mzlab-zip-";

/// True for a file unpacked from a `.zip` by `pick_zip`.
pub(crate) fn is_unpacked(p: &Path, temp: &Path) -> bool {
    p.strip_prefix(temp)
        .ok()
        .and_then(|r| r.components().next())
        .is_some_and(|c| c.as_os_str().to_string_lossy().starts_with(ZIP_DIR))
}

/// A file of a folder (`(number, name, size)`), or a `.zip` in it that could not be opened.
pub type Listed = std::result::Result<(u32, String, u64), (PathBuf, Error)>;

/// Is the file of this name (its path from the picked folder, with `/`) where a `.zip` is opened? Not inside a dataset folder (`x.d`, `x.raw`), whose files stay
/// together, nor a hidden one (`._x.zip`, `__MACOSX/`).
fn opens(name: &str) -> bool {
    let (folders, base) = name.rsplit_once('/').unwrap_or(("", name));
    let shut = |f: &str| {
        let f = f.to_lowercase();
        f.ends_with(".d") || f.ends_with(".raw") || f.starts_with('.') || f == "__macosx"
    };
    !base.starts_with('.') && !folders.split('/').any(shut)
}

impl State {
    /// `pick_folder` with every `.zip` of the folder replaced by the files it holds, as when it is picked alone.
    pub fn pick_tree(&self, dir: &Path) -> Result<Vec<Listed>> {
        let mut all = Vec::new();
        for (id, name, size) in self.pick_folder(dir)? {
            let zip = dir.parent().unwrap_or(dir).join(&name);
            if !opens(&name) || !opening::is_zip(&zip) {
                all.push(Ok((id, name, size)));
                continue;
            }
            match self.pick_zip(&zip) {
                Ok(v) => all.extend(v.into_iter().map(Ok)),
                Err(e) => all.push(Err((zip, e))),
            }
        }
        Ok(all)
    }

    /// Inflates the `.zip` at `zip` and registers its files: `(number, name, size)`, each named as `zipread::display_name` says (a file of a `.d` folder
    /// from the folder on, any other by its own name). Errors are the `err.zip.*` keys.
    pub fn pick_zip(&self, zip: &Path) -> Result<Vec<(u32, String, u64)>> {
        let base = std::env::temp_dir().join(format!("{ZIP_DIR}{}", std::process::id()));
        // one number per call, taken once: two picks at the same moment must not share (and then remove) a folder
        let mut n = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
        let dir = || {
            self.store
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .data_dir()
        };
        if n == 1 {
            sweep(
                &base,
                &dir().map(|d| zip_back::read(&d)).unwrap_or_default(),
            );
        }
        // a reopened session can hold a folder of an earlier run that had the same process number
        while base.join(n.to_string()).exists() {
            n = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
        }
        let root = base.join(n.to_string());
        let names = unpack(zip, &root)?;
        let picked: Result<Vec<_>> = names
            .iter()
            .map(|name| {
                let (id, p) = self.pick(root.join(name))?;
                Ok((id, zipread::display_name(name), p.size))
            })
            .collect();
        let text = |p: &Path| p.to_string_lossy().into_owned();
        let mut store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        if let Ok(d) = store.data_dir() {
            // without the note the files open all the same: only the last session cannot name the archive
            let _ = zip_back::add(&d, Zips::from([(text(&root), text(zip))]));
        }
        picked
    }
}

/// Inflates the mass-spectrometry files of `zip` under `root`, a folder of their own, and gives their names in the archive. A failure leaves no folder.
pub(crate) fn unpack(zip: &Path, root: &Path) -> Result<Vec<String>> {
    let f = File::open(zip).map_err(|e| {
        Error::new("err.cli.file")
            .with("path", zip.display())
            .with("detail", e)
    })?;
    let len = f.metadata().map_err(out)?.len();
    let mut sink = Files {
        root: root.to_path_buf(),
        cur: None,
    };
    let name = zip.file_name().unwrap_or_default().to_string_lossy();
    let done = zipread::unzip(&mut Disk(f), len, &name, &mut sink, MAX_BYTES, true, false);
    let (entries, plan) = done.inspect_err(|_| {
        let _ = fs::remove_dir_all(root);
    })?;
    Ok(plan.keep.iter().map(|&i| entries[i].name.clone()).collect())
}
