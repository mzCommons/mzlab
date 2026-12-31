//! `mzlab-cli flow batch FILES [--preset P] [--lib F]... [--suspects F]... [--lists F]... [--set I.N=V]... --out DIR`: the batch of the Flow button. It compiles the plans of `flow auto`, runs each
//! group in `DIR/<group>/run` with the cache of `flow run`, and answers `flowbatch/1`. A file whose job fails is left out and named, the others go on to the table
//! (the group is `partial`); the same command again redoes only the missing work and the alignment those files change. Nothing is decided without a record: every
//! group, file and step has a state, and the document has no times, so the same files give the same bytes whatever the number of workers. Which files go on and what the
//! document says is `mzlab_core::flow::batch`, the code the page runs too.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::auto::{Facts, Group, Options, Skipped};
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

const HELP: &str = "mzlab-cli flow batch: runs the Flow button on many files, group by group (flowbatch/1).

usage: mzlab-cli flow batch FILE... --out DIR [--sample LIST] [--preset P] [--polarity P] [--file-role FILE=ROLE]... [--file-time FILE=MIN]...
                            [--lib FILE]... [--suspects FILE]... [--lists FILE]... [--set INSTANCE.NAME=VALUE]... [--plan GROUP=FILE]... [--workers N] [--budget-mb N] [--tp MOLECULE [--tp-adduct A] [--tp-max N] [--tp-profile P] [--tp-phase PH] [--tp-column TEXT] [--tp-gradient T:B;...] [--tp-confirmed] [--tp-n N [--tp-unit F] [--tp-ends P] [--tp-loss M]]] [--max-runtime TIME]
                            [--fresh] [--dry-run] [--json] [--progress text|jsonl]

  FILE...          the files to process; they are split into groups as `flow auto` does (LC method, polarity, resolution, acquisition)
  --out DIR        DIR/<group>/run is the run folder of each group (the files of the steps, prov.json, report.json); DIR/batch.json is the answer
  --sample LIST    of a file with several samples (.wiff), only these ids (1,3,5 or 2-4); default all, each one an input NAME@ID and a column of the table
  --preset P       auto (default), q1, mrm, hrms or dia
  --polarity P     pos or neg: your answer for the files that declare no polarity (left out as unknown_polarity without it); the others keep theirs
  --file-role F=R  the role of the file F (repeatable), it wins over its name: sample, t0, blank, dark, qc, pool, std, calibration or infusion; NAME@ID for one
                   sample of a .wiff, NAME for all of them
  --file-time F=M  the sampling time of the sample F in minutes (repeatable), it wins over its name; 0 is the time zero, none takes the time away
  --lib FILE       a spectral library for the MS2 match (repeatable)
  --suspects FILE  a suspect list (.mzsus or CSV) to search by mass in the HR groups (repeatable); a CSV row with smiles *CC* and n 3-12 is a polymer
  --lists FILE     the regulatory lists (normative.mzsus, then the lists you imported) to look up the compounds --lib names, by InChIKey (repeatable)
  --set I.N=V      your value for a parameter of the plan; it wins over the preset and over the estimates
  --plan G=FILE    group G runs your plan (mzflow/2) as it is, not the automatic one; its other inputs (samples.json, parent.json, libraries, suspect lists) are read beside it,
                   as `flow auto --out DIR` writes them. --set does not change it. A file of the group that the plan does not read is left out
  --tp MOLECULE    the TP chain of one molecule, as `flow auto --tp`
  --tp-adduct A    the adduct of its products (default: by the polarity of the group)
  --tp-max N       formulas kept per generation (default 200)
  --tp-profile P   the set of reactions: photocatalysis (default), metabolism_I_II, nitrate_photolysis, chlorination or ozonation; join sets with + (photocatalysis+chlorination)
  --tp-phase PH    how the column separates, to read the RT shift of a product as more or less polar: auto (default: the column text, else the gradient, else reversed), reversed (later = less polar), hilic (later = more polar), other or unknown (the RT judges no product)
  --tp-column TEXT the column as the method names it (BEH C18, ZIC-HILIC): with phase auto it names the phase
  --tp-gradient G  the %B of the organic channel as T:B pairs, minutes ascending (0:5;10:95): checks the phase, changes no result
  --tp-confirmed   the roles and times of the files are confirmed: the kinetics step is planned
  --tp-n N         the molecule is a polymer with chains of this length (5 or 3-8), as in `flow auto`
  --tp-unit F      the repeat unit as a formula (C2H3Cl), when MOLECULE is a name
  --tp-ends P      the two ends of a chain, as H/OH;H/acid
  --tp-loss M      a molecule a chain may lose: HCl or HCl:5
  --workers N      threads of each group (default: the cores but one, 1 to 4); the outputs do not depend on it
  --budget-mb N    working memory of the alignment in MB (default: a share of the RAM)
  --max-runtime T  stop starting jobs after T (90s, 20m, 2h) in the whole batch: the groups and files not reached are `not processed`; exit 9
  --fresh          compute every step again
  --dry-run        the plans, their check and the memory budget, no file written
  --json           the flowbatch/1 document on stdout; without it, one line per group and one per file that failed
  --progress jsonl  one JSON line per job on stderr, as `flow run`; a finished step that makes a table to read while the batch
                   runs has `partial`: {\"stage\": groups, products or dig, \"file\": its path, under --out}. Partial rows are not the final result

A file whose job fails (an unreadable or corrupt file) is named with its step and the key of the error, and the group goes on without it: state `partial`, with
the table of the other files. It is `partial` too, with its table, when only the search of --tp fails (a molecule absent from the files). Run the same command again to retry: the finished work comes from the cache, only the missing files and the alignment they change
are done again. A group with one file has no RT correction and nothing to fill; its table has the same columns.
When two HR groups differ only by the polarity, DIR/pairs/<positive>_<negative>.csv lists the compounds seen in both (`table pair` at its defaults), `pairs` of the answer. Cancel is --max-runtime or Ctrl-C: the jobs that
run finish, no new one starts, the memory is freed and the next run resumes.
exit codes: 0 every group complete, 1 a file or a group failed (the rest is written), 2 usage, 3 a plan fails the check, 4 a file is unreadable, 5 --tp molecule not usable, 6 cannot write, 9 time limit";

struct Args {
    files: Vec<PathBuf>,
    sample: Option<Vec<u32>>,
    polarity: Option<i8>,
    roles: Vec<(String, String)>,
    times: Vec<(String, Option<f64>)>,
    libs: Vec<PathBuf>,
    suspects: Vec<PathBuf>,
    lists: Vec<PathBuf>,
    opts: Options,
    plans: Vec<own::Pick>,
    out: Option<PathBuf>,
    workers: usize,
    budget_mb: Option<f64>,
    max_runtime: Option<f64>,
    /// The clock of `--max-runtime` and its time at the start of the command: reading what the files hold counts too.
    clock: limit::Clock,
    start: f64,
    fresh: bool,
    dry: bool,
    json: bool,
    /// `--progress jsonl`: the line of each job on stderr is one JSON object.
    jsonl: bool,
    /// Set by the page of the app (`page.rs`).
    host: Option<page::Host>,
}

impl Args {
    /// The files given with this option.
    fn kind(&mut self, option: &str) -> &mut Vec<PathBuf> {
        match option {
            "--lib" => &mut self.libs,
            "--suspects" => &mut self.suspects,
            _ => &mut self.lists,
        }
    }
}

/// The number of `--budget-mb`.
fn megabytes(word: &str) -> Result<f64, String> {
    word.parse()
        .ok()
        .filter(|&n: &f64| n.is_finite() && n > 0.0)
        .ok_or(format!("--budget-mb {word}: not a positive number"))
}

/// The word of `--progress`: true for JSONL.
fn jsonl(word: &str) -> Result<bool, String> {
    match word {
        "text" => Ok(false),
        "jsonl" => Ok(true),
        p => Err(format!("--progress {p}: expected text or jsonl")),
    }
}

fn args_of(args: Vec<String>) -> Result<Args, String> {
    let clock = limit::wall();
    let mut a = Args {
        files: vec![],
        sample: None,
        polarity: None,
        roles: vec![],
        times: vec![],
        libs: vec![],
        suspects: vec![],
        lists: vec![],
        opts: Options {
            preset: "auto".into(),
            ..Options::default()
        },
        plans: vec![],
        out: None,
        workers: crate::flow::live::default_workers(),
        budget_mb: None,
        max_runtime: None,
        start: clock(),
        clock,
        fresh: false,
        dry: false,
        json: false,
        jsonl: false,
        host: None,
    };
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        let mut value = |what: &str| it.next().ok_or(format!("{x} needs {what}"));
        match x.as_str() {
            "--json" => a.json = true,
            "--dry-run" => a.dry = true,
            "--progress" => a.jsonl = jsonl(&value("text or jsonl")?)?,
            "--fresh" => a.fresh = true,
            "--sample" => {
                let ids = crate::sample_select::parse(&value("ids as 1,3 or 2-4")?);
                a.sample = Some(ids.map_err(|e| crate::error_text::human_error(&e))?);
            }
            "--preset" => a.opts.preset = value("a preset")?,
            "--polarity" => a.polarity = Some(facts::polarity_word(&value("pos or neg")?)?),
            "--file-role" => a.roles.push(facts::role_word(&value("FILE=ROLE")?)?),
            "--file-time" => a.times.push(facts::time_word(&value("FILE=MINUTES")?)?),
            f @ ("--lib" | "--suspects" | "--lists") => a.kind(f).push(value("a file")?.into()),
            "--set" => a.opts.sets.push(value("INSTANCE.NAME=VALUE")?),
            "--plan" => a.plans.push(own::pick(&value("GROUP=FILE")?)?),
            "--out" => a.out = Some(PathBuf::from(value("a folder")?)),
            "--workers" => {
                let n = value("a number")?;
                a.workers = n
                    .parse()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or(format!("--workers {n}: not a positive number"))?;
            }
            "--budget-mb" => a.budget_mb = Some(megabytes(&value("a number of MB")?)?),
            "--max-runtime" => a.max_runtime = Some(limit::parse(&value("a time as 90s, 20m")?)?),
            f if f.starts_with("--tp") => {
                let word = || it.next().ok_or(format!("{f} needs a value"));
                tp_args::flag(&mut a.opts, f, word)
                    .unwrap_or_else(|| Err(format!("unknown option {f}")))?;
            }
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

/// What the whole batch shares.
struct Ctx<'a> {
    a: &'a Args,
    out: PathBuf,
    facts: Vec<(PathBuf, Facts)>,
    libs: Vec<(String, PathBuf)>,
}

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
        let opts = (fresh, ctx.a.budget_mb, style, ctx.limit());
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
    let (mut facts, unreadable) = match facts::read_all(&a.files, a.sample.as_deref()) {
        Ok(x) => x,
        Err(o) => return o,
    };
    facts::answer(&mut facts, a.polarity);
    let given = facts::give_roles(&mut facts, &a.roles);
    if let Err(o) = given.and_then(|()| facts::give_times(&mut facts, &a.times)) {
        return o;
    }
    run_with(a, facts, unreadable)
}

/// The batch for files whose facts are known (`unreadable`: the files `file info` could not read, left out with the reason).
fn run_with(a: Args, facts: Vec<(PathBuf, Facts)>, unreadable: Vec<Skipped>) -> Outcome {
    let mut opts = a.opts.clone();
    // the page has looked the molecule up already, and the user may have chosen among the records
    if a.host.is_none()
        && let Err(o) = tp_args::resolve(&mut opts)
    {
        return o;
    }
    if a.host.is_none() {
        tp_args::read_gradient(&mut opts, &a.files);
    }
    let mut libs = Vec::new();
    for (from, to) in [
        (&a.libs, &mut opts.libraries),
        (&a.suspects, &mut opts.suspects),
        (&a.lists, &mut opts.lists),
    ] {
        for l in from {
            match facts::library_of(l) {
                Ok(x) => {
                    libs.push((x.name.clone(), l.clone()));
                    to.push(x);
                }
                Err(o) => return o,
            }
        }
    }
    let names: Vec<Facts> = facts.iter().map(|(_, f)| f.clone()).collect();
    let mut batch = match Batch::new(names, opts, crate::flow::steps(), unreadable) {
        Ok(x) => x,
        Err(e) => return Outcome::fail_error(&e),
    };
    if let Err(answer) = own::apply(&mut batch, &a.plans) {
        return answer;
    }
    let ctx = Ctx {
        out: a.out.clone().unwrap_or_default(),
        a: &a,
        facts,
        libs,
    };
    for g in &batch.auto.groups {
        if let Some(line) = crate::flow_run::link_warning(&g.plan, &g.samples_json) {
            crate::said::say(&format!("warning: {}: {line}", g.id));
        }
    }
    for k in 0..batch.auto.groups.len() {
        match () {
            () if a.dry => break,
            () if ctx.over() => batch.unreached(k),
            () => run_group(&ctx, &mut batch, k),
        }
    }
    if !a.dry {
        pair_polarities(&ctx, &mut batch);
    }
    answer(&ctx, &batch)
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
    }
    res
}

#[path = "flow_batch_page.rs"]
pub mod page;

#[cfg(test)]
#[path = "flow_batch_tests.rs"]
mod tests;
