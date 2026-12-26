//! The routes `flow/live/<op>` of `rpc`: a plan that runs on this computer and takes changes while it runs (`mzlab_cli::flow::live::LiveRun`), with the
//! very bodies and answers of `api/flow/sched/<op>` of the site (`new` is `start`) and `cancel`. The conversions the background queue (`conv_queue.rs`)
//! makes are the `convert.mzml` jobs of the plan: the workers leave them to the queue, which tells how they stand (`sync_queue`). One run at a time; its folders
//! are the ones of `flow/run`, so `flow/read` and `flow/report` read what it made, and `finish` gives the `prov/1` of the plan as it stands.

use std::path::PathBuf;
use std::sync::Mutex;

use mzlab_cli::flow::live::{default_workers, Lend, LiveRun};
use mzlab_core::flow::sched::JobId;
use mzlab_core::flow::{parse, FileInput, Plan};
use mzlab_core::step::DataType;
use mzlab_core::{Error, Result};
use serde_json::Value;

use crate::engine::State;
use crate::flow_stage::stage_inputs;
use crate::rpc::{io_error, text, Answer};

/// The run in progress and the folder its inputs are staged in.
struct Live {
    run: LiveRun,
    inputs: PathBuf,
    work: PathBuf,
    /// The plan as the run holds it now (the text `update` last sent).
    plan: String,
}

static LIVE: Mutex<Option<Live>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Live>> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    /// One call: `start {plan, files?, fresh?}` runs the plan (the inputs are staged as `flow/run` does); `update {plan, files?}` replaces it and
    /// answers the jobs to cancel; `events {since}`, `nodes`, `jobs`, `rev`, `pause`, `resume`, `retry {job}`, `unblock {job}` are the calls of the
    /// scheduler of the site; `cancel` stops what runs (the jobs end at their next piece; `retry` runs them again); `finish {llm?}` answers `{prov, dir}` as `flow/run`
    /// does, once no job is left to run; `drop` forgets the run.
    pub(crate) fn flow_live(&self, op: &str, p: &Value) -> Result<Answer> {
        match op {
            "start" | "new" => return self.live_start(p, default_workers()),
            "tables" => return self.flow_tables(p), // the feature tables of the last run (`flow_tables.rs`)
            "table_entry" => return self.flow_table_entry(p), // one .mzfeat chosen from disk (`flow_tables.rs`)
            "drop" => {
                *lock() = None;
                return text("{}");
            }
            _ => {}
        }
        let mut g = lock();
        let live = g.as_mut().ok_or_else(no_run)?;
        if op == "update" {
            return self.live_update(live, p);
        }
        if op == "cancel" {
            live.run.cancel_all();
            return text("{}");
        }
        if op == "finish" {
            return finish(live, p);
        }
        self.sync_queue(&live.run);
        let body = mzlab_core::json::parse(p.to_string().as_bytes())?;
        let answer = live
            .run
            .act(op, &body)
            .or_else(|| live.run.ask(op, &body))
            .ok_or_else(|| Error::new("err.route.unavailable"))?;
        text(answer)
    }

    fn live_start(&self, p: &Value, workers: usize) -> Result<Answer> {
        let plan = plan_text(p)?;
        let parsed = parse(plan.as_bytes())?;
        // the last run ends first: its threads stop and its folders are free
        *lock() = None;
        let root = self.flow_root();
        let (inputs, work) = (root.join("in"), root.join("out"));
        let _ = std::fs::remove_dir_all(&inputs);
        if p["fresh"].as_bool().unwrap_or(false) {
            let _ = std::fs::remove_dir_all(&work);
        }
        for d in [&inputs, &work] {
            std::fs::create_dir_all(d).map_err(|e| io_error(&e))?;
        }
        let named: Vec<_> = parsed.inputs.iter().collect();
        self.stage(&named, p, &inputs)?;
        let claim = self.claims(&parsed);
        let run = LiveRun::start(
            plan.as_bytes(),
            mzlab_cli::flow::steps(),
            &inputs,
            &work,
            workers,
            &claim,
        )?;
        *lock() = Some(Live {
            run,
            inputs,
            work,
            plan,
        });
        text("{}")
    }
}

fn no_run() -> Error {
    Error::new("err.flow.sched")
}

/// The record of the run as `flow/run` answers it: `prov/1` written to the folder (a run folder for `flow/report`) and the folder.
fn finish(live: &Live, p: &Value) -> Result<Answer> {
    let run = live.run.finish()?;
    let prov = mzlab_cli::flow::prov_text(live.plan.as_bytes(), &run);
    let prov = match crate::flow_run::llm_ref(&p["llm"]) {
        Some(l) => mzlab_core::flow::prov_with_llm(&prov, &l),
        None => prov,
    };
    std::fs::write(live.work.join("prov.json"), &prov).map_err(|e| io_error(&e))?;
    text(serde_json::json!({ "prov": prov, "dir": live.work.to_string_lossy() }).to_string())
}

impl State {
    fn live_update(&self, live: &mut Live, p: &Value) -> Result<Answer> {
        let plan = plan_text(p)?;
        let parsed = parse(plan.as_bytes())?;
        // an input the run has not seen yet is staged; one that is staged stays as it is
        let new: Vec<&FileInput> = parsed
            .inputs
            .iter()
            .filter(|f| {
                let name = crate::store::clean(&f.name).unwrap_or(&f.name);
                p["files"][name].is_string() || live.inputs.join(name).symlink_metadata().is_err()
            })
            .collect();
        self.stage(&new, p, &live.inputs)?;
        let cancels = live.run.update(plan.as_bytes(), &self.claims(&parsed))?;
        live.plan = plan;
        text(cancels)
    }

    fn stage(&self, inputs: &[&FileInput], p: &Value, dir: &std::path::Path) -> Result<()> {
        // a maker's file is staged as its mzML: the one the queue has made, else the queue makes it (`held_input`)
        let held = |name: &str| self.held_input(name);
        stage_inputs(inputs, &p["files"], &held, &self.libs, dir)
    }
}

fn plan_text(p: &Value) -> Result<String> {
    match &p["plan"] {
        Value::String(t) => Ok(t.clone()),
        Value::Null => Err(Error::new("err.flow.plan")),
        v => Ok(v.to_string()),
    }
}

impl State {
    /// The conversions of `plan` whose file the queue holds are the queue's: the workers leave them.
    fn claims<'a>(&'a self, plan: &Plan) -> impl Fn(&JobId) -> bool + 'a {
        let steps: Vec<String> = plan
            .steps
            .iter()
            .filter(|i| i.step.split('@').next() == Some("convert.mzml"))
            .map(|i| i.id.clone())
            .collect();
        move |id| {
            let held = self.queue.list();
            let rows = held["jobs"].as_array().map_or(&[][..], Vec::as_slice);
            let item = id.item.as_deref().map(|n| self.data_name(n));
            let queued = |r: &&Value| r["name"].as_str() == item.as_deref();
            steps.contains(&id.instance)
                && rows
                    .iter()
                    .find(queued)
                    .is_some_and(|r| r["state"].as_str() != Some("cancelled"))
        }
    }

    /// Tells the run how the queue stands: a file being converted is a job that runs, one whose mzML is ready is a job done (its file is the output),
    /// one that failed is a job in error; one the queue has dropped goes back to the workers.
    fn sync_queue(&self, run: &LiveRun) {
        let held = self.queue.list();
        for row in held["jobs"].as_array().into_iter().flatten() {
            let Some(name) = row["name"].as_str() else {
                continue;
            };
            for id in run.jobs_of("convert.mzml") {
                if id.item.as_deref().is_none_or(|n| self.data_name(n) != name) {
                    continue;
                }
                match row["state"].as_str() {
                    Some("run") => {
                        run.lend(&id, Lend::Running(None));
                    }
                    Some("done") => {
                        if let Some(path) = self.conv_ready(name) {
                            run.lend(&id, Lend::Done(vec![("mzml", path, DataType::Mzml)]));
                        }
                    }
                    Some("failed") => {
                        let why = row["error"].as_str().unwrap_or("");
                        let e = Error::new("err.flow.convert").with("detail", why);
                        run.lend(&id, Lend::Failed(e));
                    }
                    Some("cancelled") => run.release(&id),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "flow_live_tests.rs"]
mod tests;
