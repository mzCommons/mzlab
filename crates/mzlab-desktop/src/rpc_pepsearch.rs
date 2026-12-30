//! `lr_pepsearch` {name, fid, query}: the peptides of the FASTA file `fid` in the run `name` (`mzlab_core::pepsearch::route`, the function of the CLI and of the
//! site). It reads the index with a reader of its own, so the engine goes on answering. One search at a time: a new one stops the one before.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use mzlab_core::pepsearch::{route::Proteins, table};
use mzlab_core::routes::Query;
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::rpc::{io_error, text, Answer};

#[derive(Default)]
pub(crate) struct Job {
    done: AtomicUsize,
    all: AtomicUsize,
    stop: AtomicBool,
    /// The run that is searched, from 0, and how many there are: for a study of several.
    run: AtomicUsize,
    runs: AtomicUsize,
}

impl Job {
    pub(crate) fn run(&self, k: usize, runs: usize) {
        self.all.store(0, Ordering::Relaxed);
        self.run.store(k, Ordering::Relaxed);
        self.runs.store(runs, Ordering::Relaxed);
    }

    /// Whether to go on.
    pub(crate) fn step(&self, done: usize, all: usize) -> bool {
        self.done.store(done, Ordering::Relaxed);
        self.all.store(all, Ordering::Relaxed);
        !self.stop.load(Ordering::Relaxed)
    }
}

/// The search that runs.
#[derive(Default)]
pub(crate) struct Board(Mutex<Option<Arc<Job>>>);

impl Board {
    fn job(&self) -> Option<Arc<Job>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn begin(&self) -> Arc<Job> {
        let job = Arc::new(Job::default());
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = g.replace(job.clone()) {
            old.stop.store(true, Ordering::Relaxed);
        }
        job
    }

    pub(crate) fn end(&self, job: &Arc<Job>) {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref().is_some_and(|j| Arc::ptr_eq(j, job)) {
            *g = None;
        }
    }

    fn stop(&self) {
        if let Some(j) = self.job() {
            j.stop.store(true, Ordering::Relaxed);
        }
    }

    /// `{"done", "all"}` in spectra, with `run` and `runs` for a study of several; `{}` when none runs.
    fn json(&self) -> String {
        self.job().map_or("{}".into(), |j| {
            let n = |v: &AtomicUsize| v.load(Ordering::Relaxed);
            let more = match n(&j.runs) {
                0 => String::new(),
                runs => format!(",\"run\":{},\"runs\":{runs}", n(&j.run)),
            };
            format!("{{\"done\":{},\"all\":{}{more}}}", n(&j.done), n(&j.all))
        })
    }
}

impl State {
    /// `_at` is how far the search is, `_stop` ends it, `_csv` {body, table} is a table of an answer.
    pub(crate) fn pepsearch(&self, op: &str, p: &Value) -> Result<Answer> {
        let word = |key: &str| p[key].as_str().unwrap_or("");
        match op {
            _ if op.starts_with("lr_proteins") => return self.proteins(op, p),
            _ if op.starts_with("lr_dia") => return self.dia(op, p),
            "lr_pepsearch_at" => return text(self.peptides.json()),
            "lr_pepsearch_csv" => return text(table::csv(word("body"), word("table"))?),
            "lr_pepsearch_stop" => {
                self.peptides.stop();
                return text("{}");
            }
            _ => {}
        }
        let job = self.peptides.begin();
        let answer = self.found(p, &job);
        self.peptides.end(&job);
        answer
    }

    fn found(&self, p: &Value, job: &Job) -> Result<Answer> {
        let name = p["name"].as_str().unwrap_or("");
        let fid = p["fid"].as_u64().and_then(|n| u32::try_from(n).ok());
        let fasta = self.picked(fid.unwrap_or(0))?.path;
        let bytes = std::fs::read(&fasta).map_err(|e| io_error(&e))?;
        let file = fasta.file_name().unwrap_or_default().to_string_lossy();
        let proteins = Proteins {
            name: &file,
            bytes: &bytes,
        };
        let mut run = self
            .open_index_file(name)
            .map_err(|_| Error::new("err.engine.index").with("name", name))?;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let query = Query::parse(p["query"].as_str().unwrap_or(""));
        let mut step = |done: usize, all: usize| job.step(done, all);
        text(run.peptide_search(&query, &proteins, threads, &mut step)?)
    }
}
