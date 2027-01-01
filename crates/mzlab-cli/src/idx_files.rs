//! The three files of a cache entry (the index, its checksum, its record of completeness) are renamed into place one after the other, so one writer
//! of a folder works at a time: two writers of one entry with different bytes (two copies of a file share it) would leave them of different indexes.

use std::fs::File;
use std::path::{Path, PathBuf};

use super::{sum, sum_of, sweep, tmp_in};

/// Runs `f` while no other thread or process writes the entries of `dir`. A folder that takes no lock (some network shares) runs it at once.
pub(crate) fn alone<R>(dir: &Path, f: impl FnOnce() -> R) -> R {
    let _held = std::fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".lock"))
        .and_then(|file| file.lock().map(|()| file));
    f()
}

/// What `read` finds of an entry; when that is a failure, what it finds once no writer is between two of its renames.
pub(crate) fn settled<T, E>(dir: &Path, mut read: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    read().or_else(|_| alone(dir, read))
}

/// `idx` copied to `entry` with its checksum and, when there is one, the record of its completeness: each renamed into place whole, and all of them
/// while no other writer is at work.
pub(crate) fn keep(
    dir: &Path,
    idx: &Path,
    entry: &Path,
    text: Option<&str>,
) -> std::io::Result<()> {
    sweep(dir);
    let (tmp, tmp_sum) = (tmp_in(dir), tmp_in(dir));
    let _held = [&tmp, &tmp_sum].map(|p| mzlab_core::partial::track(p));
    let made = std::fs::copy(idx, &tmp)
        .and_then(|_| sum::sum(File::open(&tmp)?))
        .and_then(|sum| std::fs::write(&tmp_sum, sum))
        .and_then(|_| {
            alone(dir, || {
                std::fs::rename(&tmp_sum, sum_of(entry))
                    .and_then(|_| std::fs::rename(&tmp, entry))
                    .and_then(|_| text.map_or(Ok(()), |t| record(dir, entry, t)))
            })
        });
    if made.is_err() {
        let _ = (std::fs::remove_file(&tmp), std::fs::remove_file(&tmp_sum));
    }
    made
}

/// The record of completeness of `entry`.
pub(super) fn side_of(entry: &Path) -> PathBuf {
    PathBuf::from(format!("{}.partial", entry.display()))
}

pub(super) fn known_of(entry: &Path) -> Option<crate::partial_read::Known> {
    let text = std::fs::read_to_string(side_of(entry)).ok()?;
    crate::partial_read::from_text(&text)
}

/// `text` written as the record of `entry`, renamed into place whole.
fn record(dir: &Path, entry: &Path, text: &str) -> std::io::Result<()> {
    let tmp = tmp_in(dir);
    let made = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, side_of(entry)));
    if made.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    made
}

#[cfg(test)]
#[path = "idx_files_tests.rs"]
mod tests;
