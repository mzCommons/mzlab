//! The work of the last session, kept beside its paths in `last-session.json`: what the store held when the run ended (`files.json` and `kv.json`: names, the notebook with
//! integrations, notes, panels and drawing). A cold start empties the store and keeps this; «Reopen last session» puts it back (`lr_session_back`) and the page loads again,
//! so the session opens as after a reload. A drawing made in the new run wins over the kept one.
//! The drawing of a run that held no file is kept apart (`drawing`), beside the earlier session, and `lr_drawing_back` gives it back.

use std::path::Path;

use mzlab_core::Error;
use serde_json::{json, Map, Value};

use crate::engine::State;
use crate::session_last::{write_synced_with, write_whole, FILE};
use crate::zip_back::{self, Zips};

const FILES: &str = "files.json";
const KV: &str = "kv.json";
/// The field of the last session for the drawing of a run without files.
const LONE: &str = "drawing";
/// The fields of the notebook that belong to the drawing.
const DRAWING: [&str; 7] = [
    "ket", "drawName", "drawIon", "labA", "labF", "labM", "labDec",
];

/// Validates that JSON bytes hold a complete object without allocating a DOM tree.
struct ObjectOnly;

impl<'de> serde::Deserialize<'de> for ObjectOnly {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = ObjectOnly;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut m: A,
            ) -> Result<ObjectOnly, A::Error> {
                while m
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {}
                Ok(ObjectOnly)
            }
        }
        d.deserialize_map(V)
    }
}

fn read_object_bytes(dir: &Path, name: &str) -> std::io::Result<Vec<u8>> {
    match std::fs::read(dir.join(name)) {
        Ok(bytes) => {
            serde_json::from_slice::<ObjectOnly>(&bytes)?;
            Ok(bytes)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(b"{}".to_vec()),
        Err(e) => Err(e),
    }
}

fn object(dir: &Path, name: &str) -> std::io::Result<Map<String, Value>> {
    match std::fs::read(dir.join(name)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e),
    }
}

fn stored(dir: &Path, name: &str) -> mzlab_core::Result<Map<String, Value>> {
    object(dir, name).map_err(|e| {
        Error::new("err.store.read")
            .with("name", name)
            .with("detail", e.to_string())
    })
}

/// Writes the last session: its paths and, from the files of the store in `dir`, its work (streamed without building DOM trees).
pub(crate) fn keep(dir: &Path, paths: &[std::path::PathBuf]) -> std::io::Result<()> {
    use std::io::Write;
    let files = read_object_bytes(dir, FILES)?;
    let kv = read_object_bytes(dir, KV)?;
    let zips = zip_back::read(dir);
    let texts = crate::path_text::texts(paths);
    write_synced_with(dir, FILE, |w| {
        w.write_all(b"{\"paths\":")?;
        serde_json::to_writer(&mut *w, &texts).map_err(std::io::Error::other)?;
        w.write_all(b",\"files\":")?;
        w.write_all(&files)?;
        w.write_all(b",\"kv\":")?;
        w.write_all(&kv)?;
        w.write_all(b",\"zips\":")?;
        serde_json::to_writer(&mut *w, &zips).map_err(std::io::Error::other)?;
        w.write_all(b"}")
    })
}

/// Every path that the kept `files.json` names.
fn paths_in_map(files: &Map<String, Value>) -> Vec<std::path::PathBuf> {
    files
        .values()
        .flat_map(|e| {
            let members = e["nat"]["members"].as_array().into_iter().flatten();
            members.map(|m| &m[1]).chain([&e["path"]])
        })
        .filter_map(|p| Some(p.as_str()?.into()))
        .collect()
}

/// The drawing of a run that held no file: put in the last session beside what is there, which stays. A run without a drawing changes nothing.
pub(crate) fn keep_drawing(dir: &Path) -> std::io::Result<()> {
    let now = object(dir, KV)?;
    let now: Value = now
        .get("notebook")
        .and_then(Value::as_str)
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or(Value::Null);
    if !drawn(&now) {
        return Ok(());
    }
    let mine: Map<String, Value> = DRAWING
        .iter()
        .filter_map(|k| Some((k.to_string(), now.get(k)?.clone())))
        .collect();
    let mut last = object(dir, FILE)?;
    last.entry("paths").or_insert(json!([]));
    last.insert(LONE.into(), Value::Object(mine));
    write_whole(dir, FILE, &last)
}

/// Whether a drawing of a run without files waits in the last session of `dir`.
pub fn has_drawing(dir: &Path) -> bool {
    object(dir, FILE).is_ok_and(|m| m.get(LONE).is_some_and(drawn))
}

/// Whether the last session of `dir` holds work: the versions before 1.3 kept only the paths.
pub fn has_work(dir: &Path) -> bool {
    object(dir, FILE).is_ok_and(|m| m.contains_key("files"))
}

/// True when the KET text holds at least one atom.
fn drawn(notebook: &Value) -> bool {
    let ket = notebook["ket"].as_str().unwrap_or("");
    let ket: Value = serde_json::from_str(ket).unwrap_or(Value::Null);
    ket.as_object().is_some_and(|m| {
        m.values()
            .any(|v| v["atoms"].as_array().is_some_and(|a| !a.is_empty()))
    })
}

/// The later of the kept notebook and the copy the page of that run could not deliver before it closed (nb-pendiente.js), by its date.
#[cfg(test)]
fn later(kept: String, pending: &str) -> String {
    let t =
        |s: &str| serde_json::from_str::<Value>(s).map_or(0.0, |v| v["_t"].as_f64().unwrap_or(0.0));
    if t(pending) > t(&kept) {
        pending.to_string()
    } else {
        kept
    }
}

/// Pick the later of `kept` and `pending` (parsing each at most once), then merge `now`'s drawing dated `t`.
fn merge_notebook(kept: String, pending: &str, now: &str, t: u64) -> String {
    let kept_val: Option<Value> = serde_json::from_str(&kept).ok();
    let pend_val: Option<Value> = serde_json::from_str(pending).ok();
    let ts = |v: &Option<Value>| v.as_ref().map_or(0.0, |v| v["_t"].as_f64().unwrap_or(0.0));
    let (chosen, raw) = if ts(&pend_val) > ts(&kept_val) {
        (pend_val, pending)
    } else {
        (kept_val, kept.as_str())
    };
    let Some(Value::Object(mut out)) = chosen else {
        return if raw.is_empty() { now } else { raw }.to_string();
    };
    apply_drawing(&mut out, now, t);
    Value::Object(out).to_string()
}

fn apply_drawing(out: &mut Map<String, Value>, now: &str, t: u64) {
    let now: Value = serde_json::from_str(now).unwrap_or(Value::Null);
    if drawn(&now) {
        for k in DRAWING {
            match now.get(k) {
                Some(v) => out.insert(k.into(), v.clone()),
                None => out.remove(k),
            };
        }
    }
    out.remove("_f"); // the dates of the single fields: every field has the new one
    out.insert("_t".into(), json!(t));
}

/// The kept notebook, with the drawing of `now` when there is one, dated `t` (a copy waiting in the page is older and does not win over it).
#[cfg(test)]
fn notebook(kept: &str, now: &str, t: u64) -> String {
    let Ok(Value::Object(mut out)) = serde_json::from_str(kept) else {
        return if kept.is_empty() { now } else { kept }.to_string();
    };
    apply_drawing(&mut out, now, t);
    Value::Object(out).to_string()
}

impl State {
    /// `lr_drawing_back`: the drawing of the last run without files, `{drawing}` = its fields of the notebook (empty when there is none). The page writes them in its notebook.
    pub(crate) fn drawing_back(&self) -> mzlab_core::Result<String> {
        let mut st = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let dir = st.data_dir()?;
        let kept = match stored(&dir, FILE)?.remove(LONE) {
            None | Some(Value::Null) => json!({}),
            Some(v @ Value::Object(_)) => v,
            Some(_) => {
                return Err(Error::new("err.store.read")
                    .with("name", FILE)
                    .with("detail", "drawing is not an object"));
            }
        };
        Ok(json!({ "drawing": kept }).to_string())
    }

    /// `lr_session_back`: the store of the last session again, `{n}` = its files still on the disk. Zero when the file is of a version that kept only the paths: nothing is
    /// touched and the page opens those paths. `pending`: see `later`.
    pub(crate) fn session_back(&self, pending: &str) -> mzlab_core::Result<String> {
        let mut st = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let dir = st.data_dir()?;
        let mut last = stored(&dir, FILE)?;
        let (Some(files_v), Some(kv_v)) = (last.remove("files"), last.remove("kv")) else {
            return Ok(json!({ "n": 0 }).to_string());
        };
        let (Value::Object(mut files), Value::Object(mut kv)) = (files_v, kv_v) else {
            return Err(Error::new("err.store.read")
                .with("name", FILE)
                .with("detail", "files or kv is not an object"));
        };
        // the archives first: when one cannot be unpacked again the store stays as it is and the page tells it
        let zips: Zips = match last.remove("zips") {
            None | Some(Value::Null) => Zips::new(),
            Some(z) => serde_json::from_value(z).map_err(|e| {
                Error::new("err.store.read")
                    .with("name", FILE)
                    .with("detail", e.to_string())
            })?,
        };
        zip_back::unpack_again(&zips, &paths_in_map(&files))?;
        st.entries_kept(); // reads the store first: a damaged file is set aside, not replaced
        files.extend(stored(&dir, FILES)?);
        let mut now = stored(&dir, KV)?;
        let text = |v: Option<Value>| v.and_then(|v| v.as_str().map(String::from));
        let (old, new) = (text(kv.remove("notebook")), text(now.remove("notebook")));
        kv.extend(now);
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let nb = merge_notebook(
            old.unwrap_or_default(),
            pending,
            &new.unwrap_or_default(),
            t,
        );
        if !nb.is_empty() {
            kv.insert("notebook".into(), Value::String(nb));
        }
        let failed = |name: &'static str| {
            move |e: std::io::Error| {
                Error::new("err.store.write")
                    .with("name", name)
                    .with("detail", e.to_string())
            }
        };
        if !zips.is_empty() {
            zip_back::add(&dir, zips).map_err(failed(FILES))?;
        }
        write_whole(&dir, KV, &kv).map_err(failed(KV))?;
        write_whole(&dir, FILES, &files).map_err(failed(FILES))?;
        st.set_dir(dir); // the store reads them again
        Ok(json!({ "n": st.list()?.len() }).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_store_does_not_replace_the_last_session() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        keep(d, &["first".into()]).unwrap();
        let previous = std::fs::read(d.join(FILE)).unwrap();
        std::fs::write(d.join(KV), b"[").unwrap();
        assert!(keep(d, &[]).is_err());
        std::fs::remove_file(d.join(KV)).unwrap();
        std::fs::create_dir(d.join(FILES)).unwrap();
        assert!(keep(d, &[]).is_err());
        assert_eq!(std::fs::read(d.join(FILE)).unwrap(), previous);
    }

    const KET: &str = r#"{"root":{"nodes":[{"$ref":"mol0"}]},"mol0":{"type":"molecule","atoms":[{"label":"C","location":[0,0,0]}]}}"#;

    #[test]
    fn the_drawing_of_the_new_run_wins_over_the_kept_one() {
        let kept = json!({"ket": "old", "drawName": "old name", "ops": [1], "_t": 5}).to_string();
        let now = json!({"ket": KET, "_t": 9}).to_string();
        let got: Value = serde_json::from_str(&notebook(&kept, &now, 20)).unwrap();
        assert_eq!(got, json!({"ket": KET, "ops": [1], "_t": 20}));
    }

    #[test]
    fn a_copy_the_page_could_not_deliver_wins_when_it_is_later() {
        let kept = json!({"ops": [1], "_t": 5}).to_string();
        let (new, old) = (json!({"_t": 6}).to_string(), json!({"_t": 4}).to_string());
        assert_eq!(later(kept.clone(), &new), new);
        assert_eq!(later(kept.clone(), &old), kept);
        assert_eq!(later(kept.clone(), ""), kept);
    }

    #[test]
    fn an_empty_drawing_of_the_new_run_does_not_erase_the_kept_one() {
        let kept = json!({"ket": KET, "drawName": "mine"}).to_string();
        let now = json!({"ket": r#"{"root":{"nodes":[]}}"#}).to_string();
        let got: Value = serde_json::from_str(&notebook(&kept, &now, 20)).unwrap();
        assert_eq!(got, json!({"ket": KET, "drawName": "mine", "_t": 20}));
    }

    #[test]
    fn damaged_last_session_is_refused_without_overwriting_store_or_itself() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path();
        std::fs::write(d.join(FILES), b"{\"keep\":1}").unwrap();
        std::fs::write(d.join(KV), b"{\"notebook\":\"{}\"}").unwrap();
        let st = State::new();
        st.set_data_folder(d.to_path_buf());

        // 1. truncated last-session.json: refused and not replaced by missing paths
        std::fs::write(d.join(FILE), b"{\"paths\":[\"").unwrap();
        assert!(!crate::session_last::Last::replaced_by(
            d,
            &["missing.mzML".into()],
            &|_| false
        ));
        assert_eq!(st.session_back("").unwrap_err().key, "err.store.read");
        assert_eq!(std::fs::read(d.join(FILES)).unwrap(), b"{\"keep\":1}");

        // 2. non-object files / kv: refused with err.store.read (store untouched)
        std::fs::write(d.join(FILE), b"{\"paths\":[],\"files\":[],\"kv\":{}}").unwrap();
        assert_eq!(st.session_back("").unwrap_err().key, "err.store.read");
        std::fs::write(d.join(FILE), b"{\"paths\":[],\"files\":{},\"kv\":null}").unwrap();
        assert_eq!(st.session_back("").unwrap_err().key, "err.store.read");

        // 3. malformed zips: refused with err.store.read (store untouched)
        std::fs::write(
            d.join(FILE),
            b"{\"paths\":[],\"files\":{},\"kv\":{},\"zips\":\"bad\"}",
        )
        .unwrap();
        assert_eq!(st.session_back("").unwrap_err().key, "err.store.read");

        // 4. non-object drawing: refused with err.store.read (store untouched)
        std::fs::write(d.join(FILE), b"{\"paths\":[],\"drawing\":[]}").unwrap();
        assert_eq!(st.drawing_back().unwrap_err().key, "err.store.read");

        // store stayed untouched across every bad input
        assert_eq!(std::fs::read(d.join(FILES)).unwrap(), b"{\"keep\":1}");
        assert_eq!(std::fs::read(d.join(KV)).unwrap(), b"{\"notebook\":\"{}\"}");
    }
}
