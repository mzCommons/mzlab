//! `mzlab-cli flow batch FILES [--preset P] [--lib F]... [--set I.N=V]... --out DIR`: the batch of the Flow button. It compiles the plans of `flow auto`, runs each
//! group in `DIR/<group>/run` with the cache of `flow run`, and answers `flowbatch/1`. A file whose job fails is left out and named, the others go on to the table
//! (the group is `partial`); the same command again redoes only the missing work and the alignment those files change. Nothing is decided without a record: every
//! group, file and step has a state, and the document has no times, so the same files give the same bytes whatever the number of workers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::auto::{compile, Auto, Facts, Group, Options, Skipped};
use mzlab_core::flow::{Plan, Run};

use crate::flow_json::Style;
use crate::flow_out::limit::{self, Limit};
use crate::Outcome;
#[path = "flow_batch_doc.rs"]
mod doc;
#[path = "flow_batch_facts.rs"]
mod facts;

const HELP: &str = "mzlab-cli flow batch: runs the Flow button on many files, group by group (flowbatch/1).

usage: mzlab-cli flow batch FILE... --out DIR [--preset P] [--lib FILE]... [--set INSTANCE.NAME=VALUE]... [--workers N] [--budget-mb N]
                            [--max-runtime TIME] [--fresh] [--dry-run] [--json]

  FILE...          the files to process; they are split into groups as `flow auto` does (LC method, polarity, resolution, acquisition)
  --out DIR        DIR/<group>/run is the run folder of each group (the files of the steps, prov.json, report.json); DIR/batch.json is the answer
  --preset P       auto (default), q1, mrm, hrms or dia
  --lib FILE       a spectral library for the MS2 match (repeatable)
  --set I.N=V      your value for a parameter of the plan; it wins over the preset and over the estimates
  --workers N      threads of each group (default: the cores but one, 1 to 4); the outputs do not depend on it
  --budget-mb N    working memory of the alignment in MB (default: a share of the RAM)
  --max-runtime T  stop starting jobs after T (90s, 20m, 2h) in the whole batch: the groups and files not reached are `not processed`; exit 9
  --fresh          compute every step again
  --dry-run        the plans, their check and the memory budget, no file written
  --json           the flowbatch/1 document on stdout; without it, one line per group and one per file that failed

A file whose job fails (an unreadable or corrupt file) is named with its step and the key of the error, and the group goes on without it: state `partial`, with
the table of the other files. Run the same command again to retry: the finished work comes from the cache, only the missing files and the alignment they change
are done again. A group with one file has no RT correction and nothing to fill; its table has the same columns. Cancel is --max-runtime or Ctrl-C: the jobs that
run finish, no new one starts, the memory is freed and the next run resumes.
exit codes: 0 every group complete, 1 a file or a group failed (the rest is written), 2 usage, 3 a plan fails the check, 4 a file is unreadable, 6 cannot write, 9 time limit";

struct Args {
    files: Vec<PathBuf>,
    libs: Vec<PathBuf>,
    opts: Options,
    out: Option<PathBuf>,
    workers: usize,
    budget_mb: Option<f64>,
    max_runtime: Option<f64>,
    fresh: bool,
    dry: bool,
    json: bool,
}

fn args_of(args: Vec<String>) -> Result<Args, String> {
    let mut a = Args {
        files: vec![],
        libs: vec![],
        opts: Options {
            preset: "auto".into(),
            ..Options::default()
        },
        out: None,
        workers: crate::flow::live::default_workers(),
        budget_mb: None,
        max_runtime: None,
        fresh: false,
        dry: false,
        json: false,
    };
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        let mut value = |what: &str| it.next().ok_or(format!("{x} needs {what}"));
        match x.as_str() {
            "--json" => a.json = true,
            "--dry-run" => a.dry = true,
            "--fresh" => a.fresh = true,
            "--preset" => a.opts.preset = value("a preset")?,
            "--lib" => a.libs.push(PathBuf::from(value("a file")?)),
            "--set" => a.opts.sets.push(value("INSTANCE.NAME=VALUE")?),
            "--out" => a.out = Some(PathBuf::from(value("a folder")?)),
            "--workers" => {
                let n = value("a number")?;
                a.workers = n
                    .parse()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or(format!("--workers {n}: not a positive number"))?;
            }
            "--budget-mb" => {
                let n = value("a number of MB")?;
                a.budget_mb = Some(
                    n.parse()
                        .ok()
                        .filter(|&n: &f64| n.is_finite() && n > 0.0)
                        .ok_or(format!("--budget-mb {n}: not a positive number"))?,
                );
            }
            "--max-runtime" => a.max_runtime = Some(limit::parse(&value("a time as 90s, 20m")?)?),
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            _ => a.files.push(PathBuf::from(x)),
        }
    }
    if a.files.is_empty() {
        return Err("flow batch needs at least one file".into());
    }
    if a.out.is_none() && !a.dry {
        return Err("--out DIR is needed (or --dry-run)".into());
    }
    Ok(a)
}

/// A file of a group at the end: its state and, for a failed one, where and why.
pub(crate) struct FileRec {
    pub file: String,
    pub role: String,
    /// `done`, `error`, `not processed` or `planned`.
    pub state: &'static str,
    pub step: String,
    pub error_key: String,
}

/// What a group came to.
pub(crate) struct GroupRec {
    pub group: Group,
    /// `complete`, `partial`, `failed`, `stopped`, `invalid` or `planned`.
    pub state: &'static str,
    pub files: Vec<FileRec>,
    /// Why the group as a whole failed: the instance and the error key.
    pub problem: Option<(String, String)>,
    /// The last run of the group (the files that went through).
    pub run: Option<Run>,
    /// The instances that would run again to take a failed file in: what follows the step that failed.
    pub then: Vec<String>,
    pub input_bytes: u64,
}

/// The instances that read, directly or not, what `first` makes, in the order of the plan.
fn after(plan: &Plan, first: &str) -> Vec<String> {
    let mut hit = vec![first.to_string()];
    for s in &plan.steps {
        if s.sources().iter().any(|x| hit.iter().any(|h| h == x)) {
            hit.push(s.id.clone());
        }
    }
    hit.remove(0);
    hit
}

/// What the whole batch shares.
struct Ctx<'a> {
    a: &'a Args,
    out: PathBuf,
    reg: Vec<mzlab_core::step::Step>,
    facts: Vec<(PathBuf, Facts)>,
    libs: Vec<(String, PathBuf)>,
    start: f64,
    clock: limit::Clock,
}

impl Ctx<'_> {
    /// The limit for the next run: what is left of `--max-runtime`.
    fn limit(&self) -> Option<Limit> {
        let total = self.a.max_runtime?;
        let left = total - ((self.clock)() - self.start);
        Some(Limit::new(left.max(0.000_001), self.clock.clone()))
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

/// The group as it is for the files still in: `flow auto` again on them (same options, so the same decisions), under the id of `g`.
fn regroup(ctx: &Ctx, g: &Group, keep: &[String]) -> Result<Group, Error> {
    let facts: Vec<Facts> = ctx
        .facts
        .iter()
        .filter(|(_, f)| keep.contains(&f.name))
        .map(|(_, f)| f.clone())
        .collect();
    let auto: Auto = compile(&facts, &ctx.a.opts, &ctx.reg)?;
    match <[Group; 1]>::try_from(auto.groups) {
        Ok([mut n]) => {
            n.id = g.id.clone();
            Ok(n)
        }
        Err(_) => Err(Error::new("err.flow.batch.regroup").with("group", &g.id)),
    }
}

/// The plan of `g` ready to run in `dir`: inputs found and hashed, checked; else the key of what is wrong.
fn ready_plan(
    ctx: &Ctx,
    g: &Group,
    dir: &Path,
) -> Result<(Plan, Plan, HashMap<String, PathBuf>), String> {
    std::fs::create_dir_all(dir)
        .and_then(|_| std::fs::write(dir.join("samples.json"), &g.samples_json))
        .map_err(|_| "err.cli.out".to_string())?;
    let found = ctx.found(dir, &g.files);
    let mut plan = g.plan.clone();
    crate::flow_run::fill_inputs(&mut plan, |n| found[n].clone()).map_err(|e| e.key.to_string())?;
    match crate::flow_run::prepare(plan.clone(), &ctx.reg) {
        Ok(Ok(ready)) => Ok((plan, ready, found)),
        Ok(Err(p)) => Err(p
            .first()
            .map_or("err.flow.check", |p| p.error_key)
            .to_string()),
        Err(e) => Err(e.key.to_string()),
    }
}

/// What a run left of the files of `g`: the inputs whose job failed (file, instance, error key) and the first failure that is not about a file.
type Lost = (Vec<(String, String, String)>, Option<(String, String)>);

fn lost_of(g: &Group, run: &Run) -> Lost {
    let bad = run
        .activities
        .iter()
        .filter_map(|a| a.error.as_ref().map(|e| (a, e)))
        .filter(|(_, e)| e.error_key != limit::KEY);
    let mut files = Vec::new();
    let mut whole = None;
    for (a, e) in bad {
        // a step that reads the files of the group in one job (`features.mrm`) names the file it stopped at in its error
        let named = e.params.iter().filter(|p| p.0 == "file").map(|p| &p.1);
        let mine: Vec<&String> = if e.files.is_empty() {
            named.filter(|f| g.files.contains(f)).collect()
        } else {
            e.files.iter().filter(|f| g.files.contains(f)).collect()
        };
        if mine.is_empty() {
            whole.get_or_insert((a.instance.clone(), e.error_key.clone()));
        }
        files.extend(
            mine.into_iter()
                .map(|f| (f.clone(), a.instance.clone(), e.error_key.clone())),
        );
    }
    (files, whole)
}

/// Runs one group: the full plan, then, while per-file jobs fail, the plan of the files that did not.
fn run_group(ctx: &Ctx, first: &Group) -> GroupRec {
    let dir = ctx.out.join(&first.id);
    let mut rec = GroupRec {
        group: first.clone(),
        state: "failed",
        files: Vec::new(),
        problem: None,
        run: None,
        then: Vec::new(),
        input_bytes: 0,
    };
    let (mut g, mut fresh) = (first.clone(), ctx.a.fresh);
    let mut failed: Vec<(String, String, String)> = Vec::new();
    loop {
        let (plan, ready, found) = match ready_plan(ctx, &g, &dir) {
            Ok(r) => r,
            Err(key) => {
                rec.state = "invalid";
                rec.problem = Some((String::new(), key));
                break;
            }
        };
        let workers = ctx.a.workers.min(g.files.len().max(1) * plan.steps.len());
        let opts = (fresh, ctx.a.budget_mb, Style::default(), ctx.limit());
        let run = crate::flow_out::write_run_kept(
            &plan,
            &ready,
            found,
            dir.join("run"),
            workers,
            None,
            opts,
        )
        .1;
        fresh = false;
        let Some(run) = run else {
            rec.problem = Some((String::new(), "err.cli.out".into()));
            break;
        };
        let (lost, whole) = lost_of(&g, &run);
        let all_lost = lost.len() == g.files.len();
        rec.then.extend(
            lost.iter()
                .flat_map(|(_, step, _)| after(&first.plan, step)),
        );
        let keep: Vec<String> = g
            .files
            .iter()
            .filter(|f| !lost.iter().any(|l| l.0 == **f))
            .cloned()
            .collect();
        failed.extend(lost);
        rec.run = Some(run);
        if whole.is_some() || all_lost {
            rec.problem = whole;
            break;
        }
        if keep.len() == g.files.len() {
            rec.state = match (rec.run.as_ref().and_then(limit::stopped), failed.is_empty()) {
                (Some(_), _) => "stopped",
                (None, true) => "complete",
                (None, false) => "partial",
            };
            break;
        }
        match regroup(ctx, &g, &keep) {
            Ok(n) => g = n,
            Err(e) => {
                rec.problem = Some((String::new(), e.key.to_string()));
                break;
            }
        }
    }
    finish(ctx, first, &g, failed, rec)
}

/// The record of the files of the group, in the order of the group, and the rest of the bookkeeping.
fn finish(
    ctx: &Ctx,
    first: &Group,
    last: &Group,
    failed: Vec<(String, String, String)>,
    mut rec: GroupRec,
) -> GroupRec {
    let idle = if matches!(rec.state, "complete" | "partial") {
        "done"
    } else {
        "not processed"
    };
    rec.files = first
        .files
        .iter()
        .map(|f| {
            let lost = failed.iter().find(|x| x.0 == *f);
            FileRec {
                file: f.clone(),
                role: first
                    .roles
                    .iter()
                    .find(|r| r.file == *f)
                    .map_or(String::new(), |r| r.role.clone()),
                state: match lost {
                    Some(_) => "error",
                    None if last.files.contains(f) => idle,
                    None => "not processed",
                },
                step: lost.map_or(String::new(), |x| x.1.clone()),
                error_key: lost.map_or(String::new(), |x| x.2.clone()),
            }
        })
        .collect();
    rec.then
        .sort_by_key(|i| first.plan.steps.iter().position(|s| s.id == *i));
    rec.then.dedup();
    rec.input_bytes = ctx
        .facts
        .iter()
        .filter(|(_, f)| first.files.contains(&f.name))
        .map(|(_, f)| f.bytes.unwrap_or(0))
        .sum();
    rec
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
    let (mut facts, mut unreadable) = (Vec::new(), Vec::new());
    for f in &a.files {
        match facts::facts_of(f) {
            Ok(x) => facts.push((f.clone(), x)),
            Err(o) if facts.len() + unreadable.len() + 1 == a.files.len() && facts.is_empty() => {
                return o;
            }
            Err(o) => unreadable.push(Skipped {
                file: f
                    .file_name()
                    .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                reason: "unreadable",
                detail: o.stderr.lines().next().unwrap_or("").to_string(),
            }),
        }
    }
    run_with(a, facts, unreadable)
}

/// The batch for files whose facts are known (`unreadable`: the files `file info` could not read, left out with the reason).
fn run_with(a: Args, facts: Vec<(PathBuf, Facts)>, unreadable: Vec<Skipped>) -> Outcome {
    let mut opts = a.opts.clone();
    let mut libs = Vec::new();
    for l in &a.libs {
        match facts::library_of(l) {
            Ok(x) => {
                libs.push((x.name.clone(), l.clone()));
                opts.libraries.push(x);
            }
            Err(o) => return o,
        }
    }
    let reg = crate::flow::steps();
    let all: Vec<Facts> = facts.iter().map(|(_, f)| f.clone()).collect();
    let mut auto = match compile(&all, &opts, &reg) {
        Ok(x) => x,
        Err(e) => return Outcome::fail_error(&e),
    };
    auto.skipped.extend(unreadable);
    let clock = limit::wall();
    let start = clock();
    let a = Args { opts, ..a };
    let ctx = Ctx {
        out: a.out.clone().unwrap_or_default(),
        a: &a,
        reg,
        facts,
        libs,
        start,
        clock,
    };
    let recs: Vec<GroupRec> = auto
        .groups
        .iter()
        .map(|g| {
            if a.dry {
                doc::planned(g, &ctx.facts)
            } else if ctx
                .a
                .max_runtime
                .is_some_and(|t| (ctx.clock)() - ctx.start >= t)
            {
                doc::unreached(g, &ctx.facts)
            } else {
                run_group(&ctx, g)
            }
        })
        .collect();
    doc::answer(&ctx.out, &a, &auto, &recs)
}

#[cfg(test)]
#[path = "flow_batch_tests.rs"]
mod tests;
