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
use mzlab_core::flow::{parse, FileInput};
use mzlab_core::{Error, Result};
use serde_json::{json, Value};

use crate::engine::State;
use crate::flow_runs as runs;
use crate::flow_stage::stage_inputs;
use crate::libraries::Folder;
use crate::rpc::{io_error, text, Answer};

/// The bytes one call of `read` gives at most.
const PIECE: u64 = 8 << 20;
/// The end of the name of what SIRIUS or GNPS2 said of a table.
const HITS: &str = ".hits.json";
/// What the page keeps of a comparison of runs, in the folder of the first one (flow-button-sweep.js).
const COMPARED: &str = "comparison.json";

/// The batch that runs, or the last one; `run` is its name among the kept runs.
#[derive(Default)]
struct Now {
    run: String,
    running: bool,
    stop: Arc<AtomicBool>,
    events: Arc<Mutex<Vec<Value>>>,
}

static NOW: Mutex<Option<Now>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn busy(out: &Path) -> Error {
    Error::new("err.cli.run.busy").with("path", out.display())
}

/// Says that no batch runs, whichever way `start` ends.
struct Ends;

impl Drop for Ends {
    fn drop(&mut self) {
        lock(&NOW).iter_mut().for_each(|n| n.running = false);
    }
}

impl State {
    /// `room {}` answers `{mb, workers}`; `start {files, preset, sets, libraries: [{name, sha256, text, kind?}], plans: [{group, plan, texts}], tp?, unreadable}` runs the
    /// batch and answers `flowbatch/1` (`files`: the facts the page keeps; a `text` can be `installed:ID`); `events {since}` the `flowlive/1` events after the first `since`, each `{group, event}`; `cancel {}` starts no other
    /// job; `signals {group, files, most}` the `signals/1` of each file the group has read; `read {path, at}` the bytes of an output from `at`, `PIECE` at most, its size in the first 8; `keep {path, text}` writes what another program said of
    /// a table beside it (`TABLE.hits.json`), or takes it away without a text. `run` in `start`, `signals`, `read` and `keep` names a kept run (`flow_runs.rs`), nothing is the
    /// last batch; `runs {}` lists the kept ones and `forget {run}` deletes one.
    pub(crate) fn flow_batch(&self, op: &str, p: &Value) -> Result<Answer> {
        let run = runs::named(p)?;
        let out = runs::out(&self.flow_root(), run);
        match op {
            "room" => {
                let r = page::room();
                text(json!({ "mb": r.budget_mb, "workers": r.workers }).to_string())
            }
            "start" => {
                let r = self.batch_start(run, p);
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
            "signals" => signals(&out, p),
            "read" => read(&out, p),
            "keep" => keep(&out, p),
            "runs" => text(runs::list(&self.flow_root()).to_string()),
            "forget" => {
                // held to the end: no start can take the folder meanwhile
                let now = lock(&NOW);
                if now.as_ref().is_some_and(|n| n.running && n.run == run) {
                    return Err(busy(&out));
                }
                runs::forget(&self.flow_root(), run)?;
                text("{}")
            }
            _ => Err(Error::new("err.route.unavailable")),
        }
    }

    fn batch_start(&self, run: &str, p: &Value) -> Result<Answer> {
        let root = self.flow_root();
        let out = runs::out(&root, run);
        let (stop, events) = {
            let mut now = lock(&NOW);
            if now.as_ref().is_some_and(|n| n.running) {
                return Err(busy(&out));
            }
            let n = now.insert(Now {
                run: run.into(),
                running: true,
                ..Now::default()
            });
            (n.stop.clone(), n.events.clone())
        };
        let _end = Ends;
        let _busy = crate::busy::hold(crate::busy::Kind::Flow);
        let given = |kind: &str, folder: &str| {
            let list = p["libraries"].as_array().into_iter().flatten();
            // a library has no kind, or one this engine does not know
            let of = |l: &&Value| match l["kind"].as_str() {
                Some(k @ ("suspects" | "lists")) => k == kind,
                _ => kind.is_empty(),
            };
            let list: Vec<Value> = list.filter(of).cloned().collect();
            libraries(&root.join(folder), &list, &self.libs)
        };
        let libs = given("", "batch-lib")?;
        let suspects = given("suspects", "batch-suspects")?;
        let lists = given("lists", "batch-lists")?;
        let plans = plans(&root.join("batch-plans"), &p["plans"], &self.libs)?;
        runs::begin(&root, run, p)?;
        forget_hits(&out);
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
        let names = fresh(&root.join("batch-files"))?;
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
            suspects,
            lists,
            plans,
            lent: runs::others(&root, run),
            out,
        };
        let tell: page::Tell = Box::new(move |group, line| {
            if let Ok(event) = serde_json::from_str::<Value>(line) {
                lock(&events).push(json!({ "group": group, "event": event }));
            }
        });
        text(page::run(request, page::Host { stop, tell })?)
    }

    /// The spectra that the search `step` of a saved run read from the indexes (`body` is the packed run of `flow_library_needs`): from the folder of the
    /// run `run` (empty: the last batch), or from the files open in Data that the run names. Empty when one of them is not there.
    pub(crate) fn library_rows(&self, run: &str, step: &str, body: &[u8]) -> Result<String> {
        let bad = || Error::new("err.flow.json");
        let all = mzlab_core::zip::unpack(body).map_err(|_| bad())?;
        let prov = all.iter().find(|f| f.0 == "prov.json").ok_or_else(bad)?;
        let prov: Value = serde_json::from_slice(prov.1).map_err(|_| bad())?;
        let list = |d: PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten();
        let out = runs::out(&self.flow_root(), runs::named(&json!({ "run": run }))?);
        let groups = list(out).flat_map(|g| list(g.path().join("run")));
        let mut near: Vec<PathBuf> = groups.map(|f| f.path()).filter(|p| p.is_file()).collect();
        for key in prov["entity"]
            .as_object()
            .into_iter()
            .flat_map(|e| e.keys())
        {
            let Some(name) = key.strip_prefix("file:") else {
                continue;
            };
            let mut store = self.store.lock().unwrap_or_else(|e| e.into_inner());
            let held = store.get(name).map(|e| e.path);
            drop(store);
            let source = self.disk_input(name);
            near.extend(self.conv_ready(name).into_iter().chain(held).chain(source));
        }
        page::library_rows(body, step, &near)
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
            // named as on the disk: the engine reads the maker's file itself, as the command does
            let source = self.disk_input(&f.name);
            let found = match maker[&f.name] {
                _ if source.is_some() => source.ok_or_else(String::new),
                true => self.converted(&f.name, stop),
                false => self
                    .held_input(&f.name)
                    .ok_or_else(|| "not open in Data".into()),
            };
            let gone = || "moved or deleted since it was opened".to_string();
            match found.and_then(|path| path.exists().then_some(path).ok_or_else(gone)) {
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

/// Puts the libraries of the page in `dir`, which holds nothing else: the text of a file, or a link to an installed one.
fn libraries(dir: &Path, list: &[Value], installed: &Folder) -> Result<Vec<PathBuf>> {
    fresh(dir)?;
    let mut out = Vec::new();
    for l in list {
        let name = l["name"].as_str().unwrap_or("");
        let file = FileInput {
            name: name.into(),
            sha256: l["sha256"].as_str().unwrap_or("").into(),
            ..FileInput::default()
        };
        stage_inputs(
            &[&file],
            &json!({ name: l["text"] }),
            &|_| None,
            installed,
            dir,
        )?;
        out.push(dir.join(crate::store::clean(name)?));
    }
    Ok(out)
}

/// Writes the plans the user made in Advanced as the files `flow batch --plan` takes, each in the folder of its group with the inputs the page holds beside it.
fn plans(dir: &Path, list: &Value, installed: &Folder) -> Result<Vec<(String, PathBuf)>> {
    fresh(dir)?;
    let mut out = Vec::new();
    for p in list.as_array().into_iter().flatten() {
        let (group, text) = (p["group"].as_str(), p["plan"].as_str().unwrap_or(""));
        let group = group.unwrap_or("").to_string();
        let at = fresh(&dir.join(crate::store::clean(&group)?))?;
        let plan = parse(text.as_bytes())?;
        let mine = |f: &&FileInput| p["texts"][&f.name].is_string();
        let beside: Vec<_> = plan.inputs.iter().filter(mine).collect();
        stage_inputs(&beside, &p["texts"], &|_| None, installed, &at)?;
        std::fs::write(at.join("mzflow.json"), text).map_err(|e| io_error(&e))?;
        out.push((group, at.join("mzflow.json")));
    }
    Ok(out)
}

/// Takes away what other programs said of the tables of the last batch: the rows can be others now.
fn forget_hits(out: &Path) {
    let list = |d: PathBuf| std::fs::read_dir(d).into_iter().flatten().flatten();
    for g in list(out.to_path_buf()) {
        for f in list(g.path().join("run")) {
            if f.file_name().to_string_lossy().ends_with(HITS) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
}

/// The path of an output under the folder of the batch, never outside it.
fn inside(root: &Path, p: &Value) -> Result<PathBuf> {
    let name = Path::new(p["path"].as_str().unwrap_or(""));
    let normal = |c| matches!(c, Component::Normal(_));
    if name.components().count() == 0 || !name.components().all(normal) {
        return Err(Error::new("err.file.unreadable").with("name", name.display()));
    }
    Ok(root.join(name))
}

/// Writes `TABLE.hits.json` beside a table of the batch or the comparison of a sweep (`COMPARED`), or removes it (`text` null). No other file can be written.
fn keep(root: &Path, p: &Value) -> Result<Answer> {
    let to = inside(root, p)?;
    let table = to.to_str().and_then(|t| t.strip_suffix(HITS));
    let beside = table.is_some_and(|t| Path::new(&format!("{t}.mzfeat")).is_file());
    if !beside && to != root.join(COMPARED) {
        return Err(Error::new("err.file.unreadable").with("name", to.display()));
    }
    match p["text"].as_str() {
        Some(t) => std::fs::write(&to, t),
        None if to.exists() => std::fs::remove_file(&to),
        None => Ok(()),
    }
    .map_err(|e| io_error(&e))?;
    text("{}")
}

/// The strongest signals of `files` in the run of `group`, in that order: what the detection of each wrote, `null` for a file it has not read yet.
fn signals(root: &Path, p: &Value) -> Result<Answer> {
    let run = inside(root, &json!({ "path": p["group"] }))?.join("run");
    let most = p["most"].as_u64().unwrap_or(0) as usize;
    let mut held = Vec::new();
    for at in std::fs::read_dir(run).into_iter().flatten().flatten() {
        let at = at.path();
        if at.extension().is_none_or(|e| e != "mzfeatf") {
            continue;
        }
        let mut f = std::fs::File::open(&at).map_err(|e| io_error(&e))?;
        let size = f.metadata().map_err(|e| io_error(&e))?.len();
        // a file still being written is one not read yet
        let Ok((meta, _)) = mzlab_feat::store::read_meta_rows_from(&mut f, size) else {
            continue;
        };
        let source = mzlab_feat::store::origin_from_meta(&meta).inputs;
        held.push((source.into_iter().next().unwrap_or_default().0, f, size));
    }
    let mut out = Vec::new();
    for name in p["files"].as_array().into_iter().flatten() {
        // the engine can read a maker's file as the mzML made of it: the name of the page, but for the extension (`named`)
        let name = name.as_str().unwrap_or("");
        let stem = |n: &str| Path::new(n).file_stem().map(|s| s.to_os_string());
        let k = held.iter().position(|h| h.0 == name);
        let k = k.or_else(|| held.iter().position(|h| stem(&h.0) == stem(name)));
        out.push(match k {
            Some(k) => {
                let (_, f, size) = &mut held[k];
                mzlab_feat::signals::signals_json(f, *size, most)?
            }
            None => "null".into(),
        });
    }
    text(format!("[{}]", out.join(",")))
}

/// A piece of the output `path` of the last batch: the size of the file (8 bytes, little endian) and the bytes from `at`.
fn read(root: &Path, p: &Value) -> Result<Answer> {
    let mut f = std::fs::File::open(inside(root, p)?).map_err(|e| io_error(&e))?;
    let size = f.metadata().map_err(|e| io_error(&e))?.len();
    let mut out = size.to_le_bytes().to_vec();
    f.seek(SeekFrom::Start(p["at"].as_u64().unwrap_or(0)))
        .and_then(|_| f.take(PIECE).read_to_end(&mut out))
        .map_err(|e| io_error(&e))?;
    Ok(Answer::Bytes(out))
}
