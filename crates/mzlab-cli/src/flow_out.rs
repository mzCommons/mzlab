//! The run folder of `mzlab-cli flow run`: `plan.json` (the plan as run), the files of the steps, `prov.json` and `report.json`, and the exit code.
//! Called by `flow_run.rs` once the plan, the settings and the inputs are checked; `probe_plan` counts the cache hits of a plan (`flow/reuse`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mzlab_core::flow::{parse, plan_json, plan_order, Plan, Run};

use crate::flow::live::LiveRun;
use crate::flow::{steps, DoneFn, FileRunner, Meter};
use mzlab_core::budget::sha256_hex;
use mzlab_core::error::Error;

use crate::emit::write_whole as whole;
use crate::flow_cache::Reuse;
use crate::flow_json::{fail, Style, JSONL_MARK};
use crate::flow_run::{fill_inputs, prepare, problem_text, prov_text, run_checked};
use crate::Outcome;
use limit::Limit;

#[path = "flow_blank.rs"]
pub(crate) mod blank;
#[path = "flow_limit.rs"]
pub(crate) mod limit;
#[path = "flow_lock.rs"]
pub(crate) mod lock;

/// Runs `ready` (the checked, expanded form of `plan`) with the inputs `found` and writes the run folder `out`; the steps whose result is already in
/// the cache of `out` are taken again, unless `fresh`; `budget_mb` fixes the memory of the alignment.
pub(crate) fn write_run(
    plan: &Plan,
    ready: &Plan,
    found: HashMap<String, PathBuf>,
    out: PathBuf,
    workers: usize,
    meter: Option<Meter>,
    opts: (bool, Option<f64>, Style, Option<Limit>),
) -> Outcome {
    let opts = (opts.0.into(), opts.1, opts.2, opts.3);
    write_run_kept(plan, ready, found, out, (workers, None), meter, opts).0
}

/// Told every `flowlive/1` event of a run, one line each.
pub(crate) type Tell<'a> = &'a dyn Fn(&str);

/// The output of the run at `path` that could not be written: exit 6.
fn unwritten(path: &Path, e: std::io::Error) -> Outcome {
    let err = crate::emit::output_error(path, e);
    fail(
        &err,
        &crate::error_text::human_error(&err),
        lock::NOT_WRITABLE,
    )
}

/// `write_run` that also hands back the `Run` (None when the folder could not be written or the plan could not start): `flow batch` reads from it which files failed.
/// With `tell` the events of the run go to it, and nothing to stdout.
pub(crate) fn write_run_kept(
    plan: &Plan,
    ready: &Plan,
    found: HashMap<String, PathBuf>,
    out: PathBuf,
    (workers, tell): (usize, Option<Tell>),
    meter: Option<Meter>,
    (reuse, budget_mb, st, limit): (Reuse, Option<f64>, Style, Option<Limit>),
) -> (Outcome, Option<Run>) {
    if let Err(e) = std::fs::create_dir_all(&out) {
        return (unwritten(&out, e), None);
    }
    let _lock = match lock::RunLock::take(&out) {
        Ok((l, left)) => {
            if let Some(n) = left {
                crate::said::say(&format!("note: {n}"));
            }
            l
        }
        Err(b) => {
            let (err, msg, hint) = lock::busy_error(&out, b);
            return (fail(&err, &msg, &hint), None);
        }
    };
    let text = plan_json(plan);
    let mut order: Vec<String> = plan_order(ready)
        .unwrap_or_default()
        .into_iter()
        .map(|k| ready.steps[k].id.clone())
        .collect();
    let steps = order.len();
    if st.jsonl {
        order.push(JSONL_MARK.into());
    }
    let runner = FileRunner::located(&out, found, order, meter, reuse.fresh)
        .borrowing(&reuse.from)
        .armed(budget_mb, limit)
        .cut_said(st.cut_said);
    let mut lost = None;
    if let Err(e) = whole(&out.join("plan.json"), text.as_bytes()) {
        return (unwritten(&out.join("plan.json"), e), None);
    }
    let at = (out.as_path(), workers);
    let ran = {
        if let Some(t) = tell {
            run_events(ready, text.as_bytes(), runner, at, &mut |line| t(line))
        } else if st.events {
            run_events(ready, text.as_bytes(), runner, at, &mut |line| {
                print(line, &mut lost)
            })
        } else {
            run_checked(ready, text.as_bytes(), &runner, workers)
        }
    };
    let (run, prov) = match ran {
        Ok(r) => r,
        Err(e) => {
            let hint = "fix the plan in the Flow page or with --set";
            return (fail(&e, &e.to_string(), hint), None);
        }
    };
    if !st.cut_said {
        crate::flow_convert_notes::say_reused(&run);
    }
    if let Err(e) = whole(&out.join("prov.json"), prov.as_bytes()) {
        return (unwritten(&out.join("prov.json"), e), Some(run));
    }
    let run_report = crate::flow_report::report(&out)
        .and_then(|c| whole(&out.join("report.json"), c.as_bytes()).map_err(crate::flow::io));
    if let Err(e) = run_report {
        let err = Error::new("err.cli.out").with("path", out.join("report.json").display());
        let hint = "prov.json and the files of the steps are written";
        return (fail(&err, &format!("report.json: {e}"), hint), Some(run));
    }
    let blank = blank::of_run(&run, &out);
    let mut o = blank::announce(summary(&run, steps, &out), &blank);
    if st.json {
        let plan_sha = sha256_hex(text.as_bytes());
        o.stdout = crate::flow_json::run_json(o.code, &out, &plan_sha, &run, &blank).into_bytes();
    }
    (crate::stderr::after_lines(o, lost), Some(run))
}

/// The exit code and the last lines on stderr: every step done, or the ones that failed or did not run.
fn summary(run: &Run, steps: usize, out: &Path) -> Outcome {
    let mut o = summary_of(run, steps, out);
    limit::finish(run, &mut o, out);
    o
}

fn summary_of(run: &Run, steps: usize, out: &Path) -> Outcome {
    let failed: Vec<&str> = run
        .activities
        .iter()
        .filter(|a| a.error.is_some())
        .map(|a| a.instance.as_str())
        .collect();
    let mut stderr = String::new();
    let code = if failed.is_empty() && run.skipped.is_empty() {
        stderr += &format!("done: {steps} steps; outputs in {}\n", out.display());
        0
    } else {
        stderr += &format!("error: failed {}", failed.join(", "));
        if !run.skipped.is_empty() {
            stderr += &format!("; not run {}", run.skipped.join(", "));
        }
        stderr += "\n";
        // a memory refusal said in words, once per step, with the next step to try
        let mut told: Vec<&str> = Vec::new();
        for a in &run.activities {
            let Some(e) = a.error.as_ref() else { continue };
            let get = |k: &str| {
                e.params
                    .iter()
                    .find(|(n, _)| n == k)
                    .map(|(_, v)| v.clone())
            };
            let advice = crate::flow_run::memory_advice(&e.error_key, &get, &a.instance);
            if !advice.is_empty() && !told.contains(&a.instance.as_str()) {
                told.push(&a.instance);
                stderr += &format!("{}: {}\n", a.instance, advice.trim_start());
            }
        }
        let samples = run
            .activities
            .iter()
            .filter_map(|a| a.error.as_ref())
            .map(|e| match crate::flow_digl::pairnotes::hint(&e.error_key) {
                h if h.is_empty() => crate::error_text::default_hint(&e.error_key).to_string(),
                h => h.to_string(),
            })
            .find(|h| !h.is_empty())
            .map(|h| format!("{h}; "))
            .unwrap_or_default();
        stderr += &format!(
            "hint: {samples}the other outputs, prov.json and report.json are in {}\n",
            out.display()
        );
        1
    };
    Outcome {
        code,
        stdout: Vec::new(),
        stderr,
        error: None,
    }
}

/// `run_plan` that keeps the cache of `work` (`Some(fresh)`; `fresh` recomputes every step): a step whose key is there is taken again (`cached`).
pub fn run_plan_cached(
    text: &[u8],
    dir: &Path,
    work: &Path,
    workers: usize,
    meter: Option<Meter>,
    fresh: Option<bool>,
) -> mzlab_core::Result<(Run, String)> {
    run_plan_notify(text, dir, work, workers, meter, fresh, None)
}

/// `run_plan_cached` that also calls `done` after each job, for a caller that shows the run while it goes.
pub fn run_plan_notify(
    text: &[u8],
    dir: &Path,
    work: &Path,
    workers: usize,
    meter: Option<Meter>,
    fresh: Option<bool>,
    done: Option<DoneFn>,
) -> mzlab_core::Result<(Run, String)> {
    let mut plan = parse(text)?;
    fill_inputs(&mut plan, |n| dir.join(crate::flow_set::dataset_name(n)))?;
    let plan = prepare(plan, &steps())?.map_err(|problems| {
        let list: Vec<String> = problems.iter().map(problem_text).collect();
        mzlab_core::flow::check_error(&problems).with("problems", list.join(" "))
    })?;
    // one writer per folder; a run without a cache (`fresh` None) keeps nothing there
    let _lock = match fresh {
        Some(_) => Some(
            lock::RunLock::take(work)
                .map_err(|b| {
                    let (err, msg, hint) = lock::busy_error(work, b);
                    err.with("message", msg).with("hint", hint)
                })?
                .0,
        ),
        None => None,
    };
    let runner = FileRunner::cached(dir, work, meter, fresh).with_done(done);
    run_checked(&plan, text, &runner, workers)
}

/// Prints an event on stdout. The first line that cannot be written goes to `lost` and ends the lines, not the run: its result is the folder.
fn print(line: &str, lost: &mut Option<std::io::Error>) {
    use std::io::Write;
    if lost.is_none() {
        let mut out = std::io::stdout().lock();
        *lost = writeln!(out, "{line}").and_then(|_| out.flush()).err();
    }
}

/// Runs the checked plan `ready` like `run_checked` and gives `tell` the `flowlive/1` events, one line each, as they happen (`flow run --events` prints
/// them); returns the run and its `prov/1` text (`text` is the plan as it was read).
pub(crate) fn run_events(
    ready: &Plan,
    text: &[u8],
    runner: FileRunner,
    (dir, workers): (&Path, usize),
    tell: &mut dyn FnMut(&str),
) -> mzlab_core::Result<(Run, String)> {
    let live = LiveRun::with_runner(ready.clone(), steps(), runner, dir, (workers, &|_| false))?;
    let mut seq = 0;
    loop {
        let idle = live.wait_idle(std::time::Duration::from_millis(100));
        for (n, line) in live.event_lines(seq) {
            tell(&line);
            seq = n;
        }
        if idle {
            let run = live.finish()?;
            let prov = prov_text(text, &run);
            return Ok((run, prov));
        }
    }
}

/// `(reused, to_compute)` in steps of the plan (not jobs: a per-file step counts once). A step is reused when every one of its jobs is in the
/// cache; the steps after a miss cannot be known to be reused, so they count as to compute. The index of the cache is never written.
pub fn probe_plan(text: &[u8], dir: &Path, work: &Path) -> mzlab_core::Result<(usize, usize)> {
    let mut plan = parse(text)?;
    fill_inputs(&mut plan, |n| dir.join(crate::flow_set::dataset_name(n)))?;
    let plan = prepare(plan, &steps())?.map_err(|problems| {
        let list: Vec<String> = problems.iter().map(problem_text).collect();
        mzlab_core::flow::check_error(&problems).with("problems", list.join(" "))
    })?;
    probe(&plan, FileRunner::cached(dir, work, None, Some(false)))
}

/// `probe_plan` of a checked plan whose inputs are already found (`flow run --dry-run --out`): `fresh` reuses nothing.
pub(crate) fn probe_found(
    plan: &Plan,
    found: HashMap<String, PathBuf>,
    out: &Path,
    fresh: bool,
) -> mzlab_core::Result<(usize, usize)> {
    let mut runner = FileRunner::located(out, found, Vec::new(), None, fresh);
    runner.progress = None;
    probe(plan, runner)
}

fn probe(plan: &Plan, runner: FileRunner) -> mzlab_core::Result<(usize, usize)> {
    let seen = Arc::new(Mutex::new(HashMap::<String, bool>::new()));
    let log = seen.clone();
    let done: DoneFn = Arc::new(move |id, _, _, cached, _| {
        let mut m = log.lock().unwrap_or_else(|e| e.into_inner());
        let all = m.entry(id.to_string()).or_insert(true);
        *all &= cached;
    });
    let mut runner = runner.with_done(Some(done));
    runner.probe = true;
    // not `run_checked`: it saves the cache, and a probe leaves the index as it is
    mzlab_core::flow::execute(plan, &steps(), &runner, 1)?;
    let seen = seen.lock().unwrap_or_else(|e| e.into_inner());
    let reused = seen.values().filter(|c| **c).count();
    let total = plan
        .steps
        .iter()
        .map(|s| s.id.as_str())
        .collect::<HashSet<_>>()
        .len();
    Ok((reused, total.saturating_sub(reused)))
}

/// The working memory of the jobs of a run (`FileRunner::budget`): `--budget-mb` as given, else the automatic budget of this computer shared by the
/// jobs that run at once (`budget_auto::share_mb`), so that `--workers N` and the live run of the desktop app fit together in it.
pub(crate) struct Budget {
    /// MB of `--budget-mb`, else the automatic budget of this computer.
    pub(crate) mb: f64,
    /// `mb` is the one of `--budget-mb`: it is not shared.
    given: bool,
    /// The jobs that run at once (`run_with`).
    workers: std::sync::atomic::AtomicUsize,
}

impl Budget {
    pub(crate) fn auto() -> Budget {
        Budget {
            mb: mzlab_core::budget_auto::native_auto_mb(),
            given: false,
            workers: std::sync::atomic::AtomicUsize::new(1),
        }
    }

    pub(crate) fn given(mb: f64) -> Budget {
        Budget {
            mb,
            given: true,
            workers: std::sync::atomic::AtomicUsize::new(1),
        }
    }

    /// The run starts `workers` jobs at once.
    pub(crate) fn run_with(&self, workers: usize) {
        self.workers
            .store(workers.max(1), std::sync::atomic::Ordering::Relaxed);
    }

    /// The working memory in MB of a step that a run starts once, not once per file: it is not shared. The automatic budget is a quarter of the RAM,
    /// so a file step that runs beside it still fits.
    pub(crate) fn whole_mb(&self) -> f64 {
        self.mb
    }

    /// The working memory in MB of one job.
    pub(crate) fn job_mb(&self) -> f64 {
        if self.given {
            return self.mb;
        }
        mzlab_core::budget_auto::share_mb(
            self.mb,
            self.workers.load(std::sync::atomic::Ordering::Relaxed),
        )
    }
}

#[cfg(test)]
#[path = "flow_badindex_tests.rs"]
mod badindex_tests;
