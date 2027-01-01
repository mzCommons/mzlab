//! The background conversion queue of the desktop app: each maker's file the page holds is converted to indexed mzML in the cache folder by the very
//! entry of `mzlab-cli file convert` (same bytes), on the threads of `convert` (cores - 1, 1 to 4, fewer when the memory budget does not give each its share:
//! `conv_list` then carries the same notice the CLI prints) and never while an index of Data is being built. The page reads it with
//! `conv_list`, stops it with `conv_cancel` (and a file that leaves the list, `conv_stop.rs`), saves the ready files with `conv_save`; `flow/run` takes a ready mzML instead of converting again.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mzlab_core::Result;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(crate) use crate::conv_run::cause_of;
use crate::conv_stamp::stamp;
use crate::engine::State;
use crate::rpc::{text, Answer};

/// How many index builds of Data are running: the queue waits for them to end.
static INDEXING: AtomicUsize = AtomicUsize::new(0);

/// How many index builds are running now.
pub(crate) fn indexing() -> usize {
    INDEXING.load(Ordering::SeqCst)
}

/// Held while an index is built (`IdxBuilder::write`): the queue leaves the cores to it.
pub(crate) struct Indexing;

impl Indexing {
    pub(crate) fn new() -> Indexing {
        INDEXING.fetch_add(1, Ordering::SeqCst);
        Indexing
    }
}

impl Drop for Indexing {
    fn drop(&mut self) {
        INDEXING.fetch_sub(1, Ordering::SeqCst);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Phase {
    Queued,
    Running,
    Done,
    Failed(String),
    Cancelled,
}

/// One dataset (a `.raw`, a `.wiff` with its scan file, a `.D` folder) and the page files (samples) that come from it.
pub(crate) struct Job {
    /// never reused: a running worker finds its job by this, not by a position that other changes shift
    id: u64,
    root: PathBuf,
    out: PathBuf,
    /// size and date of all the files of the dataset when it was queued: a ready mzML is only good for the same bytes
    stamp: Option<(u64, u64)>,
    pub(crate) names: Vec<(String, u32)>,
    pub(crate) phase: Phase,
    pub(crate) files: Vec<PathBuf>,
    /// (plan label, cause) of the samples the `convert/1` report lists as failed
    pub(crate) causes: Vec<(String, String)>,
    /// up: the user gave the file up; the running conversion ends at its next read
    pub(crate) stop: Arc<AtomicBool>,
}

#[derive(Default)]
pub(crate) struct Inner {
    pub(crate) jobs: Vec<Job>,
    threads: usize,
    next_id: u64,
}

/// A job a worker has taken: what it needs to convert and to report back.
struct Started {
    id: u64,
    root: PathBuf,
    out: PathBuf,
    stamp: Option<(u64, u64)>,
    stop: Arc<AtomicBool>,
}

#[cfg(test)]
impl Inner {
    pub(crate) fn take_for_test(&mut self) -> u64 {
        self.take().expect("a queued job").id
    }

    pub(crate) fn can_take_for_test(&self) -> bool {
        self.jobs.iter().any(|j| {
            j.phase == Phase::Queued
                && !self
                    .jobs
                    .iter()
                    .any(|r| r.phase == Phase::Running && r.root == j.root)
        })
    }

    /// Ends job `id` as a convert/1 report with `files` written and `causes` failed would.
    pub(crate) fn finish_partial_for_test(
        &mut self,
        id: u64,
        files: Vec<PathBuf>,
        causes: Vec<(String, String)>,
    ) {
        self.finish(id, Ok(Converted { files, causes }));
    }

    pub(crate) fn finish_for_test(
        &mut self,
        id: u64,
        r: std::result::Result<Vec<PathBuf>, String>,
    ) {
        self.finish(
            id,
            r.map(|files| Converted {
                files,
                causes: Vec::new(),
            }),
        );
    }
}

impl Inner {
    /// Deletes the mzML of a job that left, unless a newer job of the same dataset writes in that folder.
    fn discard(&self, out: &Path) {
        if !self.jobs.iter().any(|j| j.out == out) {
            let _ = std::fs::remove_dir_all(out);
        }
    }

    /// Marks the first queued job as running; a dataset is never converted by two workers at once (they would share one output folder).
    fn take(&mut self) -> Option<Started> {
        let k = self.jobs.iter().position(|j| {
            j.phase == Phase::Queued
                && !self
                    .jobs
                    .iter()
                    .any(|r| r.phase == Phase::Running && r.root == j.root)
        })?;
        let j = &mut self.jobs[k];
        j.phase = Phase::Running;
        Some(Started {
            id: j.id,
            root: j.root.clone(),
            out: j.out.clone(),
            stamp: j.stamp,
            stop: j.stop.clone(),
        })
    }

    /// Records how job `id` ended; a job that was replaced meanwhile (its dataset changed) is dropped with its result.
    fn finish(&mut self, id: u64, r: std::result::Result<Converted, String>) {
        let Some(k) = self.jobs.iter().position(|j| j.id == id) else {
            return;
        };
        if self.jobs[k].names.is_empty() {
            let gone = self.jobs.remove(k);
            self.discard(&gone.out);
            return;
        }
        if self.jobs[k].stop.load(Ordering::SeqCst) {
            self.jobs[k].phase = Phase::Cancelled; // the user's stop, not a failure
            return;
        }
        match r {
            Ok(c) => {
                let j = &mut self.jobs[k];
                if !c.causes.is_empty() {
                    crate::job_signal::note_failure(); // a report with failed samples is a failure for the icon too
                }
                (j.phase, j.files, j.causes) = (Phase::Done, c.files, c.causes);
            }
            Err(e) => {
                crate::job_signal::note_failure();
                self.jobs[k].phase = Phase::Failed(e);
            }
        }
    }
}

use crate::conv_run::{convert_fresh, Converted};

#[path = "conv_space.rs"]
mod space;
#[path = "conv_stop.rs"]
mod stop;
#[path = "conv_threads.rs"]
mod threads;

#[derive(Default)]
pub(crate) struct Queue {
    pub(crate) inner: Arc<Mutex<Inner>>,
    folder: Mutex<Option<PathBuf>>,
    /// threads at most; 0 = those of `convert` on the budget `auto_mb`
    workers: usize,
    /// the native budget in MB the threads share; 0 = the one of this computer (read once)
    auto_mb: f64,
    native_mb: std::sync::OnceLock<f64>,
    /// the re-check pause of `wait_for_indexing` in ms; 0 = `RECHECK_MS`
    recheck_ms: u64,
}

impl Queue {
    #[cfg(test)]
    pub(crate) fn with_workers(n: usize) -> Queue {
        Queue {
            workers: n,
            ..Queue::default()
        }
    }

    /// A one-worker queue whose job waits `ms` before it re-checks for an index that started after it was queued.
    #[cfg(test)]
    pub(crate) fn with_recheck(ms: u64) -> Queue {
        Queue {
            workers: 1,
            recheck_ms: ms,
            ..Queue::default()
        }
    }

    pub(crate) fn set_folder(&self, dir: PathBuf) {
        space::tidy(&dir);
        *self.folder.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir);
    }

    /// At quit: what the next run may keep, within the cap.
    pub(crate) fn tidy(&self) {
        space::tidy(&self.base());
    }

    fn base(&self) -> PathBuf {
        self.folder
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("mzlab-mzml"))
    }
}

pub(crate) fn lock(m: &Mutex<Inner>) -> std::sync::MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Queue {
    /// Queues the dataset `root` for the page file `name` (sample `id`); a dataset already queued, running or ready only learns the name again.
    pub(crate) fn add(&self, name: &str, id: u32, root: &Path) {
        if self.enqueue(name, id, root, stamp(root)) {
            let inner = self.inner.clone();
            let recheck = Duration::from_millis(if self.recheck_ms > 0 {
                self.recheck_ms
            } else {
                RECHECK_MS
            });
            std::thread::spawn(move || work(inner, recheck));
        }
    }

    /// The queue part of `add`; true when a new worker thread is due.
    pub(crate) fn enqueue(&self, name: &str, id: u32, root: &Path, st: Option<(u64, u64)>) -> bool {
        let key = Sha256::digest(root.to_string_lossy().as_bytes());
        let out = self.base().join(
            key[..8]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
        );
        {
            let mut g = lock(&self.inner);
            let again = |j: &Job| {
                j.root == root
                    && j.stamp == st
                    && !matches!(j.phase, Phase::Cancelled)
                    && !j.stop.load(Ordering::SeqCst)
            };
            match g.jobs.iter().position(again) {
                Some(k) => {
                    if !g.jobs[k].names.iter().any(|(n, _)| n == name) {
                        g.jobs[k].names.push((name.to_string(), id));
                    }
                    false
                }
                None => {
                    // a running conversion of the old bytes stays (its worker holds the output folder) but loses its names:
                    // it is dropped when it ends and the new job waits for it
                    g.jobs
                        .retain(|j| j.root != root || j.phase == Phase::Running);
                    for j in g.jobs.iter_mut().filter(|j| j.root == root) {
                        j.names.clear();
                    }
                    g.next_id += 1;
                    let job_id = g.next_id;
                    g.jobs.push(Job {
                        id: job_id,
                        root: root.to_path_buf(),
                        out,
                        stamp: st,
                        names: vec![(name.to_string(), id)],
                        phase: Phase::Queued,
                        files: Vec::new(),
                        causes: Vec::new(),
                        stop: Arc::default(),
                    });
                    g.threads < self.limit() && {
                        g.threads += 1;
                        true
                    }
                }
            }
        }
    }
}

/// Is the member `name` (`S1.d/analysis.yep`) the data file of a Bruker run kept alone at `path` (`S1.yep`), in no folder of that name?
pub(crate) fn lone_bruker(name: &str, path: &Path) -> bool {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    let [folder, file] = parts[..] else {
        return false;
    };
    let data =
        file.eq_ignore_ascii_case("analysis.yep") || file.eq_ignore_ascii_case("analysis.baf");
    let parent = path.parent().and_then(Path::file_name);
    data && !parent.is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(folder))
}

/// The dataset a sample belongs to: the first member that is not a `.wiff.scan`, taken back up to the folder of a `.D`. The data file of a Bruker run kept
/// alone (`S1.yep` read as `S1.d/analysis.yep`) is in no such folder: it is the dataset itself.
pub(crate) fn dataset_root(members: &[(String, PathBuf)]) -> Option<PathBuf> {
    let (name, path) = members
        .iter()
        .find(|(n, _)| !n.to_lowercase().ends_with(".wiff.scan"))
        .or_else(|| members.first())?;
    let up = name
        .split(['/', '\\'])
        .filter(|s| !s.is_empty())
        .count()
        .saturating_sub(1);
    if lone_bruker(name, path) {
        return Some(path.clone());
    }
    let mut root = path.clone();
    for _ in 0..up {
        root = root.parent()?.to_path_buf();
    }
    Some(root)
}

impl State {
    /// At quit (`main.rs`).
    pub fn tidy_converted(&self) {
        self.queue.tidy();
    }

    pub fn set_convert_folder(&self, dir: PathBuf) {
        self.queue.set_folder(dir);
    }

    /// `conv_add {name}`: queues the maker's file `name` of the list (nothing for a file that is already an mzML).
    pub(crate) fn conv_add(&self, p: &Value) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let nat = self
            .store
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .and_then(|e| e.nat);
        if let Some(nat) = nat
            && let Some(root) = dataset_root(&nat.members)
        {
            self.queue.add(name, nat.id, &root);
        }
        text(self.queue.list().to_string())
    }

    /// `conv_list {}`: `{"jobs": [{name, state: queued|run|done|failed|cancelled, error}]}`.
    pub(crate) fn conv_list(&self, _p: &Value) -> Result<Answer> {
        text(self.queue.list().to_string())
    }

    /// `conv_cancel {name?}`: stops the conversions, waiting and running.
    pub(crate) fn conv_cancel(&self, p: &Value) -> Result<Answer> {
        self.queue.cancel(p["name"].as_str());
        text(self.queue.list().to_string())
    }

    /// `conv_save {dest, names}`: the ready mzML files in the folder `dest`, each under its entry of `names` when there is one; `{saved, kept, own}` (`conv_save.rs`).
    pub fn conv_save(
        &self,
        dest: &Path,
        names: &HashMap<String, String>,
    ) -> Result<crate::conv_save::Saved> {
        self.queue.save(dest, names)
    }

    /// The ready mzML of the page file `name`, for `flow/run`.
    pub(crate) fn conv_ready(&self, name: &str) -> Option<PathBuf> {
        self.queue.ready(name)
    }
}

/// Default pause of the re-check in `wait_for_indexing`.
const RECHECK_MS: u64 = 50;

/// Holds back until no index of Data is being built; the short re-check catches an index that starts just after the job was queued.
fn wait_for_indexing(recheck: Duration) {
    loop {
        while INDEXING.load(Ordering::SeqCst) > 0 {
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(recheck);
        if INDEXING.load(Ordering::SeqCst) == 0 {
            return;
        }
    }
}

fn work(inner: Arc<Mutex<Inner>>, recheck: Duration) {
    loop {
        wait_for_indexing(recheck);
        let s = {
            let mut g = lock(&inner);
            let Some(s) = g.take() else {
                g.threads -= 1;
                crate::heap_rest::soon();
                return;
            };
            s
        };
        // no `catch_unwind`: a panic ends the process (`panic_exit.rs`), nothing could be caught
        let r = space::room(&s.out, s.stamp.map_or(0, |x| x.0))
            .and_then(|()| convert_fresh(&s.root, &s.out, s.stamp, &s.stop));
        lock(&inner).finish(s.id, r);
    }
}

/// The file of a finished job that holds sample `id`.
pub(crate) fn file_of(job: &Job, id: u32) -> Option<PathBuf> {
    match job.files.as_slice() {
        // a lone file belongs to the only sample, unless a sibling failed: then only its own id says whose it is
        [one] if job.causes.is_empty() => Some(one.clone()),
        many => many
            .iter()
            .find(|f| {
                f.file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with(&format!("-{id}.mzML")))
            })
            .cloned(),
    }
}

impl Queue {
    /// The ready mzML of the page file `name`, if its dataset is unchanged since it was converted.
    pub(crate) fn ready(&self, name: &str) -> Option<PathBuf> {
        let g = lock(&self.inner);
        let (j, id) = g.jobs.iter().find_map(|j| {
            j.names
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, id)| (j, *id))
        })?;
        (j.phase == Phase::Done && stamp(&j.root) == j.stamp)
            .then(|| file_of(j, id))
            .flatten()
            .filter(|f| f.is_file())
    }

    /// Conversions waiting or running: what an update would cut.
    pub(crate) fn pending(&self) -> usize {
        lock(&self.inner)
            .jobs
            .iter()
            .filter(|j| matches!(j.phase, Phase::Queued | Phase::Running))
            .filter(|j| !j.stop.load(Ordering::SeqCst))
            .map(|j| j.names.len().max(1))
            .sum()
    }

    pub(crate) fn list(&self) -> Value {
        let g = lock(&self.inner);
        let mut rows = Vec::new();
        for j in &g.jobs {
            for (name, id) in &j.names {
                let (state, error) = match &j.phase {
                    Phase::Queued => ("queued", String::new()),
                    Phase::Running if j.stop.load(Ordering::SeqCst) => ("cancelled", String::new()),
                    Phase::Running => ("run", String::new()),
                    Phase::Done if file_of(j, *id).is_some() => ("done", String::new()),
                    Phase::Done => ("failed", cause_of(j, *id)),
                    Phase::Failed(e) => ("failed", e.clone()),
                    Phase::Cancelled => ("cancelled", String::new()),
                };
                rows.push(json!({ "name": name, "state": state, "error": error }));
            }
        }
        let many = g.jobs.len() > self.limit();
        drop(g);
        match self.notice() {
            Some(n) if many => json!({ "jobs": rows, "notice": n }),
            _ => json!({ "jobs": rows }),
        }
    }
}
