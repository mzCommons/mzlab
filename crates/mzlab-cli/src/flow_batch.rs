//! `mzlab-cli flow batch FILES [--preset P] [--lib F]... [--suspects F]... [--lists F]... [--set I.N=V]... --out DIR`: the batch of the Flow button. It compiles the plans of `flow auto`, runs each
//! group in `DIR/<group>/run` with the cache of `flow run`, and answers `flowbatch/1`. A file whose job fails is left out and named, the others go on to the table
//! (the group is `partial`); the same command again redoes only the missing work and the alignment those files change. Nothing is decided without a record: every
//! group, file and step has a state, and the document has no times, so the same files give the same bytes whatever the number of workers. Which files go on and what the
//! document says is `mzlab_core::flow::batch`, the code the page runs too.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::auto::{Facts, Group, Skipped};
use mzlab_core::flow::batch::{Batch, Lost, Pass, Problem};
use mzlab_core::flow::{Plan, Room, Run};
use mzlab_core::step::Step;

use super::flow_facts as facts;
use super::flow_tp_args as tp_args;
use crate::flow_json::Style;
use crate::flow_out::limit::{self, Limit};
use crate::Outcome;

#[path = "flow_batch_plan.rs"]
mod own;

#[path = "flow_batch_args.rs"]
mod args;
use args::{args_of, Args, HELP};

/// What the whole batch shares.
struct Ctx<'a> {
    a: &'a Args,
    out: PathBuf,
    facts: Vec<(PathBuf, Facts)>,
    libs: Libs,
    /// Other folders of a batch whose steps count as done (the trials of `flow sweep`).
    lent: Vec<PathBuf>,
}

/// The library files of the plans, by the name each has in them.
type Libs = Vec<(String, PathBuf)>;

impl Ctx<'_> {
    /// The limit for the next run: what is left of `--max-runtime`, or a stop requested by Ctrl-C or the page.
    fn limit(&self) -> Option<Limit> {
        let stop = self
            .a
            .host
            .as_ref()
            .map(|h| h.stop.clone())
            .or_else(crate::entry::batch_interrupt::flag);
        if self.a.max_runtime.is_none() && stop.is_none() {
            return None;
        }
        let total = self.a.max_runtime.unwrap_or(f64::INFINITY);
        let left = total - ((self.a.clock)() - self.a.start);
        Some(Limit::new(left.max(0.000_001), self.a.clock.clone()).or_when(stop))
    }

    /// The time is up, or the user asked to stop: no other group starts.
    fn over(&self) -> bool {
        let a = self.a;
        a.host.as_ref().is_some_and(page::Host::stopped)
            || crate::entry::batch_interrupt::stopped()
            || a.max_runtime.is_some_and(|t| (a.clock)() - a.start >= t)
    }

    fn found(&self, dir: &Path, names: &[String]) -> HashMap<String, PathBuf> {
        let mut m = HashMap::new();
        for n in names {
            if let Some((p, _)) = self.facts.iter().find(|(_, f)| f.name == *n) {
                m.insert(n.clone(), p.clone());
            }
        }
        m.insert("samples.json".into(), dir.join("samples.json"));
        for (n, p) in &self.libs {
            m.insert(n.clone(), p.clone());
        }
        m
    }
}

/// The plan of `g` ready to run in `dir`: inputs found and hashed, checked; else the key of what is wrong.
fn ready_plan(
    ctx: &Ctx,
    reg: &[Step],
    g: &Group,
    parent: Option<String>,
    dir: &Path,
) -> Result<(Plan, Plan, HashMap<String, PathBuf>), String> {
    let put = |name: &str, text: &str| crate::emit::write_whole(&dir.join(name), text.as_bytes());
    std::fs::create_dir_all(dir)
        .and_then(|_| put("samples.json", &g.samples_json))
        .and_then(|_| parent.as_ref().map_or(Ok(()), |t| put("parent.json", t)))
        .map_err(|_| "err.cli.out".to_string())?;
    let mut found = ctx.found(dir, &g.files);
    if parent.is_some() {
        found.insert("parent.json".into(), dir.join("parent.json"));
    }
    if let Some((_, file)) = ctx.a.plans.iter().find(|(id, _)| *id == g.id) {
        own::find(&g.plan, file, dir, &mut found)?;
    }
    let mut plan = g.plan.clone();
    crate::flow_run::fill_inputs(&mut plan, |n| found[n].clone()).map_err(|e| e.key.to_string())?;
    match crate::flow_run::prepare(plan.clone(), reg) {
        Ok(Ok(ready)) => Ok((plan, ready, found)),
        Ok(Err(p)) => Err(p
            .first()
            .map_or("err.flow.check", |p| p.error_key)
            .to_string()),
        Err(e) => Err(e.key.to_string()),
    }
}

/// What a run left: the inputs whose job failed, the first failure that is not about a file, the memory of the alignment.
fn pass_of(batch: &Batch, k: usize, g: &Group, run: &Run) -> Pass {
    let mut p = Pass {
        stopped: limit::stopped(run).is_some(),
        align: run.activities.iter().find_map(|a| a.mem.clone()),
        ..Pass::default()
    };
    for a in &run.activities {
        let Some(e) = a.error.as_ref().filter(|e| e.error_key != limit::KEY) else {
            continue;
        };
        if e.error_key == "err.flow.cancelled" {
            p.stopped = true;
            continue;
        }
        // a step that reads the files of the group in one job (`features.mrm`) names the file it stopped at in its error
        let named = e
            .params
            .iter()
            .filter(|x| e.files.is_empty() && x.0 == "file");
        let named = named.map(|x| (&x.1, &e.error_key));
        let mine = e.files.iter().map(|(f, key)| (f, key)).chain(named);
        let before = p.lost.len();
        let mine = mine.filter(|(f, _)| g.files.contains(f));
        p.lost.extend(mine.map(|(file, key)| Lost {
            file: file.clone(),
            step: a.instance.clone(),
            error_key: key.clone(),
        }));
        if p.lost.len() == before {
            let problem = Problem {
                instance: a.instance.clone(),
                error_key: e.error_key.clone(),
                params: e.params.clone(),
            };
            batch.failed(k, &mut p, problem);
        }
    }
    p
}

/// Runs group `k`: the full plan, then, while per-file jobs fail, the plan of the files that did not.
fn run_group(ctx: &Ctx, batch: &mut Batch, k: usize) {
    let mut fresh = ctx.a.fresh;
    if !batch.begin(k) {
        return;
    }
    while let Some(g) = batch.now(k).cloned() {
        let dir = ctx.out.join(&g.id);
        let (plan, ready, found) =
            match ready_plan(ctx, batch.registry(), &g, batch.parent_file(k), &dir) {
                Ok(r) => r,
                Err(key) => return batch.refuse(k, true, &key),
            };
        let workers = ctx.a.workers.min(g.files.len().max(1) * plan.steps.len());
        let style = Style {
            jsonl: ctx.a.jsonl,
            ..Style::default()
        };
        let from = ctx.lent.iter().map(|d| d.join(&g.id).join("run"));
        let reuse = crate::flow_cache::Reuse {
            fresh,
            from: from.collect(),
        };
        let opts = (reuse, ctx.a.budget_mb, style, ctx.limit());
        let out = dir.join("run");
        let host = ctx.a.host.as_ref();
        let tell = |line: &str| {
            host.inspect(|h| (h.tell)(&g.id, line));
        };
        let told: Option<crate::flow_out::Tell> = host.map(|_| &tell as _);
        let ran =
            crate::flow_out::write_run_kept(&plan, &ready, found, out, (workers, told), None, opts)
                .1;
        fresh = false;
        let Some(run) = ran else {
            return batch.refuse(k, false, "err.cli.out");
        };
        let pass = pass_of(batch, k, &g, &run);
        if !batch.report(k, pass) {
            return;
        }
    }
}

/// Pairs the tables of the groups that differ only by the polarity; a pairing that fails leaves the tables and is named in the answer.
fn pair_polarities(ctx: &Ctx, batch: &mut Batch) {
    for t in batch.twins() {
        if ctx.over() {
            batch.twins_failed(&t.csv, "err.flow.cancelled");
            continue;
        }
        let side = |p: &str| std::fs::read(ctx.out.join(p)).map_err(|_| "err.pair.table");
        let made = side(&t.pos).and_then(|pos| {
            let neg = side(&t.neg)?;
            let m = mzlab_feat::pair::pair_text(&t.params, (&t.pos, &pos), (&t.neg, &neg));
            let m = m.map_err(|e| e.key)?;
            let put = |path: &str, text: &str| {
                crate::emit::write_whole(&ctx.out.join(path), text.as_bytes())
            };
            std::fs::create_dir_all(ctx.out.join("pairs"))
                .and_then(|()| put(&t.csv, &m.csv))
                .and_then(|()| put(&t.doc, &m.doc))
                .map_err(|_| "err.cli.out")
        });
        if let Err(key) = made {
            // what an earlier run left is not of these tables
            for p in [&t.csv, &t.doc] {
                let _ = std::fs::remove_file(ctx.out.join(p));
            }
            batch.twins_failed(&t.csv, key);
        }
    }
}

pub(super) fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome::ok(format!("{HELP}\n").into_bytes());
    }
    let a = match args_of(args) {
        Ok(a) => a,
        Err(m) => {
            let err = Error::new("err.cli.usage").with("message", &m);
            return Outcome::fail_error(&err);
        }
    };
    match facts_of(&a) {
        Ok((facts, unreadable)) => run_with(a, facts, unreadable),
        Err(o) => o,
    }
}

/// The files with what they hold and what the user said of them, and the ones that cannot be read.
type Known = (Vec<(PathBuf, Facts)>, Vec<Skipped>);

fn facts_of(a: &Args) -> Result<Known, Outcome> {
    let (mut facts, unreadable) = facts::read_all(&a.files, a.sample.as_deref())?;
    facts::answer(&mut facts, a.polarity);
    facts::give_roles(&mut facts, &a.roles)?;
    facts::give_times(&mut facts, &a.times)?;
    Ok((facts, unreadable))
}

/// The batch for files whose facts are known (`unreadable`: the files `file info` could not read, left out with the reason).
fn run_with(mut a: Args, facts: Vec<(PathBuf, Facts)>, unreadable: Vec<Skipped>) -> Outcome {
    let made = settle(&mut a).and_then(|libs| Ok((planned(&a, &facts, unreadable)?, libs)));
    let (mut batch, libs) = match made {
        Ok(x) => x,
        Err(o) => return o,
    };
    let ctx = Ctx {
        out: a.out.clone().unwrap_or_default(),
        a: &a,
        facts,
        libs,
        lent: a.lent.clone(),
    };
    warn_roles(&batch);
    if !a.dry {
        run_groups(&ctx, &mut batch);
    }
    answer(&ctx, &batch)
}

/// Looks up the molecule and the gradient of the method, and reads the libraries of `a` into its options.
fn settle(a: &mut Args) -> Result<Libs, Outcome> {
    // the page has looked the molecule up already, and the user may have chosen among the records
    if a.host.is_none() {
        tp_args::prepare(&mut a.opts, &a.files)?;
    }
    let mut libs = Vec::new();
    for (from, to) in [
        (&a.libs, &mut a.opts.libraries),
        (&a.suspects, &mut a.opts.suspects),
        (&a.lists, &mut a.opts.lists),
    ] {
        for l in from {
            let x = facts::library_of(l)?;
            libs.push((x.name.clone(), l.clone()));
            to.push(x);
        }
    }
    Ok(libs)
}

/// The plans of the groups, none started.
fn planned(
    a: &Args,
    facts: &[(PathBuf, Facts)],
    unreadable: Vec<Skipped>,
) -> Result<Batch, Outcome> {
    let names: Vec<Facts> = facts.iter().map(|(_, f)| f.clone()).collect();
    let mut batch = Batch::new(names, a.opts.clone(), crate::flow::steps(), unreadable)
        .map_err(|e| Outcome::fail_error(&e))?;
    own::apply(&mut batch, &a.plans)?;
    Ok(batch)
}

/// Says before the start what the search for products will stop on.
fn warn_roles(batch: &Batch) {
    for g in &batch.auto.groups {
        if let Some(line) = crate::flow_run::link_warning(&g.plan, &g.samples_json) {
            crate::said::say(&format!("warning: {}: {line}", g.id));
        }
    }
}

/// Runs the groups one after the other, then pairs the polarities.
fn run_groups(ctx: &Ctx, batch: &mut Batch) {
    for k in 0..batch.auto.groups.len() {
        if ctx.over() {
            batch.unreached(k);
        } else {
            run_group(ctx, batch, k);
        }
    }
    pair_polarities(ctx, batch);
}

/// The automatic budget of one job when `workers` run at once.
fn share_mb(workers: usize) -> f64 {
    mzlab_core::budget_auto::share_mb(mzlab_core::budget_auto::native_auto_mb(), workers)
}

/// The document, the text form and the exit code; `batch.json` is written unless the run was a dry one.
fn answer(ctx: &Ctx, batch: &Batch) -> Outcome {
    let a = ctx.a;
    let room = Room {
        budget_mb: a.budget_mb.unwrap_or_else(|| share_mb(a.workers)),
        workers: a.workers,
    };
    let doc = batch.json(room, &|p| ctx.out.join(p).exists());
    if !a.dry
        && let Err(e) = std::fs::create_dir_all(&ctx.out)
            .and_then(|_| crate::emit::write_whole(&ctx.out.join("batch.json"), doc.as_bytes()))
    {
        return Outcome::fail_error(&crate::emit::output_error(&ctx.out, e));
    }
    let text = if a.json { doc } else { batch.text() };
    let mut res =
        if batch.code() == crate::exit::TIMEOUT && crate::entry::batch_interrupt::stopped() {
            Outcome::fail_error(&Error::new("err.flow.cancelled"))
        } else {
            Outcome::ok(Vec::new())
        };
    res.stdout = text.into_bytes();
    res.code = batch.code();
    if batch.auto.groups.is_empty() {
        res.stderr = super::flow_auto::none_planned(&batch.auto);
    } else if res.code != 0 && res.stderr.is_empty() {
        if res.code == crate::exit::SELECTOR {
            if let Some(message) = super::flow_auto::selector_error(batch.auto.tp.as_ref(), &a.opts)
            {
                res.stderr = message;
                return res;
            }
        }
        res.stderr = own::unfinished(batch, "");
        res = crate::flow_json::refused(res, batch.auto.groups.iter(), batch.registry());
    }
    res
}

#[path = "flow_batch_page.rs"]
pub mod page;
#[path = "flow_queue.rs"]
pub(crate) mod queue;
#[path = "flow_sweep.rs"]
pub(crate) mod sweep;

#[cfg(test)]
#[path = "flow_batch_tests.rs"]
mod tests;
