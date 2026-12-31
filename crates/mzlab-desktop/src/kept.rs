//! Indexes kept between runs of the app. A cold start empties the session, but the `.mzidx` of an mzML goes to `<index folder>-kept/` instead of
//! being deleted (its note `<name>.keep` waits there from the build: who built it, and the `missing` of the answer); `lr_index` of a file whose kept index was built from that very file (size and probe, `Index::built_from`), by this version of the
//! engine with this memory budget, takes it back and builds nothing. The folder has a size cap (least recently used first) and `lr_kept` empties it.
//! A sample of a maker's file has no single source file: its note holds a fingerprint of the dataset instead (`kept_nat.rs`).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use mzlab_cli::idx_cache::store as idx_store;
use mzlab_core::Result;
use serde_json::{json, Value};

use crate::engine::State;
use crate::rpc::{map_file, text, Answer};

/// Most bytes the kept indexes may hold after a cold start: the least recently used go first.
pub const KEPT_CAP: u64 = 4 << 30;

/// The index used last may be longer than the cap, up to this: one file of several GB takes minutes to index, and its index can be twice as long as the file.
pub const KEPT_ONE: u64 = 16 << 30;

/// An index over the cap stays only while the disk has this many times its length free.
const FREE_TIMES: u64 = 2;

/// What a kept index belongs to: an mzML (checked against the file itself) or a maker's sample (the fingerprint of its dataset).
enum Source {
    File(PathBuf),
    Native(String),
}

/// What an index must have been built by to be taken back: index format, engine version, memory budget of this computer.
fn stamp() -> String {
    format!(
        "f{}-e{}-b{}",
        mzlab_core::idx_newer::VERSION_MAX,
        env!("CARGO_PKG_VERSION"),
        mzlab_core::budget_auto::native_index_budget()
    )
}

/// The note of an index, beside its place in the kept folder: who built it and the `missing` of its `lr_index` answer.
fn note_of(index: &Path) -> PathBuf {
    index.with_extension("keep")
}

/// What the note of a kept index says about its build: the `missing` and `cause` of the answer, and the fingerprint of a maker's sample (empty for an mzML).
pub(crate) struct Note {
    pub missing: u64,
    pub cause: String,
    pub print: String,
    pub short: u64,
}

/// `stamp TAB missing TAB cause TAB fingerprint TAB short`; the first notes had only `stamp SPACE missing`.
fn write_note(index: &Path, missing: u64, cause: &str, print: &str, short: u64) {
    let _ = std::fs::write(
        note_of(index),
        format!("{}\t{missing}\t{cause}\t{print}\t{short}", stamp()),
    );
}

fn read_note(index: &Path) -> Option<Note> {
    let t = std::fs::read_to_string(note_of(index)).ok()?;
    let mut f = t.trim_end_matches('\n').splitn(5, '\t');
    let (who, rest) = match (f.next()?, f.next()) {
        (w, Some(m)) => (w, m),
        (w, None) => w.trim().split_once(' ')?,
    };
    let (cause, print) = (f.next().unwrap_or(""), f.next().unwrap_or(""));
    let short = f.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    if who != stamp() {
        return None;
    }
    Some(Note {
        missing: rest.parse().ok()?,
        cause: cause.into(),
        print: print.into(),
        short,
    })
}

fn drop_pair(index: &Path) {
    let _ = std::fs::remove_file(idx_store::sum_of(index));
    let _ = std::fs::remove_file(index);
    let _ = std::fs::remove_file(note_of(index));
}

/// `(index, bytes, last use)` of every index in the kept folder.
fn kept_list(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "mzidx"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.path(), m.len(), m.modified().ok()?))
        })
        .collect()
}

/// Removes the least recently used indexes of `dir` until at most `cap` bytes are left; the last one used may alone be longer, up to `one`. Answers the bytes left.
pub(crate) fn trim(dir: &Path, cap: u64, one: u64) -> u64 {
    let mut all = kept_list(dir);
    all.sort_by_key(|x| std::cmp::Reverse(x.2));
    let mut held = 0u64;
    for (i, (p, size, _)) in all.into_iter().enumerate() {
        if held + size > cap && (i > 0 || size > one) {
            drop_pair(&p);
        } else {
            held += size;
        }
    }
    held
}

impl State {
    fn kept_dir(&self) -> Result<PathBuf> {
        let dir = &self.indexer()?.dir;
        let mut name = dir.file_name().unwrap_or_default().to_os_string();
        name.push("-kept");
        Ok(dir.with_file_name(name))
    }

    /// `lr_index` through the kept indexes: the kept one when it belongs to this file (or to this dataset, for a maker's sample), else the build; a built index gets its note.
    pub(crate) fn lr_index_kept(&self, name: &str) -> Result<Answer> {
        let e = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name);
        // the fingerprint of a maker's sample is taken before the build: a member that changes during it fails the match later
        let source = match e.as_ref() {
            Some(e) => match &e.nat {
                Some(nat) => crate::kept_nat::fingerprint(nat).map(Source::Native),
                None => Some(Source::File(e.path.clone())),
            },
            None => None,
        };
        let index = self.indexer()?.path(name)?;
        let dir = self.kept_dir()?;
        let note = dir.join(index.file_name().unwrap_or_default());
        if let Some(a) = source
            .as_ref()
            .and_then(|s| self.kept_take(name, s, &index))
        {
            return Ok(a);
        }
        if let Some(a) = match &source {
            Some(Source::File(path)) => self.cli_take(name, path, &index),
            _ => None,
        } {
            return Ok(a);
        }
        let _ = std::fs::remove_file(note_of(&note));
        let out = self.lr_index(name)?;
        if let (Some(source), Answer::Text(t)) = (&source, &out) {
            let j = serde_json::from_str::<Value>(t).unwrap_or(Value::Null);
            if let (Some(m), Ok(())) = (j["missing"].as_u64(), std::fs::create_dir_all(&dir)) {
                let print = if let Source::Native(p) = source {
                    p.as_str()
                } else {
                    ""
                };
                let short = j["short"].as_u64().unwrap_or(0);
                write_note(&note, m, j["cause"].as_str().unwrap_or(""), print, short);
            }
        }
        Ok(out)
    }

    /// The kept index of `name` moved back beside the others when it was built from `source` as it is now; a kept index of another file is removed.
    fn kept_take(&self, name: &str, source: &Source, index: &Path) -> Option<Answer> {
        let t0 = std::time::Instant::now();
        let kept = self.kept_dir().ok()?.join(index.file_name()?);
        if !kept.exists() {
            return None;
        }
        let same = || -> Option<Note> {
            let note = read_note(&kept)?;
            let (r, n) = map_file(&kept).ok()?;
            let ix = mzlab_core::idxread::Index::open_lean(r, n).ok()?;
            let ok = match source {
                Source::File(path) => {
                    let mut f = std::fs::File::open(path).ok()?;
                    let size = f.metadata().ok()?.len();
                    ix.built_from(&mut f, size).ok()?
                }
                Source::Native(print) => note.print == *print,
            };
            ok.then_some(note)
        };
        let note = same(); // the map of the kept file is closed here: a mapped file cannot be renamed on Windows
        self.drop_lr_index(name);
        let Some(note) = note.filter(|_| std::fs::rename(&kept, index).is_ok()) else {
            drop_pair(&kept);
            return None;
        };
        // `kept`: the evidence that nothing was built (the page logs it)
        Some(Answer::Text(
            json!({ "ms": t0.elapsed().as_millis() as u64, "missing": note.missing, "cause": note.cause, "short": note.short, "kept": true }).to_string(),
        ))
    }

    /// An index `mzlab-cli --cache app` wrote for this mzML (an entry named by the SHA-256 of the file, `idx_store`) copied to `index`, when its checksum
    /// holds and it was built from the file as it is now. Looked for only when the folder holds entries of this engine (the file is hashed to name it).
    fn cli_take(&self, name: &str, source: &Path, index: &Path) -> Option<Answer> {
        let t0 = std::time::Instant::now();
        let dir = self.kept_dir().ok()?;
        let tail = idx_store::current_tail();
        let any = std::fs::read_dir(&dir).ok()?.flatten().any(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.ends_with(&tail) && n.as_bytes().get(64) == Some(&b'-')
        });
        let entry = dir.join(idx_store::entry_name(
            &idx_store::sha256(source).filter(|_| any)?,
            "",
        ));
        if !idx_store::is_sound(&entry) {
            return None;
        }
        let mut f = std::fs::File::open(source).ok()?;
        let size = f.metadata().ok()?.len();
        let (r, n) = map_file(&entry).ok()?;
        let built = mzlab_core::idxread::Index::open_lean(r, n)
            .ok()?
            .built_from(&mut f, size)
            .ok()?;
        if !built {
            return None;
        }
        self.drop_lr_index(name);
        let _ = std::fs::remove_file(index);
        // a copy, never a link: what the page writes to its index must not reach the store
        std::fs::copy(&entry, index).ok()?;
        if let Ok(f) = std::fs::File::options().write(true).open(&entry) {
            let _ = f.set_modified(SystemTime::now());
        }
        // an mzML index of the CLI loses no scans: the same `missing` as its own build (0)
        Some(Answer::Text(
            json!({ "ms": t0.elapsed().as_millis() as u64, "missing": 0, "cause": "", "kept": true }).to_string(),
        ))
    }

    /// A cold start (`lr_clear` with `keep`): the indexes with a note of this engine go to the kept folder, dated now; the cap then trims the folder.
    /// Answers the names it kept: `lr_clear` removes the others.
    pub(crate) fn keep_indexes(&self) -> Vec<String> {
        let (Ok(b), Ok(dir)) = (self.indexer(), self.kept_dir()) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        if std::fs::create_dir_all(&dir).is_ok() {
            for (name, _) in crate::rpc::index_list(&b) {
                let Ok(index) = b.path(&name) else { continue };
                let Some(to) = index.file_name().map(|f| dir.join(f)) else {
                    continue;
                };
                if read_note(&to).is_some() && std::fs::rename(&index, &to).is_ok() {
                    if let Ok(f) = std::fs::File::options().write(true).open(&to) {
                        let _ = f.set_modified(SystemTime::now());
                    }
                    names.push(name);
                }
            }
            let longest = kept_list(&dir).iter().map(|x| x.1).max().unwrap_or(0);
            let room = mzlab_lettori::open::room(&dir, longest.saturating_mul(FREE_TIMES)).is_ok();
            trim(&dir, KEPT_CAP, if room { KEPT_ONE } else { KEPT_CAP });
        }
        // a note without its index (the index was replaced, removed or not kept) is of no use
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for p in rd.flatten().map(|e| e.path()) {
                if p.extension().is_some_and(|x| x == "keep") && !p.with_extension("mzidx").exists()
                {
                    let _ = std::fs::remove_file(p);
                }
            }
        }
        names
    }

    /// The indexes at `lr_clear`: a cold start (`keep`) moves what it can to the kept folder, a full reset empties that folder too, the reset
    /// «Files» leaves it; every index still beside the session's then goes. Answers the text of `lr_clear`: `{"kept": n}` when indexes were kept.
    pub(crate) fn clear_indexes(&self, p: &Value) -> Result<String> {
        let mut out = String::from("{}");
        if p["keep"].as_bool().unwrap_or(false) {
            let n = self.keep_indexes().len();
            if n > 0 {
                out = json!({ "kept": n }).to_string();
            }
        } else if p["scope"].is_null() {
            self.lr_kept(&json!({ "clear": true }))?;
        }
        let b = self.indexer()?;
        for (name, _) in crate::rpc::index_list(&b) {
            b.remove(&name);
        }
        Ok(out)
    }

    /// `lr_kept {clear?}`: `{bytes, n, cap}` of the kept indexes, after emptying the folder when `clear` is true.
    pub(crate) fn lr_kept(&self, p: &Value) -> Result<Answer> {
        let dir = self.kept_dir()?;
        if p["clear"].as_bool().unwrap_or(false) {
            let _ = std::fs::remove_dir_all(&dir);
        }
        let all = kept_list(&dir);
        text(json!({ "bytes": all.iter().map(|x| x.1).sum::<u64>(), "n": all.len(), "cap": KEPT_CAP }).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cap_removes_the_least_recently_used() {
        let dir = tempfile::tempdir().unwrap();
        let at = |s: u64| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(s);
        for (name, age) in [("old", 100), ("mid", 200), ("new", 300)] {
            let p = dir.path().join(format!("{name}.mzidx"));
            std::fs::write(&p, [0u8; 10]).unwrap();
            std::fs::write(note_of(&p), "x").unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(at(age)).unwrap();
        }
        assert_eq!(trim(dir.path(), 25, 25), 20);
        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        left.sort();
        assert_eq!(left, ["mid.keep", "mid.mzidx", "new.keep", "new.mzidx"]);
        // the last one used may be longer than the cap, not longer than its own limit; the others go
        assert_eq!(trim(dir.path(), 5, 10), 10);
        assert!(dir.path().join("new.mzidx").exists() && !dir.path().join("mid.keep").exists());
        assert_eq!(trim(dir.path(), 5, 9), 0);
    }
}
