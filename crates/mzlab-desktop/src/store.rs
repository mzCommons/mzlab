//! The files of the student and the notebook between two runs of the app: the page's archive (`archivio.js` in the browser, OPFS and IndexedDB) for the
//! native engine. A file is KNOWN BY NAME and stays where it is on the disk (no copy of a 2 GB mzML); only what the app makes itself (the mzML converted
//! from a native sample, a file sent as bytes) is copied into `files/`. `files.json` keeps name → path, size and date; `kv.json` the notebook; the indexes
//! live in the index folder of the app (`idxbuild.rs`), and an index is dropped when its file changes. A sample of a maker's file (`.raw`, `.wiff` +
//! `.wiff.scan`, a `.D` folder) is an entry with `nat`: its members stay where they are, the size and the date are the ones of all of them.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::path_text::real;
use mzlab_core::Error;
use serde_json::{json, Value};

const MOLECULES_FILE: &str = "molecules.json";
const EMPTY_MOLECULES: &str = "{\"schema\":\"molecules/1\",\"molecules\":[]}";

pub type Result<T> = std::result::Result<T, Error>;

impl Store {
    /// Where `files.json`, `kv.json` and the files made by the app are. Reads what a previous run left.
    pub fn set_dir(&mut self, dir: PathBuf) {
        self.dir = Some(dir);
        self.loaded = false;
        self.files.clear();
        self.kv.clear();
        (
            self.notice,
            self.kv_blocked,
            self.files_notice,
            self.files_blocked,
        ) = (None, None, None, None);
    }

    fn dir(&mut self) -> PathBuf {
        self.dir
            .get_or_insert_with(|| std::env::temp_dir().join("mzlab-data"))
            .clone()
    }

    /// The data folder of the app (created when needed): where the files of the app and the key file of the assistant live.
    pub fn data_dir(&mut self) -> Result<PathBuf> {
        let d = self.dir();
        std::fs::create_dir_all(&d).map_err(|e| io_error(&e))?;
        Ok(d)
    }

    /// The folder of the files made by the app (created when needed).
    pub fn own_dir(&mut self) -> Result<PathBuf> {
        let d = self.dir().join("files");
        std::fs::create_dir_all(&d).map_err(|e| io_error(&e))?;
        Ok(d)
    }

    fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let dir = self.dir();
        let m = match read_json_object(&dir, "files.json") {
            Ok(m) => m.unwrap_or_default(),
            Err(e) if e.key == "err.store.damaged" => {
                (self.files_notice = Some(e), Default::default()).1
            } // set aside: the next put starts a new file, the user is told once
            Err(e) => (self.files_blocked = Some(e), Default::default()).1, // unreadable for now: a save would replace what is there, so none is made
        };
        for (name, e) in {
            let mut v: Vec<_> = m.into_iter().collect();
            v.sort_by_key(|(_, e)| e["seq"].as_u64().unwrap_or(0));
            v
        } {
            // registration order survives a restart
            let path = real(PathBuf::from(e["path"].as_str().unwrap_or("")));
            if path.as_os_str().is_empty() {
                continue;
            }
            self.seq += 1;
            let nat = Nat::from_json(&e["nat"]);
            self.files.insert(
                name,
                Entry {
                    path,
                    size: e["size"].as_u64().unwrap_or(0),
                    mtime: e["mtime"].as_u64().unwrap_or(0),
                    seq: self.seq,
                    nat,
                },
            );
        }
        match read_json_object(&dir, "kv.json") {
            Ok(Some(m)) => {
                for (k, v) in m {
                    if let Some(s) = v.as_str() {
                        self.kv.insert(k, s.to_string());
                    }
                }
            }
            Ok(None) => {}
            Err(e) if e.key == "err.store.damaged" => self.notice = Some(e), // set aside: the next save starts a new file, the user is told once
            Err(e) => self.kv_blocked = Some(e), // unreadable for now: a save would replace what is there, so none is made
        }
    }

    fn save_files(&mut self) -> Result<()> {
        if let Some(e) = &self.files_blocked {
            return Err(e.clone());
        }
        let dir = self.dir();
        let m: serde_json::Map<String, Value> = self
            .files
            .iter()
            .map(|(n, e)| {
                let mut v = json!({ "path": e.path.to_string_lossy(), "size": e.size, "mtime": e.mtime, "seq": e.seq });
                if let Some(nat) = &e.nat {
                    v["nat"] = nat.to_json();
                }
                (n.clone(), v)
            })
            .collect();
        write_atomic(&dir, "files.json", &Value::Object(m).to_string())
    }

    fn save_kv(&mut self) -> Result<()> {
        if let Some(e) = &self.kv_blocked {
            return Err(e.clone());
        }
        let dir = self.dir();
        let m: serde_json::Map<String, Value> = self
            .kv
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
        write_atomic(&dir, "kv.json", &Value::Object(m).to_string())
    }

    /// The files whose path still exists, with the size and date they have now. The third value is true when the file changed since it was
    /// registered or last `restamp`ed (its index, if any, no longer belongs to it). The stored stamp is kept, so the flag stays until the owner of
    /// the index restamps: a listing for another purpose (space, methods) cannot hide a change from the next boot. A file whose path does not answer now is
    /// left out but stays registered: its stick or network disk may come back, and the file with it.
    pub fn list(&mut self) -> Result<Vec<(String, Entry, bool)>> {
        self.load();
        let now = |(name, e): (&String, &Entry)| {
            let (size, mtime) = e.stamp()?;
            let changed = size != e.size || mtime != e.mtime;
            Some((
                name.clone(),
                Entry {
                    size,
                    mtime,
                    ..e.clone()
                },
                changed,
            ))
        };
        Ok(self.files.iter().filter_map(now).collect())
    }

    /// Every registered entry as it is, the ones whose file is gone too (nothing is pruned): the last session names a file that vanished before quit.
    pub fn entries_kept(&mut self) -> Vec<(String, Entry, bool)> {
        self.load();
        self.files
            .iter()
            .map(|(n, e)| (n.clone(), e.clone(), false))
            .collect()
    }

    /// Stores `stamp` (size and date taken before an index of `name` was built or dropped) as the one its index belongs to.
    pub fn restamp(&mut self, name: &str, stamp: (u64, u64)) -> Result<()> {
        self.load();
        if let Some(e) = self.files.get_mut(name)
            && (e.size, e.mtime) != stamp
        {
            (e.size, e.mtime) = stamp;
            self.save_files()?;
        }
        Ok(())
    }

    /// Size and date of `name` now (of all its members for a native sample).
    pub fn stamp_now(&mut self, name: &str) -> Option<(u64, u64)> {
        self.load();
        self.files.get(name)?.stamp()
    }

    pub fn get(&mut self, name: &str) -> Option<Entry> {
        self.load();
        self.files.get(name).cloned()
    }

    /// The place of the next file in the list: `turn` when the page sent several files together and numbered them, else after all the others.
    fn place(&mut self, turn: Option<u64>) -> u64 {
        let seq = turn.unwrap_or(self.seq + 1);
        self.seq = self.seq.max(seq);
        seq
    }

    /// Registers (or replaces) the file `name` that lives at `path`.
    pub fn put(&mut self, name: &str, path: PathBuf, turn: Option<u64>) -> Result<Entry> {
        self.load();
        self.files_notice.take().map_or(Ok(()), Err)?; // a damaged files.json was set aside: tell the user once, write nothing
        let name = clean(name)?;
        let (size, mtime) = stamp(&path)
            .ok_or_else(|| Error::new("err.file.unknown").with("detail", "unknown file"))?;
        let e = Entry {
            path,
            size,
            mtime,
            seq: self.place(turn),
            nat: None,
        };
        self.files.insert(name.to_string(), e.clone());
        self.save_files()?;
        Ok(e)
    }

    /// Registers (or replaces) the sample `name` of a maker's file: the members stay where they are.
    pub fn put_nat(&mut self, name: &str, nat: Nat, turn: Option<u64>) -> Result<Entry> {
        self.load();
        self.files_notice.take().map_or(Ok(()), Err)?;
        let name = clean(name)?;
        let path = nat
            .members
            .first()
            .map(|m| m.1.clone())
            .ok_or_else(|| Error::new("err.file.notAccepted").with("name", name))?;
        let mut e = Entry {
            path,
            size: 0,
            mtime: 0,
            seq: self.place(turn),
            nat: Some(nat),
        };
        (e.size, e.mtime) = e
            .stamp()
            .ok_or_else(|| Error::new("err.file.unknown").with("detail", "unknown file"))?;
        self.files.insert(name.to_string(), e.clone());
        self.save_files()?;
        Ok(e)
    }

    /// True when `name` is a sample of exactly these members (names and paths, in any order) and none of them changed since it was registered.
    pub fn same_nat(&mut self, name: &str, members: &[(String, PathBuf)]) -> bool {
        self.load();
        let Some(e) = self.files.get(name) else {
            return false;
        };
        let Some(nat) = &e.nat else { return false };
        let (mut a, mut b) = (nat.members.clone(), members.to_vec());
        a.sort();
        b.sort();
        a == b && e.stamp() == Some((e.size, e.mtime))
    }

    /// Forgets `name`; the files made by the app go with it unless another entry (a sibling sample of the same upload) still uses them.
    pub fn remove(&mut self, name: &str) -> Result<()> {
        self.load();
        if let Some(e) = self.files.remove(name) {
            if let Ok(own) = self.own_dir() {
                let paths = e
                    .nat
                    .iter()
                    .flat_map(|n| n.members.iter().map(|m| m.1.clone()))
                    .chain([e.path.clone()]);
                for p in paths.filter(|p| p.starts_with(&own)) {
                    let used = self.files.values().any(|o| {
                        o.path == p || o.nat.iter().any(|n| n.members.iter().any(|m| m.1 == p))
                    });
                    if !used {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
            self.save_files()?;
        }
        Ok(())
    }

    /// `lr_clear`: everything (`clear`), or with scope "files" (the reset «Files» finished by the new page) what the page's RESET_FILES in `drop` names.
    pub fn clear_scope(&mut self, p: &Value) -> Result<()> {
        if p["scope"].as_str() != Some("files") {
            return self.clear();
        }
        let names = |k: &str| {
            p["drop"][k]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
        };
        self.clear_files(&names("kv"), &names("notebook"))
    }

    /// The reset «Files» (`lr_clear` with scope "files"): every file forgotten as `clear` does; in `kv.json` only the keys of `kv` go and, in the notebook, its fields
    /// named in `notebook` (the page's RESET_FILES of qqq-db.js, sent with the message): the drawing and the rest of the notebook stay. A notebook that is not a
    /// JSON object is left as it is.
    pub fn clear_files(&mut self, kv: &[&str], notebook: &[&str]) -> Result<()> {
        self.load();
        if let Ok(own) = self.own_dir() {
            let _ = std::fs::remove_dir_all(own);
        }
        self.files.clear();
        for k in kv {
            self.kv.remove(*k);
        }
        if let Some(Ok(Value::Object(mut nb))) = self
            .kv
            .get("notebook")
            .map(|t| serde_json::from_str::<Value>(t))
        {
            for k in notebook {
                nb.remove(*k);
            }
            let t = std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            nb.remove("_f"); // the dates of the single fields: from here on every field has the date of the reset
            nb.insert("_t".into(), json!(t)); // as the page does: a pending copy older than the reset does not win (nb-pendiente.js)
            self.kv
                .insert("notebook".into(), Value::Object(nb).to_string());
        }
        let files = self.save_files();
        files.and(self.save_kv()) // both are attempted; the first error is the answer
    }

    /// «New session» with fresh: every file forgotten (the ones made by the app go; the ones of the student stay where they are), the notebook empty.
    pub fn clear(&mut self) -> Result<()> {
        self.load();
        if let Ok(own) = self.own_dir() {
            let _ = std::fs::remove_dir_all(own);
        }
        self.files.clear();
        self.kv.clear();
        let files = self.save_files();
        files.and(self.save_kv()) // both are attempted; the first error is the answer
    }

    pub fn kv_get(&mut self, key: &str) -> Option<String> {
        self.load();
        self.kv.get(key).cloned()
    }

    /// Stores `key`. A `kv.json` that could not be parsed was set aside by `load` as `kv.json.bad`: the first call after that answers the error that tells the
    /// user (once) and writes nothing, so the page knows its notebook starts empty; the next call writes a new file.
    pub fn kv_set(&mut self, key: &str, value: &str) -> Result<()> {
        self.load();
        if let Some(e) = self.notice.take() {
            return Err(e);
        }
        let old = self.kv.insert(key.to_string(), value.to_string());
        self.save_kv().inspect_err(|_| {
            match old {
                Some(v) => self.kv.insert(key.to_string(), v),
                None => self.kv.remove(key),
            };
        })
    }

    /// The molecules of the user, one canonical `molecules/1` document in `molecules.json` (the same bytes as `to_json`): `read` gives it (an empty one when there
    /// is none yet), `write` checks the document, writes it in canonical form and keeps nothing else. Not touched by `clear`: they are not part of a session.
    pub fn molecules(&mut self, op: &str, body: &str) -> Result<String> {
        let dir = self.dir();
        match op {
            "read" => {
                // no file yet is an empty document; a file that cannot be read is an error, and one that cannot be parsed is set aside and told once
                match std::fs::read_to_string(dir.join(MOLECULES_FILE)) {
                    Ok(t) if serde_json::from_str::<Value>(&t).is_ok() => Ok(t),
                    Ok(_) => Err(set_aside(&dir, MOLECULES_FILE)?),
                    Err(e) if is_absent(&e) => Ok(EMPTY_MOLECULES.to_string()),
                    Err(e) => Err(read_error(MOLECULES_FILE, &e)),
                }
            }
            "write" => {
                let canonical = mzlab_core::molecules::route("to_json", body)?;
                if canonical.starts_with("{\"errors\"") {
                    return Err(Error::new("error.molecules.badJson"));
                }
                write_atomic(&dir, MOLECULES_FILE, &canonical)?;
                Ok("{}".to_string())
            }
            _ => Err(Error::new("error.badMolecules").with("op", op)),
        }
    }
}

/// A name that is only a file name (the page never chooses a path).
pub fn clean(name: &str) -> Result<&str> {
    if name.is_empty()
        || name.contains(['/', '\\', '\0'])
        || name == "."
        || name == ".."
        || name.starts_with('.')
        || crate::idxbuild::colon_unsafe(name)
    {
        return Err(Error::new("err.file.notAccepted").with("name", name));
    }
    Ok(name)
}

pub(crate) fn stamp(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    // a date before 1970 (a network disk that gives none, an instrument with a wrong clock) is 0, not a missing file
    let t = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64);
    Some((m.len(), t))
}

/// A sample of a maker's file: which sample (`c`) of which dataset (`ds`, one key for the samples that share the members), the members as
/// `(name relative to the dataset, path)` and whether the profile scans are read as centroids.
#[derive(Clone, Debug, PartialEq)]
pub struct Nat {
    pub ds: String,
    pub c: usize,
    pub id: u32,
    pub centroid: bool,
    pub members: Vec<(String, PathBuf)>,
}

impl Nat {
    fn to_json(&self) -> Value {
        let members: Vec<Value> = self
            .members
            .iter()
            .map(|(n, p)| json!([n, p.to_string_lossy()]))
            .collect();
        json!({ "ds": self.ds, "c": self.c, "id": self.id, "centroid": self.centroid, "members": members })
    }

    fn from_json(v: &Value) -> Option<Nat> {
        let members: Vec<(String, PathBuf)> = v["members"]
            .as_array()?
            .iter()
            .filter_map(|m| {
                Some((
                    m[0].as_str()?.to_string(),
                    real(PathBuf::from(m[1].as_str()?)),
                ))
            })
            .collect();
        (!members.is_empty()).then(|| Nat {
            ds: v["ds"].as_str().unwrap_or("").to_string(),
            c: v["c"].as_u64().unwrap_or(0) as usize,
            id: v["id"].as_u64().unwrap_or(0) as u32,
            centroid: v["centroid"].as_bool().unwrap_or(false),
            members,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub path: PathBuf,
    /// set for a sample of a maker's file (`path` is then its first member)
    pub nat: Option<Nat>,
    pub size: u64,
    /// modification date in milliseconds: the order of the methods (`.dam`) and the test that an index still belongs to its file
    pub mtime: u64,
    /// order of arrival in this run: files of the same millisecond keep it
    pub seq: u64,
}

impl Entry {
    /// Size and date now: of the file, or of all the members of a native sample (the sum of the sizes and the latest date). None when one is gone.
    fn stamp(&self) -> Option<(u64, u64)> {
        let Some(nat) = &self.nat else {
            return stamp(&self.path);
        };
        nat.members.iter().try_fold((0u64, 0u64), |(s, t), (_, p)| {
            stamp(p).map(|(a, b)| (s + a, t.max(b)))
        })
    }
}

#[derive(Default)]
pub struct Store {
    dir: Option<PathBuf>,
    loaded: bool,
    files: BTreeMap<String, Entry>,
    kv: BTreeMap<String, String>,
    seq: u64,
    /// the error that tells the user, once, that a damaged `kv.json` was set aside (given by the next `kv_set`)
    notice: Option<Error>,
    /// `kv.json` exists but cannot be read: no save replaces it
    kv_blocked: Option<Error>,
    files_notice: Option<Error>, // as `notice` for `files.json` (given by the next `put`)
    files_blocked: Option<Error>, // as `kv_blocked` for `files.json`
}

fn io_error(e: &std::io::Error) -> Error {
    Error::new("err.file.raw").with("detail", e.to_string())
}

/// Writes `name` in `dir` whole or not at all: a temp file written and synced, then renamed over the old one.
pub(crate) fn write_synced(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{name}.part"));
    let done = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?; // on a full disk the data is not there until the sync says so
        std::fs::rename(&tmp, dir.join(name))
    })();
    done.inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// `write_synced` with the `err.store.write` error.
fn write_atomic(dir: &Path, name: &str, text: &str) -> Result<()> {
    write_synced(dir, name, text.as_bytes()).map_err(|e| {
        Error::new("err.store.write")
            .with("name", name)
            .with("detail", e.to_string())
    })
}

/// No such file, or no folder for it to be in (a path under a regular file): nothing is stored there, which is not a read error.
fn is_absent(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

fn read_error(name: &str, e: &std::io::Error) -> Error {
    Error::new("err.store.read")
        .with("name", name)
        .with("detail", e.to_string())
}

/// Moves a file that cannot be parsed to `<name>.bad` (`.bad.1`, ... when one is there already: a set-aside copy is never overwritten) and answers the
/// `err.store.damaged` error that names where it went.
fn set_aside(dir: &Path, name: &str) -> Result<Error> {
    let from = dir.join(name);
    let kept = (0..)
        .map(|i| {
            if i == 0 {
                format!("{name}.bad")
            } else {
                format!("{name}.bad.{i}")
            }
        })
        .find(|k| !dir.join(k).exists())
        .unwrap_or_default();
    std::fs::rename(&from, dir.join(&kept)).map_err(|e| read_error(name, &e))?;
    Ok(Error::new("err.store.damaged")
        .with("name", name)
        .with("kept", kept))
}

/// The JSON object in `dir/name`: None when there is no file, `err.store.damaged` (the file set aside) when it is not a JSON object, `err.store.read` when
/// it cannot be read.
fn read_json_object(dir: &Path, name: &str) -> Result<Option<serde_json::Map<String, Value>>> {
    match std::fs::read(dir.join(name)) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(Value::Object(m)) => Ok(Some(m)),
            _ => Err(set_aside(dir, name)?),
        },
        Err(e) if is_absent(&e) => Ok(None),
        Err(e) => Err(read_error(name, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_and_notebook_survive_a_new_run() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a.mzML");
        std::fs::write(&f, b"<mzML/>").unwrap();
        let mut s = Store::default();
        s.set_dir(d.path().join("data"));
        s.put("a.mzML", f.clone(), None).unwrap();
        s.kv_set("notebook", "{\"session\":[]}").unwrap();
        let mut t = Store::default();
        t.set_dir(d.path().join("data"));
        let l = t.list().unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].0.as_str(), l[0].1.size, l[0].2), ("a.mzML", 7, false));
        assert_eq!(t.kv_get("notebook").as_deref(), Some("{\"session\":[]}"));
        std::fs::write(&f, b"<mzML>x</mzML>").unwrap();
        assert!(t.list().unwrap()[0].2, "a changed file is flagged");
        assert!(t.list().unwrap()[0].2, "and stays flagged until restamped");
        let now = t.stamp_now("a.mzML").unwrap();
        t.restamp("a.mzML", now).unwrap();
        assert!(
            !t.list().unwrap()[0].2,
            "restamped: the index belongs to the file again"
        );
        std::fs::remove_file(&f).unwrap();
        assert!(
            t.list().unwrap().is_empty(),
            "a file that is gone is not listed"
        );
        std::fs::write(&f, b"<mzML>x</mzML>").unwrap();
        assert_eq!(
            t.list().unwrap().len(),
            1,
            "a disk that comes back brings its file back"
        );
    }

    #[test]
    fn molecules_of_the_user_survive_a_new_run_and_a_clear() {
        let d = tempfile::tempdir().unwrap();
        let mut s = Store::default();
        s.set_dir(d.path().join("data"));
        assert!(s
            .molecules("read", "")
            .unwrap()
            .contains("\"molecules\":[]"));
        let doc = "{\"schema\":\"molecules/1\",\"molecules\":[{\"name\":\"Exampline\",\"formula\":\"NC10H15O\"}]}";
        s.molecules("write", doc).unwrap();
        s.clear().unwrap();
        let mut t = Store::default();
        t.set_dir(d.path().join("data"));
        let back = t.molecules("read", "").unwrap();
        assert!(
            back.contains("\"name\":\"Exampline\"")
                && back.contains("\"formula\":\"C10H15NO\"")
                && back.contains("\"id\":\"u:"),
            "{back}"
        );
        assert_eq!(t.molecules("write", &back).unwrap(), "{}");
        assert_eq!(
            t.molecules("read", "").unwrap(),
            back,
            "canonical bytes stay the same"
        );
        assert!(t
            .molecules(
                "write",
                "{\"schema\":\"molecules/1\",\"molecules\":[{\"name\":\"X\",\"formula\":\"Xx9\"}]}"
            )
            .is_err());
        assert_eq!(
            t.molecules("read", "").unwrap(),
            back,
            "a wrong document changes nothing"
        );
    }

    #[test]
    fn names_are_names() {
        assert!(clean("a.mzML").is_ok());
        for bad in ["", "../x", "a/b", ".hidden", "a\\b"] {
            assert!(clean(bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod sibling_tests;
