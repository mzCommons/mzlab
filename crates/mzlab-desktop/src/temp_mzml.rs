//! A temporary mzML in the temp folder that is deleted when an error leaves its writer: `?` on a failed write would otherwise leave the
//! half-written `mzlab-<pid>-*.mzML` behind. `keep` hands the file over once it is complete. `sweep_stale` removes what a crashed or killed
//! run left (the exit cleanup never ran), so the temp folder does not fill up with converted mzML files.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// `mzlab-<digits>-<anything>.mzML`, `.mzpeak` or `.mgf` (a temporary file of some run, named by its process id).
fn is_run_temp(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("mzlab-") else {
        return false;
    };
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    digits > 0
        && rest[digits..].starts_with('-')
        && [".mzML", ".mzpeak", ".mgf"]
            .iter()
            .any(|e| name.ends_with(e))
}

/// Removes the temporary mzML files of other runs in `dir` that nobody has touched for `older_than` (a running app keeps writing or reading its own);
/// the files of `own_pid` stay. Returns how many went. Errors are ignored: this is housekeeping.
pub(crate) fn sweep_stale(dir: &Path, own_pid: u32, older_than: Duration) -> usize {
    let own = format!("mzlab-{own_pid}-");
    let now = SystemTime::now();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !is_run_temp(&name) || name.starts_with(&own) {
            continue;
        }
        let old = e
            .metadata()
            .ok()
            .filter(|m| m.is_file())
            .and_then(|m| m.modified().ok())
            .is_some_and(|t| now.duration_since(t).is_ok_and(|d| d >= older_than));
        if old && std::fs::remove_file(e.path()).is_ok() {
            n += 1;
        }
    }
    n
}

pub(crate) struct TempMzml(Option<PathBuf>);

impl TempMzml {
    pub(crate) fn new(path: &Path) -> TempMzml {
        TempMzml(Some(path.to_path_buf()))
    }

    /// The file is complete and registered elsewhere: it stays.
    pub(crate) fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for TempMzml {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{sweep_stale, TempMzml};
    use std::time::{Duration, SystemTime};

    #[test]
    fn sweep_removes_old_temp_mzml_of_other_runs_only() {
        let d = tempfile::tempdir().unwrap();
        let old = SystemTime::now() - Duration::from_secs(3 * 86400);
        let mk = |n: &str, t: SystemTime| {
            let f = std::fs::File::create(d.path().join(n)).unwrap();
            f.set_modified(t).unwrap();
        };
        mk("mzlab-111-n1.mzML", old); // a dead run: goes
        mk("mzlab-111-p1.mzpeak", old); // the archive of a dead run: goes
        mk("mzlab-111-p2.mgf", old); // the MGF of a dead run: goes
        mk("mzlab-222-n1.mzML", old); // our own run: stays
        mk("mzlab-111-n2.mzML", SystemTime::now()); // recent: stays
        mk("mzlab-flow.mzML", old); // not the pattern: stays
        mk("notes-111-x.mzML", old); // not ours: stays
        mk("mzlab-111-n3.txt", old); // not an mzML: stays
        assert_eq!(sweep_stale(d.path(), 222, Duration::from_secs(86400)), 3);
        let mut left: Vec<String> = std::fs::read_dir(d.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "mzlab-111-n2.mzML",
                "mzlab-111-n3.txt",
                "mzlab-222-n1.mzML",
                "mzlab-flow.mzML",
                "notes-111-x.mzML"
            ]
        );
    }

    #[test]
    fn the_file_is_removed_on_drop_and_kept_after_keep() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a.mzML"), d.path().join("b.mzML"));
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        drop(TempMzml::new(&a));
        TempMzml::new(&b).keep();
        assert!(!a.exists());
        assert!(b.exists());
    }
}
