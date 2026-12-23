//! The routes `flow/batch/<op>` of `rpc`: the batch of the Flow page (`flow-batch-desktop.js`) run by the engine of `mzlab-cli flow batch`, so the folder
//! `batch/` of the Flow folder holds the files the command would write. The files are the ones registered with the app, a maker's file as the mzML the
//! background queue makes. One batch at a time; the call `start` answers at the end, the page follows it with `events`.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mzlab_cli::flow::batch_page as page;
use mzlab_core::flow::auto::{Facts, Skipped};
use mzlab_core::flow::auto_input as input;
use mzlab_core::{Error, Result};
use serde_json::{json, Value};

use crate::engine::State;
use crate::rpc::{io_error, text, Answer};

/// The bytes one call of `read` gives at most.
const PIECE: u64 = 8 << 20;

/// The batch that runs, or the last one.
#[derive(Default)]
struct Now {
    running: bool,
    stop: Arc<AtomicBool>,
    events: Arc<Mutex<Vec<Value>>>,
}

static NOW: Mutex<Option<Now>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Says that no batch runs, whichever way `start` ends.
struct Ends;

impl Drop for Ends {
    fn drop(&mut self) {
        lock(&NOW).iter_mut().for_each(|n| n.running = false);
    }
}

impl State {
    /// `room {}` answers `{mb, workers}`; `start {files, preset, sets, libraries: [{name, text}], tp?, unreadable}` runs the batch and answers `flowbatch/1`
    /// (`files`: the facts the page keeps); `events {since}` the `flowlive/1` events after the first `since`, each `{group, event}`; `cancel {}` starts no other
    /// job; `read {path, at}` the bytes of an output from `at`, `PIECE` at most, its size in the first 8.
    pub(crate) fn flow_batch(&self, op: &str, p: &Value) -> Result<Answer> {
        match op {
            "room" => {
                let r = page::room();
                text(json!({ "mb": r.budget_mb, "workers": r.workers }).to_string())
            }
            "start" => {
                let r = self.batch_start(p);
                crate::job_signal::note_result(&r);
                r
            }
            "events" => {
                let since = p["since"].as_u64().unwrap_or(0) as usize;
                let list = lock(&NOW).as_ref().map(|n| n.events.clone());
                let list = list.unwrap_or_default();
                let list = lock(&list);
                text(Value::from(list.get(since..).unwrap_or_default().to_vec()).to_string())
            }
            "cancel" => {
                if let Some(n) = lock(&NOW).as_ref().filter(|n| n.running) {
                    n.stop.store(true, Ordering::SeqCst);
                    crate::job_signal::note_cancel();
                }
                text("{}")
            }
            "read" => read(&self.batch_root(), p),
            _ => Err(Error::new("err.route.unavailable")),
        }
    }

    fn batch_root(&self) -> PathBuf {
        self.flow_root().join("batch")
    }

    fn batch_start(&self, p: &Value) -> Result<Answer> {
        let out = self.batch_root();
        let (stop, events) = {
            let mut now = lock(&NOW);
            if now.as_ref().is_some_and(|n| n.running) {
                return Err(Error::new("err.cli.run.busy").with("path", out.display()));
            }
            let n = now.insert(Now {
                running: true,
                ..Now::default()
            });
            (n.stop.clone(), n.events.clone())
        };
        let _end = Ends;
        let _busy = crate::busy::hold(crate::busy::Kind::Flow);
        let libs = libraries(&self.flow_root().join("batch-lib"), &p["libraries"])?;
        let sets: Vec<&str> = p["sets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let preset = p["preset"].as_str().unwrap_or("auto");
        let mut opts = input::options(preset, "[]", &sets.join("\n"))?;
        if p["tp"].is_object() {
            opts.tp = Some(input::tp_request(&p["tp"].to_string())?);
        }
        let mut unreadable = input::unread(&list_text(&p["unreadable"]))?;
        let names = fresh(&self.flow_root().join("batch-files"))?;
        let files = self.held_files(
            input::facts_list(&list_text(&p["files"]))?,
            &stop,
            &mut unreadable,
        );
        let files: Result<Vec<_>> = files.into_iter().map(|f| named(f, &names)).collect();
        let request = page::Request {
            files: files?,
            unreadable,
            opts,
            libs,
            out,
        };
        let tell: page::Tell = Box::new(move |group, line| {
            if let Ok(event) = serde_json::from_str::<Value>(line) {
                lock(&events).push(json!({ "group": group, "event": event }));
            }
        });
        text(page::run(request, page::Host { stop, tell })?)
    }

    /// The path of each file, waiting for the mzML of a maker's file; a file that is gone or was not converted is left out with the reason.
    fn held_files(
        &self,
        facts: Vec<Facts>,
        stop: &AtomicBool,
        lost: &mut Vec<Skipped>,
    ) -> Vec<(PathBuf, Facts)> {
        // all of them join the queue first, so that it works on several at once
        let maker: HashMap<String, bool> = facts
            .iter()
            .map(|f| (f.name.clone(), self.conv_ensure(&f.name)))
            .collect();
        let mut held = Vec::new();
        for f in facts {
            let found = match maker[&f.name] {
                true => self.converted(&f.name, stop),
                false => self
                    .held_input(&f.name)
                    .ok_or_else(|| "not open in Data".into()),
            };
            match found {
                Ok(path) => held.push((path, f)),
                Err(detail) => lost.push(Skipped {
                    file: f.name,
                    reason: "unreadable",
                    detail,
                }),
            }
        }
        held
    }

    /// The mzML the queue makes of `name`; the reason when it fails, or when the user stops the batch first.
    fn converted(&self, name: &str, stop: &AtomicBool) -> std::result::Result<PathBuf, String> {
        loop {
            if let Some(p) = self.conv_ready(name) {
                return Ok(p);
            }
            let held = self.queue.list();
            let mut rows = held["jobs"].as_array().into_iter().flatten();
            let row = rows.find(|r| r["name"].as_str() == Some(name));
            let state = row.and_then(|r| r["state"].as_str()).unwrap_or("");
            if !matches!(state, "queued" | "run") {
                let why = row.and_then(|r| r["error"].as_str()).unwrap_or("");
                return Err(why.to_string());
            }
            if stop.load(Ordering::SeqCst) {
                return Err("stopped".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

fn list_text(v: &Value) -> String {
    match v.is_array() {
        true => v.to_string(),
        false => "[]".into(),
    }
}

/// The folder `dir`, empty.
fn fresh(dir: &Path) -> Result<PathBuf> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| io_error(&e))?;
    Ok(dir.to_path_buf())
}

/// The steps name a file after its path, and a file can have another name on disk than in the page: a sample of a `.wiff`, the second of two files with one
/// name. Such a file is given as a link in `dir` with the name of the page (a copy where the disk has no links).
fn named((path, f): (PathBuf, Facts), dir: &Path) -> Result<(PathBuf, Facts)> {
    if path.file_stem() == Path::new(&f.name).file_stem() || path.is_dir() {
        return Ok((path, f));
    }
    let ext = path.extension().unwrap_or_default();
    let to = dir.join(Path::new(&crate::store::clean(&f.name)?).with_extension(ext));
    crate::flow_run::link(&path, &to).map_err(|e| io_error(&e))?;
    Ok((to, f))
}

/// Writes the libraries of the page in `dir`, which holds nothing else.
fn libraries(dir: &Path, list: &Value) -> Result<Vec<PathBuf>> {
    fresh(dir)?;
    let mut out = Vec::new();
    for l in list.as_array().into_iter().flatten() {
        let to = dir.join(crate::store::clean(l["name"].as_str().unwrap_or(""))?);
        let body = l["text"].as_str().unwrap_or("");
        std::fs::write(&to, body).map_err(|e| io_error(&e))?;
        out.push(to);
    }
    Ok(out)
}

/// A piece of the output `path` of the last batch: the size of the file (8 bytes, little endian) and the bytes from `at`.
fn read(root: &Path, p: &Value) -> Result<Answer> {
    let name = Path::new(p["path"].as_str().unwrap_or(""));
    if name.components().count() == 0
        || name
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(Error::new("err.file.unreadable").with("name", name.display()));
    }
    let mut f = std::fs::File::open(root.join(name)).map_err(|e| io_error(&e))?;
    let size = f.metadata().map_err(|e| io_error(&e))?.len();
    let mut out = size.to_le_bytes().to_vec();
    f.seek(SeekFrom::Start(p["at"].as_u64().unwrap_or(0)))
        .and_then(|_| f.take(PIECE).read_to_end(&mut out))
        .map_err(|e| io_error(&e))?;
    Ok(Answer::Bytes(out))
}
