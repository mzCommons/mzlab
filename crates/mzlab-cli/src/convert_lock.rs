//! One `file convert` at a time in an output folder: the runs share `FOLDER/.convert` (the cache, whose save drops the files of entries the run did
//! not use, and the table of names), so a run beside another one lost its files. A second run waits its turn; the system drops the lock when a
//! process ends, however it ends.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::stop;
use crate::Outcome;

const NAME: &str = "lock";

struct FolderLock {
    path: PathBuf,
    _file: File,
}

/// Whether `file` is still the one at `path`: a run that was refused removes the lock file with its empty work folder, and a waiting run must not
/// keep a lock on a file nobody else can see.
fn still_at(file: &File, path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let id = |m: std::fs::Metadata| (m.dev(), m.ino());
        match (file.metadata(), std::fs::metadata(path)) {
            (Ok(a), Ok(b)) => id(a) == id(b),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        path.exists()
    }
}

impl FolderLock {
    /// Takes the lock of the work folder `work`, waiting while another run holds it; `Ok(None)` when `given_up` answers true meanwhile.
    fn take(work: &Path, given_up: impl Fn() -> bool) -> std::io::Result<Option<Self>> {
        let path = work.join(NAME);
        let mut told = false;
        let mut failed = 0;
        loop {
            if given_up() {
                return Ok(None);
            }
            let opened = std::fs::create_dir_all(work).and_then(|_| {
                OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .open(&path)
            });
            let file = match opened {
                Ok(f) => f,
                // the folder or the file may be going away under this run: tried again, a few times
                Err(e) if failed >= 50 => return Err(e),
                Err(_) => {
                    failed += 1;
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
            };
            match file.try_lock() {
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => {
                    if !told {
                        crate::said::say("note: waiting for another conversion into this folder");
                        told = true;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                // a WASI build has no file locks: its folder is one process's own
                Err(TryLockError::Error(e)) if e.kind() == std::io::ErrorKind::Unsupported => {}
                Err(TryLockError::Error(e)) => return Err(e),
            }
            if still_at(&file, &path) {
                return Ok(Some(Self { path, _file: file }));
            }
        }
    }
}

impl Drop for FolderLock {
    fn drop(&mut self) {
        // a run that wrote nothing leaves no lock file either, so its empty folders can go
        let alone = self
            .path
            .parent()
            .and_then(|d| std::fs::read_dir(d).ok())
            .is_some_and(|d| d.flatten().all(|e| e.file_name().to_str() == Some(NAME)));
        if alone {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// The folders of a run, and its turn in them: dropped, the work folder goes when it is still empty (a run refused before its first conversion),
/// and so does an output folder that this run made. `remove_dir` never takes a folder that holds something.
pub(super) struct Folders {
    work: PathBuf,
    made_out: Option<PathBuf>,
    lock: Option<FolderLock>,
}

impl Drop for Folders {
    fn drop(&mut self) {
        // the lock file first: the work folder is empty only without it
        drop(self.lock.take());
        if std::fs::remove_dir(&self.work).is_ok()
            && let Some(out) = &self.made_out
        {
            let _ = std::fs::remove_dir(out);
        }
    }
}

/// The work folder `work` (inside `out`), taken for this run alone, or the failure that says `out` cannot be written.
pub(super) fn make_work(work: &Path, out: &Path) -> Result<Folders, Outcome> {
    let failed = |e| Outcome::fail_error(&crate::emit::output_error(out, e));
    let made_out = (!out.exists()).then(|| out.to_path_buf());
    std::fs::create_dir_all(work).map_err(failed)?;
    let mut folders = Folders {
        work: work.to_path_buf(),
        made_out,
        lock: None,
    };
    folders.lock = match FolderLock::take(work, stop::is_up).map_err(failed)? {
        Some(l) => Some(l),
        None => return Err(stop::cancelled()),
    };
    // the lock is ours: a half file here was left by a run that was killed (`kill -9`, the power)
    crate::flow_out::lock::sweep_parts(work);
    crate::flow_out::lock::sweep_parts(&work.join("cache"));
    Ok(folders)
}
