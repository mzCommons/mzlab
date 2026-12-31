//! The cache of a run folder: what each job made, under its `flow::cache_key` (inputs by type, SHA-256 and label, step, algorithm, canonical parameters) plus the
//! instance and the version of the program (the file of an item is in its inputs). A job whose key is in `cache/index.json` and whose files are still there with the same SHA-256 is
//! not run again: its outcome says `cached`. Used by the `FileRunner` of `flow.rs` (`flow run`, the route `flow/run` of the desktop app).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use mzlab_core::error::Result;
use mzlab_core::flow::{cache_key, value_text, Artifact, Job};
use mzlab_core::json::{parse, Value};
use mzlab_core::step::DataType;

use crate::flow::{io, FileRunner, Lineage, Made};

const INDEX_FORMAT: &str = "mzflow-cache/1";

/// Keep input boundaries unambiguous even for labels containing commas or " of ".
pub(crate) fn input_identity(port: &str, a: &Artifact, original: Option<&str>) -> String {
    value_text(&Value::Arr(vec![
        s(port),
        s(a.ty.name()),
        s(&a.sha256),
        a.label.as_deref().map_or(Value::Null, s),
        original.map_or(Value::Null, s),
    ]))
}

/// One job as it was made: its output file and what the next steps need of it.
#[derive(Clone)]
struct Entry {
    /// Empty for a link with no document. Older indices have no record and must rerun the link.
    hypotheses_sha256: Option<String>,
    port: String,
    file: String,
    sha256: String,
    ty: DataType,
    estimates: Vec<(String, Value, Value)>,
    warnings: Vec<String>,
    preset: Option<String>,
    said: Option<Value>,
    lineage: Option<Lineage>,
    /// The second output, when the step has one: (port, file, SHA-256, type).
    extra: Option<(String, String, String, DataType)>,
    /// The outputs after the second, in the order of the step: (port, file, SHA-256, type).
    more: Vec<(String, String, String, DataType)>,
}

/// Whether every output of `e` is a file under the run folder: an entry that names another place is not used, and nothing of it is deleted.
fn stays_in(e: &Entry) -> bool {
    std::iter::once(&e.file)
        .chain(e.extra.iter().map(|x| &x.1))
        .chain(e.more.iter().map(|x| &x.1))
        .all(|f| crate::fence::is_below(f))
}

/// Deletes the files of a cache entry that is no longer used, the weak candidates of a detection with them.
fn forget(work: &Path, e: &Entry) {
    for file in std::iter::once(&e.file)
        .chain(e.extra.iter().map(|x| &x.1))
        .chain(e.more.iter().map(|x| &x.1))
    {
        let _ = std::fs::remove_file(work.join(file));
    }
    let _ = std::fs::remove_file(work.join(weak_name(&e.file)));
}

/// The file beside a detection that holds its weak candidates (`flow_base::detect_job`).
fn weak_name(file: &str) -> String {
    format!("{file}.weak")
}

/// Whether the weak candidates at `path` are there and read as a stored table (a truncated or changed file does not).
fn weak_reads(path: &Path) -> bool {
    let Ok(b) = std::fs::read(path) else {
        return false;
    };
    let key = mzlab_feat::weakfile::stored_key(&b).unwrap_or_default();
    matches!(mzlab_feat::weakfile::from_bytes(&b, key), Ok(Some(_)))
}

fn s(v: &str) -> Value {
    Value::Str(v.into())
}

/// What a run may take again: its own folder unless `fresh`, and the run folders `from`.
#[derive(Clone, Default)]
pub(crate) struct Reuse {
    pub fresh: bool,
    pub from: Vec<PathBuf>,
}

impl From<bool> for Reuse {
    fn from(fresh: bool) -> Self {
        let from = Vec::new();
        Reuse { fresh, from }
    }
}

/// The entries read from the folder and the ones of this run (taken again or made).
pub(crate) struct Cache {
    work: PathBuf,
    /// Other run folders whose results count too (the trials of `flow sweep`), with the entries of their index as if they were of `work`.
    lent: Vec<(PathBuf, HashMap<String, Entry>)>,
    old: HashMap<String, Entry>,
    now: Mutex<Vec<(String, Entry)>>,
}

impl Cache {
    /// The cache of `work`; `fresh` forgets what is there (every job runs, the index is written again). An index that cannot be read is said on stderr.
    pub fn open(work: &Path, fresh: bool) -> Cache {
        let (cache, note) = Cache::open_noting(work, fresh);
        if let Some(n) = note {
            crate::said::say(&format!("note: {n}"));
        }
        cache
    }

    /// `open`, with the note about an unreadable index handed back instead of printed.
    pub fn open_noting(work: &Path, fresh: bool) -> (Cache, Option<String>) {
        let text = std::fs::read(index_path(work)).ok().filter(|_| !fresh);
        let mut note = None;
        let entries = text.and_then(|t| match parse(&t) {
            Ok(v) if v.get("format").and_then(Value::str) == Some(INDEX_FORMAT) => Some(v),
            Ok(_) => {
                note = Some(format!(
                    "{} has an unsupported cache format; every step runs again",
                    index_path(work).display()
                ));
                None
            }
            Err(_) => {
                note = Some(format!(
                    "{} cannot be read as JSON; the cache is ignored and every step runs again",
                    index_path(work).display()
                ));
                None
            }
        });
        let old = entries.map_or_else(HashMap::new, |v| entries_of(work, &v));
        let cache = Cache {
            work: work.to_path_buf(),
            lent: Vec::new(),
            old,
            now: Mutex::new(Vec::new()),
        };
        (cache, note)
    }

    /// Also takes what the run folders `from` hold, the first one that has it. A folder with no index, or one that cannot be read, gives nothing.
    pub fn borrow_from(&mut self, from: &[PathBuf]) {
        let read = |dir: &PathBuf| {
            let doc = parse(&std::fs::read(index_path(dir)).ok()?).ok()?;
            let ours = doc.get("format").and_then(Value::str) == Some(INDEX_FORMAT);
            // the names of an entry are relative to its folder: read as of `work`, they are where the files go when they are taken
            ours.then(|| (dir.clone(), entries_of(&self.work, &doc)))
        };
        self.lent = from.iter().filter_map(read).collect();
    }

    /// The key of `job`. An input counts with its label too: the samples of one `.wiff` (`NAME@ID`) share the SHA-256 of the file, and the name of what a
    /// job makes comes from that label. A copy counts with the SHA-256 of the file it was made from, which the detection writes beside its own.
    pub fn key(r: &FileRunner, job: &Job) -> String {
        let one = |port: &str, a: &Artifact| input_identity(port, a, r.original_of(a).as_deref());
        let inputs: Vec<String> = (job.inputs.iter())
            .flat_map(|(port, v)| v.iter().map(move |a| one(port, a)))
            .collect();
        let who = format!(
            "{} {} {} {}",
            job.instance.step_ref(),
            job.instance.id,
            env!("CARGO_PKG_VERSION"),
            crate::flow_mzrun::build_commit().unwrap_or("")
        );
        let algorithm = job
            .resolved
            .algorithm
            .as_ref()
            .map(|(id, v)| format!("{id}@{v}"));
        cache_key(
            &inputs,
            &who,
            algorithm.as_deref(),
            &job.resolved.run_sha256(),
        )
    }

    /// What the cache holds for `key`, when its file is still the one it made; the file is registered in `r` with its lineage.
    pub fn take(&self, r: &FileRunner, job: &Job, key: &str) -> Option<Made> {
        let own = self.old.get(key);
        own.and_then(|e| self.restore(r, job, key, e)).or_else(|| {
            self.lent.iter().find_map(|(dir, entries)| {
                let e = entries.get(key)?;
                bring(dir, &self.work, job, e).ok()?;
                self.restore(r, job, key, e)
            })
        })
    }

    /// The outcome of the entry `e` of `key`, from the files in the run folder.
    fn restore(&self, r: &FileRunner, job: &Job, key: &str, e: &Entry) -> Option<Made> {
        crate::flow_link::verify_document(&self.work, job, e.hypotheses_sha256.as_deref())?;
        // Earlier schemes cached only the CSV and SVG.
        if job.step.id == "tp.scheme"
            && (!matches!(&e.extra, Some((port, ..)) if port == "figure")
                || !e.more.iter().any(|(port, ..)| port == "evidence"))
        {
            return None;
        }
        let a: Artifact = r.keep_again(job, &e.file, &e.sha256, e.ty).ok()?;
        if a.sha256 != e.sha256 {
            // the file is not the one the key was made for (changed by hand, or half written by a run that died): the step runs again
            crate::said::say(&format!(
                "note: {} is not the file the cache made (SHA-256 differs); {} runs again",
                e.file, job.instance.id
            ));
            return None;
        }
        // the alignment and the gap filling read the weak candidates of a detection: without them the detection is made again
        if job.step.id == "features.detect" && !weak_reads(&self.work.join(weak_name(&e.file))) {
            return None;
        }
        if let Some(l) = &e.lineage {
            let mut places = l.first.iter().chain(&l.index).chain(&l.peaks);
            if !places.all(|p| self.knows(r, p)) {
                return None;
            }
            // the position of the file in the plan may have changed since the entry was made
            let mut l = l.clone();
            l.item = job.item;
            r.trace(&a, l);
        }
        // Verify every sibling before accepting the entry, including the original second port.
        let sibling = |(port, file, sha, ty): &(String, String, String, DataType)| {
            let name = job.step.outs.iter().find(|p| p.name == *port)?.name;
            let artifact = r.keep(self.work.join(file), *ty).ok()?;
            (artifact.sha256 == *sha).then_some((name, artifact))
        };
        let extra = match &e.extra {
            Some(output) => Some(sibling(output)?),
            None => None,
        };
        let more = e.more.iter().map(sibling).collect::<Option<Vec<_>>>()?;
        let port = job.step.outs.iter().find(|p| p.name == e.port)?.name;
        let mut now = self.now.lock().unwrap_or_else(|p| p.into_inner());
        now.push((key.to_string(), e.clone()));
        Some(Made {
            port,
            artifact: a,
            estimates: e.estimates.clone(),
            warnings: e.warnings.clone(),
            preset: e.preset.as_deref().and_then(crate::flow_made::preset_id),
            file: e.said.clone(),
            mem: None,
            extra,
            more,
        })
    }

    /// Whether a file named by the lineage of an entry is one this run may read: under the run folder, or an input of the plan.
    fn knows(&self, r: &FileRunner, p: &Path) -> bool {
        let below = |dir: &Path| {
            let name = p.strip_prefix(dir).ok().and_then(Path::to_str);
            name.is_some_and(|n| crate::fence::below(dir, n).is_some())
        };
        below(&self.work) || below(&whole(&r.dir)) || r.inputs.values().any(|q| whole(q) == p)
    }
}

/// The entries of an index, their files under `work`.
fn entries_of(work: &Path, index: &Value) -> HashMap<String, Entry> {
    let list = index.get("entries").map(Value::arr).unwrap_or_default();
    list.iter()
        .filter_map(|e| read_entry(work, e))
        .filter(|(_, e)| stays_in(e))
        .collect()
}

/// Puts the files of the entry `e` of the run folder `from` in `work`: links where the disk has them, so N trials keep one copy of what they share. Every
/// output is written whole and then renamed, so a later run in one folder never changes the file of the other.
fn bring(from: &Path, work: &Path, job: &Job, e: &Entry) -> std::io::Result<()> {
    let weak = weak_name(&e.file);
    // the document `tp.link` writes beside its table (`flow_link.rs`), whose digest the entry holds
    let document = match job.instance.id.as_str() {
        "tpl" => "tp-hypotheses.json".to_string(),
        id => format!("{id}.tp-hypotheses.json"),
    };
    let outputs = std::iter::once(&e.file)
        .chain(e.extra.iter().map(|x| &x.1))
        .chain(e.more.iter().map(|x| &x.1))
        .chain([&weak, &document]);
    // one that is not there is an input handed on as it is, or a companion the step did not write: `restore` tells what is missing
    for file in outputs.filter(|f| from.join(f).is_file()) {
        crate::emit::publish(&from.join(file), &work.join(file))?;
    }
    Ok(())
}

/// Where the index of the cache of `work` is.
fn index_path(work: &Path) -> PathBuf {
    work.join("cache").join("index.json")
}

impl Cache {
    /// Keeps what `made` is under `key`.
    pub fn put(&self, key: String, made: &Made, lineage: Option<Lineage>) {
        let file = made.artifact.label.clone().unwrap_or_default();
        let e = Entry {
            hypotheses_sha256: crate::flow_link::record_document(&self.work, made, &file),
            port: made.port.to_string(),
            file,
            sha256: made.artifact.sha256.clone(),
            ty: made.artifact.ty,
            estimates: made.estimates.clone(),
            warnings: made.warnings.clone(),
            preset: made.preset.map(str::to_string),
            said: made.file.clone(),
            lineage,
            extra: made.extra.as_ref().map(|(p, a)| {
                (
                    p.to_string(),
                    a.label.clone().unwrap_or_default(),
                    a.sha256.clone(),
                    a.ty,
                )
            }),
            more: made
                .more
                .iter()
                .map(|(p, a)| {
                    (
                        p.to_string(),
                        a.label.clone().unwrap_or_default(),
                        a.sha256.clone(),
                        a.ty,
                    )
                })
                .collect(),
        };
        self.now
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push((key, e));
        // kept after each step: a run that is cancelled or killed keeps what it finished
        if let Err(e) = self.checkpoint() {
            crate::said::say(&format!("note: the cache index was not saved: {e}"));
        }
    }

    /// Writes the index of this run; the files of the old entries this run did not use are removed (they were made by an earlier run here).
    pub fn save(&self) -> Result<()> {
        let now = self.sorted_now();
        for (k, e) in &self.old {
            if !now.iter().any(|(n, x)| n == k || x.file == e.file) {
                forget(&self.work, e);
            }
        }
        self.write_index(&now, &[])
    }

    /// Writes the index after one step (whole, temp file then rename): what this run has finished so far, plus the old entries not yet reached, so a run
    /// killed here keeps its finished steps and loses no earlier entry. No file is removed; the final `save` does that.
    pub fn checkpoint(&self) -> Result<()> {
        let now = self.sorted_now();
        let mut rest: Vec<(&String, &Entry)> = self
            .old
            .iter()
            .filter(|(k, e)| !now.iter().any(|(n, x)| n == *k || x.file == e.file))
            .collect();
        rest.sort_by(|a, b| a.0.cmp(b.0));
        self.write_index(&now, &rest)
    }

    fn sorted_now(&self) -> Vec<(String, Entry)> {
        let mut now = self.now.lock().unwrap_or_else(|p| p.into_inner()).clone();
        mzlab_core::sortc::slice_by(&mut now, |a, b| a.0.cmp(&b.0));
        now
    }

    fn write_index(&self, now: &[(String, Entry)], rest: &[(&String, &Entry)]) -> Result<()> {
        let mut all: Vec<(&String, &Entry)> = now.iter().map(|(k, e)| (k, e)).collect();
        all.extend(rest.iter().copied());
        all.sort_by(|a, b| a.0.cmp(b.0));
        let entries: Vec<Value> = all
            .iter()
            .map(|(k, e)| write_entry(&self.work, k, e))
            .collect();
        let doc = Value::Obj(vec![
            ("format".into(), s(INDEX_FORMAT)),
            ("entries".into(), Value::Arr(entries)),
        ]);
        let path = index_path(&self.work);
        std::fs::create_dir_all(path.parent().unwrap_or(&self.work)).map_err(io)?;
        crate::emit::write_whole(&path, value_text(&doc).as_bytes()).map_err(io)
    }
}

#[path = "flow_cache_index.rs"]
mod index;
use index::{read_entry, whole, write_entry};
