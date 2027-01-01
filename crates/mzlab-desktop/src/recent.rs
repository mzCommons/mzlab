//! The files and folders the app opened last (`recent.json` of the data folder), newest first, at most `CAP`. Pure rules and a small file: no window
//! system here. A group opened together (one dialog, one drop) is ONE entry; the page gets labels and a `missing` flag, never a full path.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Entries kept; the oldest one falls off.
pub const CAP: usize = 12;
const FILE: &str = "recent.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// One data file, or several opened together.
    File,
    /// A dataset folder (an Agilent `.D`) or a folder the app was pointed at.
    Folder,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Sorted, so the same set of files is the same entry whatever the order they came in.
    #[serde(with = "crate::path_text::list")]
    pub paths: Vec<PathBuf>,
    pub kind: Kind,
    /// Seconds since 1970 of the last opening.
    pub opened: u64,
}

/// What the page sees of an entry: no path.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct View {
    pub i: usize,
    /// Opaque identity for this app run, independent of the position and display label.
    pub token: String,
    /// The file name, or `N files from <folder>` (`n` > 1: the page builds the words from `name`, `n` and `parent`).
    pub name: String,
    pub n: usize,
    pub parent: String,
    /// In how many folders the files are: with more than one, `parent` (of the first file) does not name them all.
    pub folders: usize,
    pub kind: Kind,
    pub opened: u64,
    pub missing: bool,
}

impl View {
    /// Keep the identity seen when the native menu was drawn, even if the list changes.
    pub fn menu_id(&self) -> String {
        format!("recent.open.{}.{}", self.i, self.token)
    }
}

pub fn menu_selection(id: &str) -> Option<(usize, &str)> {
    let (index, token) = id.strip_prefix("recent.open.")?.split_once('.')?;
    Some((index.parse().ok()?, token))
}

#[derive(Default, Debug)]
pub struct Recent {
    list: Vec<Entry>,
}

fn last(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string_lossy().into_owned())
}

// Keep paths private. The same process key is used after each reload of recent.json.
fn token(paths: &[PathBuf]) -> String {
    use std::hash::{BuildHasher, RandomState};
    use std::sync::LazyLock;
    static KEY: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    format!("{:016x}", KEY.hash_one(paths))
}

impl Recent {
    /// What a previous run left; a missing or damaged file is an empty list (a list of recents is never worth an error).
    pub fn load(dir: &Path) -> Recent {
        let list: Vec<Entry> = std::fs::read(dir.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Recent {
            list: list
                .into_iter()
                .filter(|e| !e.paths.is_empty())
                .take(CAP)
                .collect(),
        }
    }

    /// Written whole or not at all (a temp file renamed over the old one).
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(
            &tmp,
            serde_json::to_vec(&self.list).map_err(std::io::Error::other)?,
        )?;
        std::fs::rename(&tmp, dir.join(FILE))
    }

    /// Puts what was just opened first; the same set of paths is moved, not doubled; more than `CAP` drops the oldest.
    pub fn add(&mut self, mut paths: Vec<PathBuf>, kind: Kind, now: u64) {
        paths.sort();
        paths.dedup();
        if paths.is_empty() {
            return;
        }
        self.list.retain(|e| e.paths != paths);
        self.list.insert(
            0,
            Entry {
                paths,
                kind,
                opened: now,
            },
        );
        self.list.truncate(CAP);
    }

    /// The entries for the page; `exists` says whether a path is still on the disk (a group is missing when any of its files is).
    pub fn view(&self, exists: &dyn Fn(&Path) -> bool) -> Vec<View> {
        self.list
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let first = &e.paths[0];
                let parent = first.parent().map(last).unwrap_or_default();
                let name = if e.paths.len() == 1 {
                    last(first)
                } else {
                    String::new()
                };
                View {
                    i,
                    token: token(&e.paths),
                    name,
                    n: e.paths.len(),
                    parent,
                    folders: e
                        .paths
                        .iter()
                        .map(|p| p.parent())
                        .collect::<HashSet<_>>()
                        .len(),
                    kind: e.kind,
                    opened: e.opened,
                    missing: !e.paths.iter().all(|p| exists(p)),
                }
            })
            .collect()
    }

    /// The paths of entry `i`, to open them again.
    pub fn paths(&self, i: usize) -> Option<&[PathBuf]> {
        self.list.get(i).map(|e| e.paths.as_slice())
    }

    /// A second opening can reorder the list between the page lookup and the command.
    pub fn selected(&self, i: usize, expected: Option<&str>) -> Option<&[PathBuf]> {
        self.paths(i)
            .filter(|paths| expected.is_none_or(|id| token(paths) == id))
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
