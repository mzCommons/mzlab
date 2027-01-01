//! The file a live Flow run is staged with for a page file: the ready mzML of a maker's file, else the file itself. After a restart the queue is empty although the app
//! still holds the samples of a `.wiff`; staging the bare `.wiff` would leave its `.wiff.scan` and its sample behind, so such a sample is queued again (the cache
//! folder gives back its mzML when the bytes are the same) and the live run takes the mzML the queue makes.

use serde_json::json;
use std::path::{Path, PathBuf};

use crate::conv_queue::dataset_root;
use crate::engine::State;

impl State {
    /// The file of Data whose name on the disk is `name`, and that file or folder: a plan names a maker's run as on the disk (`RUN.raw`), Data lists it as
    /// `RUN.mzML` (`F.diskOf` of the page). None when Data has a file called `name`.
    fn by_disk(&self, name: &str) -> Option<(String, PathBuf)> {
        let mut store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        if store.get(name).is_some() {
            return None;
        }
        let stem = |n: &str| Path::new(n).file_stem().map(|s| s.to_os_string());
        store.entries_kept().into_iter().find_map(|(page, e, _)| {
            let source = dataset_root(&e.nat?.members)?;
            // a Bruker data file kept alone (`X.yep`) is `X.d` to the page and to a plan
            let alone = || {
                source.is_file()
                    && name.to_lowercase().ends_with(".d")
                    && stem(name) == source.file_stem().map(|s| s.to_os_string())
            };
            let same = stem(&page) == stem(name)
                && (source.file_name()? == name
                    || (mzlab_lettori::is_lone_bruker(&source) && alone()));
            same.then_some((page, source))
        })
    }

    /// The name in Data of the file a plan calls `name`; `name` itself when no file has it.
    pub(crate) fn data_name(&self, name: &str) -> String {
        self.by_disk(name).map_or_else(|| name.into(), |f| f.0)
    }

    /// The maker's file or folder on the disk, when `name` is its name there and not the one in Data.
    pub(crate) fn disk_input(&self, name: &str) -> Option<PathBuf> {
        self.by_disk(name).map(|f| f.1)
    }

    /// Queues the maker's file `name` when its mzML is not ready; true when the app holds it as a sample of a maker's file.
    pub(crate) fn conv_ensure(&self, name: &str) -> bool {
        let nat = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .is_some_and(|e| e.nat.is_some());
        if nat && self.conv_ready(name).is_none() {
            let _ = self.conv_add(&json!({ "name": name }));
        }
        nat
    }

    /// What the live run stages for `name`: its ready mzML; a maker's file the queue has not made yet is queued and staged as itself (the queue then claims its
    /// `convert.mzml` job and the run takes the mzML it makes); any other file is the registered file.
    pub(crate) fn held_input(&self, name: &str) -> Option<PathBuf> {
        let name = &self.data_name(name);
        if let Some(p) = self.conv_ready(name) {
            return Some(p);
        }
        self.conv_ensure(name);
        self.store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .map(|e| e.path)
    }
}
