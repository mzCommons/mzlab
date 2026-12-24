//! The paths the user dropped on the window. The native drop event (`WindowEvent::DragDrop`) notes them here and `register_paths` takes only a
//! path found here, once: a script in the window cannot register a path of its choosing and read it through `mzlab://localhost/file` (S1 of the
//! security study). Tests of the real window give their files with `MZLAB_TEST_DROPPED` (paths split like `PATH`), as if dropped at start.

use crate::path_text::real;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Default)]
pub struct Dropped(Mutex<HashSet<PathBuf>>);

impl Dropped {
    /// The set at start: empty, or the paths of `MZLAB_TEST_DROPPED`.
    pub fn from_env() -> Self {
        let d = Self::default();
        if let Some(v) = std::env::var_os("MZLAB_TEST_DROPPED") {
            d.note(std::env::split_paths(&v));
        }
        d
    }

    /// The paths of one native drop.
    pub fn note(&self, paths: impl IntoIterator<Item = PathBuf>) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(paths.into_iter().map(real));
    }

    /// The asked paths that were dropped, each removed from the set; any other is left out.
    pub fn take(&self, asked: Vec<String>) -> Vec<PathBuf> {
        let mut set = self.0.lock().unwrap_or_else(|e| e.into_inner());
        asked
            .into_iter()
            .filter_map(|a| {
                // the page has the text of the path
                let p = set.iter().find(|p| p.to_string_lossy() == *a)?.clone();
                set.take(&p)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_never_dropped_is_refused() {
        let d = Dropped::default();
        assert!(d.take(vec!["/home/u/.ssh/id_ed25519".into()]).is_empty());
        d.note([PathBuf::from("/data/a.mzML")]);
        assert!(d.take(vec!["/data/b.mzML".into()]).is_empty());
    }

    #[test]
    fn a_dropped_path_registers_once() {
        let d = Dropped::default();
        d.note([PathBuf::from("/data/a.mzML"), PathBuf::from("/data/b.raw")]);
        let got = d.take(vec![
            "/data/a.mzML".into(),
            "/etc/passwd".into(),
            "/data/b.raw".into(),
        ]);
        assert_eq!(
            got,
            [PathBuf::from("/data/a.mzML"), PathBuf::from("/data/b.raw")]
        );
        assert!(d.take(vec!["/data/a.mzML".into()]).is_empty());
    }
}
