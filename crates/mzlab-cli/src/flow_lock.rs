//! The one-writer lock of a run folder (`flow run`, the desktop runs): an advisory lock on `cache/run.lock`, taken before anything is written and held
//! until the run ends. The system drops it on exit, on a signal and on a crash, so a stale lock cannot exist; the pid in the file only names the owner.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;

#[cfg(test)]
#[path = "flow_lock_tests.rs"]
mod tests;

/// A held lock; dropping it empties the owner note and lets the next run in.
pub(crate) struct RunLock {
    file: File,
}

/// Why a run folder could not be taken.
pub(crate) enum Busy {
    /// Another process runs in it (its pid when it could be read).
    Owner(Option<u32>),
    /// The lock file cannot be opened or written.
    Io(std::io::Error),
}

impl RunLock {
    /// Takes the lock of `work` without waiting. A note left by a run that ended without clearing it is reported in the `Ok` text.
    pub(crate) fn take(work: &Path) -> Result<(RunLock, Option<String>), Busy> {
        let dir = work.join("cache");
        std::fs::create_dir_all(&dir).map_err(Busy::Io)?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("run.lock"))
            .map_err(Busy::Io)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                let mut text = String::new();
                let _ = file.read_to_string(&mut text);
                return Err(Busy::Owner(text.trim().parse().ok()));
            }
            // a WASI build has no file locks: its run folder is one process's own
            Err(TryLockError::Error(e)) if e.kind() == std::io::ErrorKind::Unsupported => {}
            Err(TryLockError::Error(e)) => return Err(Busy::Io(e)),
        }
        sweep_parts(work);
        let mut old = String::new();
        let _ = file.read_to_string(&mut old);
        let left = old.trim().parse::<u32>().ok().map(|p| {
            format!("lock of process {p} was left by a run that did not end cleanly; it is released, taking the folder")
        });
        let note = file
            .set_len(0)
            .and_then(|_| file.rewind())
            .and_then(|_| write!(file, "{}", pid()))
            .and_then(|_| file.flush());
        note.map_err(Busy::Io)?;
        Ok((RunLock { file }, left))
    }
}

/// Removes the `NAME.PID.part` files a killed run left in the folder, and the `NAME.PID.mzidx.scratch` an index step keeps beside its part while it writes;
/// the lock is ours, so no live run owns one (a part of a step is written and renamed inside the lock).
pub(crate) fn sweep_parts(work: &Path) {
    let Ok(dir) = std::fs::read_dir(work) else {
        return;
    };
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let stem = name
            .strip_suffix(".part")
            .or_else(|| name.strip_suffix(".mzidx.scratch"));
        // NAME.PID, or NAME.PID.N when the first name was taken (`emit::new_part`)
        let stale = stem.is_some_and(|s| {
            s.rsplit_once('.')
                .is_some_and(|(_, pid)| !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
        });
        if stale && e.path().is_file() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

impl Drop for RunLock {
    fn drop(&mut self) {
        let _ = self.file.set_len(0);
        let _ = self.file.unlock();
    }
}

/// The refusal of a second run on the folder: the code, the message and the hint that names the owner.
pub(crate) const NOT_WRITABLE: &str = "--out must be a folder that can be written";

pub(crate) fn busy_error(work: &Path, b: Busy) -> (Error, String, String) {
    match b {
        Busy::Owner(pid) => {
            let who = pid.map_or("another process".to_string(), |p| format!("process {p}"));
            (
                Error::new("err.cli.run.busy").with("path", work.display()),
                format!("{}: a run is already writing in this folder", work.display()),
                format!("owned by {who}; wait for it to end or give another --out (the lock is released when that run ends or dies)"),
            )
        }
        Busy::Io(e) => {
            let err = crate::emit::output_error(&work.join("cache").join("run.lock"), e);
            let said = crate::error_text::human_error(&err);
            (err, said, NOT_WRITABLE.to_string())
        }
    }
}

/// Writes an output of a step whole (temporary name, then rename): a run that dies leaves the old file or none, never half of one.
pub(crate) fn put(path: &Path, bytes: impl AsRef<[u8]>) -> mzlab_core::error::Result<()> {
    crate::emit::save(path, bytes.as_ref())
}

/// A file name holds 255 bytes on the usual file systems; an index step names its scratch after its part, 9 bytes longer (`.mzidx.scratch`).
const PART_MAX: usize = 240;

/// The name a streamed output is written under until it is whole: `NAME.PID.part`, NAME cut when the whole would not fit.
pub(crate) fn part_of(path: &Path) -> PathBuf {
    let tail = format!(".{}.part", pid());
    let name = path.file_name().unwrap_or_default();
    let text = name.to_string_lossy();
    if text.len() + tail.len() <= PART_MAX {
        let mut n = path.as_os_str().to_os_string();
        n.push(tail);
        return PathBuf::from(n);
    }
    // a digest of the whole name, so two long names that start alike keep two parts
    let mark = &mzlab_core::budget::sha256_hex(name.as_encoded_bytes())[..8];
    let mut end = PART_MAX - tail.len() - mark.len() - 1;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    path.with_file_name(format!("{}~{mark}{tail}", &text[..end]))
}

/// Moves a finished `part` onto `path`, or removes it when `done` failed; hands `done` back.
pub(crate) fn finish_part<T>(
    part: &Path,
    path: &Path,
    done: mzlab_core::error::Result<T>,
) -> mzlab_core::error::Result<T> {
    let done = done.and_then(|v| {
        mzlab_core::partial::settle(|| std::fs::rename(part, path))
            .map(|_| v)
            .map_err(|e| crate::emit::output_error(path, e))
    });
    if done.is_err() {
        let _ = std::fs::remove_file(part);
    }
    done
}

/// The process number, 0 where the platform has no processes (the WASI build).
pub(crate) fn pid() -> u32 {
    #[cfg(target_family = "wasm")]
    return 0;
    #[cfg(not(target_family = "wasm"))]
    std::process::id()
}
