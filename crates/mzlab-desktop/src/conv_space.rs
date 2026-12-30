//! The room the converted mzML take (`conv_queue.rs`): a file that leaves the list takes its copy with it, «Forget everything» empties the
//! folder, a start and a quit trim it to a cap, and no conversion starts on a disk that it would leave nearly full.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Most bytes of converted mzML kept from one run of the app to the next: the least recently converted go first.
const CAP: u64 = 4 << 30;

/// Disk a conversion leaves free beyond the mzML itself, for the system and for the indexes.
const SPARE: u64 = if cfg!(test) { 0 } else { 5 << 30 }; // a test never depends on how full the disk of the machine is

fn size(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Removes the output folders of `base` that a killed run left half-written (no `.stamp`), then the oldest ones over `cap` bytes.
fn trim(base: &Path, cap: u64) {
    let mut whole: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
    for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let dir = e.path();
        if !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        match std::fs::metadata(dir.join(".stamp")).and_then(|m| m.modified()) {
            Ok(t) => whole.push((t, size(&dir), dir)),
            Err(_) => {
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }
    whole.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut kept = 0u64;
    for (_, bytes, dir) in whole {
        kept = kept.saturating_add(bytes);
        if kept > cap {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// At a start and at a quit, when nothing reads the folder.
pub(super) fn tidy(base: &Path) {
    trim(base, CAP);
}

/// Refuses a conversion that would fill the disk: an mzML of up to twice the bytes of its source, and `SPARE` left after it.
pub(super) fn room(out: &Path, source: u64) -> std::result::Result<(), String> {
    if out.join(".stamp").is_file() {
        return Ok(()); // already converted: nothing new is written
    }
    let need = source.saturating_mul(2).saturating_add(SPARE);
    mzlab_lettori::open::room(out, need).map_err(|_| {
        format!(
            "Not converted to mzML: the disk is nearly full ({} GB free needed). Free some space and load the file again.",
            need.div_ceil(1 << 30)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(base: &Path, name: &str, age: Option<u64>) -> PathBuf {
        let dir = base.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.mzML"), [0u8; 10]).unwrap();
        if let Some(secs) = age {
            std::fs::write(dir.join(".stamp"), "").unwrap();
            let f = std::fs::File::options()
                .write(true)
                .open(dir.join(".stamp"))
                .unwrap();
            f.set_modified(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs))
                .unwrap();
        }
        dir
    }

    #[test]
    fn half_written_and_oldest_folders_go() {
        let d = tempfile::tempdir().unwrap();
        let old = folder(d.path(), "old", Some(100));
        let new = folder(d.path(), "new", Some(200));
        let half = folder(d.path(), "half", None);
        trim(d.path(), 15);
        assert!(new.is_dir() && !old.exists() && !half.exists());
    }

    #[test]
    fn a_disk_too_small_refuses_only_a_new_conversion() {
        let d = tempfile::tempdir().unwrap();
        let done = folder(d.path(), "done", Some(100));
        assert!(room(&done, 1 << 60).is_ok());
        assert!(room(&d.path().join("next"), 1 << 60)
            .unwrap_err()
            .contains("disk is nearly full"));
    }
}
