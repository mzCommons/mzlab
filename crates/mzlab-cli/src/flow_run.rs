//! `mzlab-cli flow run PLAN.json`: a whole `mzflow/2` plan on files, with every parameter of the descriptors reachable by `--set`, the inputs found by
//! name with `--in`, one progress line per step on stderr and the run folder (`plan.json`, the files of each step, `prov.json`, `report.json`).
//! Exit codes: 0 done, 1 some step failed, 2 usage, 3 plan not valid, 4 input files. Rules: `docs/agenti/cli-flow.md`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::Error;
use mzlab_core::flow::{
    build_agent, canonical, execute, parse, plan_order, prov_json, Agent, Plan, Platform, Problem,
    Run,
};
use mzlab_core::step::Step;

use crate::flow::{executable, steps, FileRunner, Meter};
pub(crate) use crate::flow_apply::apply_set;
pub use crate::flow_inputs::fill_inputs;
use crate::flow_json::{fail as jfail, invalid, Style};
use crate::Outcome;
use mzlab_core::flow::apply_sets;

pub(crate) const HELP: &str = "mzlab-cli flow run: runs a whole mzflow/2 plan (the plan of the Flow page) on files.

usage: mzlab-cli flow run PLAN.json [--in FILE|FOLDER...] (--out FOLDER | --dry-run [--out FOLDER]) [--set INSTANCE.NAME=VALUE...] [--workers N] [--budget-mb N] [--fresh]
                          [--max-runtime TIME]
                          [--json] [--progress text|jsonl] [--events]

  PLAN.json                the plan; its inputs are files named in it
  --in FILE|FOLDER...      where the inputs are: a file or a run folder (.d, .raw) is matched by its name, any other folder holds the inputs (default: the folder of the plan). An input NAME.mzML that is not there is made from the maker's file that has the sample NAME
  --out FOLDER             the run folder: plan.json (the plan as run), one file per step, prov.json and report.json (not needed with --dry-run)
  --set INSTANCE.NAME=V    a parameter of a step instance (INSTANCE is its id, or the step id when the plan has one instance of it);
                           NAME may also be `algorithm` or `preset`; repeat for more
  --workers N              threads for the steps of a level and the files of a per-file step (default: the cores but one, 1 to 4, as the
                           desktop app; the outputs do not depend on it)
  --budget-mb N            working memory of the alignment in MB (default: a share of the RAM); a series that does not fit in memory is aligned
                           in slabs of m/z, and the outputs are the same bytes whatever N is
  --dry-run                checks the plan, the settings and the inputs and prints what would run; writes nothing. With --out it also says how many
                           steps the run folder would give back (reused) and how many would run (compute)
  --fresh                  computes every step again; without it a step whose inputs, parameters and program are those of a run already in
                           FOLDER is reused (`... reused`, `cached` in prov.json)
  --max-runtime TIME       stop starting jobs after TIME (90s, 20m, 2h); exit 9; run again to resume
  --json                   one JSON document on stdout, flowrun/1 (flowdry/1 with --dry-run; error/1 when the command stops); stderr and files are the same
  --progress jsonl         one JSON line per job on stderr instead of `[3/9] ...`: {\"job\", \"of\", \"instance\", \"step\", \"item\", \"item_name\", \"status\", \"ms\"} (default: text);
                           a finished step whose rows can be read at once has `partial`: {\"stage\": groups, products or dig, \"file\": path}, not the final result
  --events                 the flowlive/1 events of the run on stdout, one JSON line each, as they happen (not with --json); the files and prov.json are the same
  --help                   this text

exit codes: 0 done, 1 a step failed (the others are written), 2 usage, 3 the plan is not valid, 4 an input is missing or does not match, 9 time limit";

/// Arguments of `flow run`.
#[derive(Default)]
pub(crate) struct Args {
    plan: Option<PathBuf>,
    ins: Vec<PathBuf>,
    out: Option<PathBuf>,
    sets: Vec<String>,
    pub(crate) workers: usize,
    dry: bool,
    fresh: bool,
    budget_mb: Option<f64>,
    max_runtime: Option<f64>,
    style: Style,
}

pub(crate) fn parse_args(args: Vec<String>) -> Result<Option<Args>, String> {
    let mut a = Args {
        workers: crate::flow::live::default_workers(),
        ..Args::default()
    };
    let mut it = args.into_iter().peekable();
    while let Some(x) = it.next() {
        let mut value = |what: &str| it.next().ok_or(format!("{x} needs {what}"));
        match x.as_str() {
            "--help" | "-h" => return Ok(None),
            "--out" => a.out = Some(value("a folder")?.into()),
            "--set" => a.sets.push(value("INSTANCE.NAME=VALUE")?),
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
            "--max-runtime" => {
                a.max_runtime = Some(crate::flow_out::limit::parse(&value(
                    "a time as 90s, 20m or 2h",
                )?)?)
            }
            "--dry-run" => a.dry = true,
            "--json" => a.style.json = true,
            "--progress" => match value("text or jsonl")?.as_str() {
                "text" => a.style.jsonl = false,
                "jsonl" => a.style.jsonl = true,
                p => return Err(format!("--progress {p}: expected text or jsonl")),
            },
            "--fresh" => a.fresh = true,
            "--events" => a.style.events = true,
            "--in" => {
                a.ins.push(value("a file or a folder")?.into());
                while let Some(more) = it.next_if(|n| !n.starts_with("--")) {
                    a.ins.push(more.into());
                }
            }
            s if s.starts_with("--") => return Err(format!("unknown option {s}")),
            _ if a.plan.is_none() => a.plan = Some(x.into()),
            _ => return Err(format!("one plan only ({x}); inputs go after --in")),
        }
    }
    if a.plan.is_none() {
        return Err("no plan file".into());
    }
    if a.style.events && (a.style.json || a.dry) {
        return Err("--events does not go with --json or --dry-run".into());
    }
    if a.out.is_none() && !a.dry {
        return Err("--out FOLDER is needed (or --dry-run)".into());
    }
    Ok(Some(a))
}

/// The inputs that are there, and the ones to make from a maker's file (`flow_made_from.rs`).
type Located = (HashMap<String, PathBuf>, Vec<(String, made_from::Origin)>);

/// Where each input of `plan` is: a `--in` file or run folder (`.d`, `.raw`) of that name, else a `--in` folder that has it, else the folder of the plan;
/// an mzML that is in none of them can be a sample of a maker's file there.
fn locate(plan: &Plan, ins: &[PathBuf], plan_dir: &Path) -> Result<Located, (Error, String)> {
    let (mut found, mut made, mut near) = (HashMap::new(), Vec::new(), None);
    let apart = |name: &str| -> Vec<PathBuf> {
        let found = ins.iter().map(|p| crate::flow_set::given_apart(p, name));
        found.flatten().collect()
    };
    for f in &plan.inputs {
        // `NAME@ID` is the sample ID of the dataset NAME (`convert.mzml`, `index.mzidx`): the file or folder is NAME
        let name = crate::flow_set::dataset_name(&f.name);
        let mut hits: Vec<PathBuf> = ins
            .iter()
            .filter_map(|p| crate::flow_set::given(p, name))
            .collect();
        if ins.is_empty() {
            hits.extend(crate::fence::below(plan_dir, name).filter(|p| p.exists()));
        }
        if hits.is_empty() {
            hits = apart(name);
        } else if hits.len() > 1 {
            // two files of one name: the ones that are another input of the plan, `NAME (FOLDER).EXT`, are not this one
            let others = plan.inputs.iter().filter(|o| o.name != f.name);
            let theirs: Vec<PathBuf> = others.flat_map(|o| apart(&o.name)).collect();
            hits.retain(|p| !theirs.contains(p));
        }
        if hits.is_empty() && f.name == name {
            // looked through once, and only when an input is missing
            let near = near.get_or_insert_with(|| {
                let beside = [plan_dir.to_path_buf()];
                made_from::datasets(if ins.is_empty() { &beside } else { ins })
            });
            let mut from = made_from::origins(near, name, &f.sha256);
            if from.len() == 1 {
                made.extend(from.pop().map(|o| (f.name.clone(), o)));
                continue;
            }
            hits = from.iter().map(|o| o.path.clone()).collect();
        }
        match hits.len() {
            1 => found.insert(f.name.clone(), hits.remove(0)),
            0 => {
                let place = if ins.is_empty() {
                    " beside the plan"
                } else {
                    " in the --in paths"
                };
                let err = Error::new("err.cli.input.missing").with("input", &f.name);
                return Err((err, format!("input {} not found{place}", f.name)));
            }
            _ => {
                let at: Vec<String> = hits.iter().map(|p| p.display().to_string()).collect();
                let err = Error::new("err.cli.input.twice").with("input", &f.name);
                return Err((
                    err,
                    format!("input {} found more than once: {}", f.name, at.join(", ")),
                ));
            }
        };
    }
    Ok((found, made))
}

/// The plan ready to run: comparisons checked as written, then expanded, then the whole plan checked again, every step with a native executor;
/// else the problems. A comparison that cannot be expanded is the error itself.
pub(crate) fn prepare(
    plan: Plan,
    reg: &[Step],
) -> mzlab_core::Result<std::result::Result<Plan, Vec<Problem>>> {
    let problems = crate::flow_compare::check(&plan, reg, Platform::current());
    if !problems.is_empty() {
        return Ok(Err(problems));
    }
    let plan = crate::flow_compare::expand(plan, reg)?;
    let mut problems = mzlab_core::flow::check_run(&plan, reg, Platform::current());
    for s in plan.steps.iter().filter(|s| !executable(&s.step)) {
        problems.push(Problem {
            instance: s.id.clone(),
            port: String::new(),
            error_key: "err.flow.step.native",
            params: vec![("step", s.step.clone())],
        });
    }
    Ok(if problems.is_empty() {
        Ok(plan)
    } else {
        Err(problems)
    })
}

/// `instance.port:key` for each problem, the form of `err.flow.check`.
pub(crate) fn problem_text(p: &Problem) -> String {
    let dot = if p.port.is_empty() { "" } else { "." };
    format!("{}{dot}{}:{}", p.instance, p.port, p.error_key)
}

/// The program that ran: the keys of `build_agent` and the SHA-256 of this executable as module `mzlab-cli` (left out when it can't be read).
fn agent() -> Agent {
    // the executable does not change while it runs: hashed once per process, not once per plan
    static SHA: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let mut a = build_agent("mzLab", crate::flow_mzrun::build_commit());
    let sha = SHA.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| std::fs::File::open(p).ok())
            // in pieces: the whole program in memory would be the peak of a small run
            .and_then(|f| mzlab_core::budget::sha256_hex_read(f).ok())
    });
    if let Some(sha) = sha {
        a.modules.push(("mzlab-cli".into(), sha.clone()));
    }
    a
}

/// Runs a checked `plan` with `runner`; returns the run and its `prov/1` text (`plan_sha256` of the text the plan was read from).
pub(crate) fn run_checked(
    plan: &Plan,
    text: &[u8],
    runner: &FileRunner,
    workers: usize,
) -> mzlab_core::Result<(Run, String)> {
    runner.budget.run_with(workers);
    runner.name_columns(plan);
    let mut run = execute(plan, &steps(), runner, workers)?;
    runner.label_inputs(&mut run);
    runner.save_cache()?;
    let prov = prov_text(text, &run);
    Ok((run, prov))
}

/// The `prov/1` text of `run`, for the plan read from `text`.
pub fn prov_text(text: &[u8], run: &Run) -> String {
    // the citation is the first member of the CLI's record; the page (wasm) writes the record without it
    let prov = prov_json(&agent(), Some(&sha256_hex(text)), run);
    crate::citation::after(&prov, "{\"schema\":\"prov/1\",", "")
}

#[path = "flow_run_lines.rs"]
mod lines;
#[path = "flow_made_from.rs"]
pub(crate) mod made_from;
#[cfg(test)]
pub(crate) use lines::{lobes_line, rt_warp_line};
pub(crate) use lines::{memory_advice, progress_line};
/// What `tp.link` of `plan` will stop on with this sample list, in the words of its error; None when it can run or the plan has no such step. The step comes
/// after the long ones, so the commands say it before they start.
pub(crate) fn link_warning(plan: &Plan, samples: &str) -> Option<String> {
    if !plan.steps.iter().any(|s| s.step == "tp.link") {
        return None;
    }
    let list = mzlab_core::samples::from_json(samples.as_bytes()).ok()?;
    let key = match mzlab_core::samples::missing_role(&list) {
        "control" => "err.flow.link.noControl",
        "treated" => "err.flow.link.noTreated",
        _ => return None,
    };
    Some(crate::error_text::human_error(&Error::new(key)))
}

/// What `--dry-run` prints: the inputs where they were found and every instance in order with its canonical parameters.
fn dry_text(
    plan: &Plan,
    reg: &[Step],
    found: &HashMap<String, PathBuf>,
    reuse: Option<(usize, usize)>,
) -> String {
    let mut s = String::from("inputs:\n");
    for f in &plan.inputs {
        let at = found
            .get(&f.name)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        s += &format!("  {}  {at}  ({} bytes)\n", f.name, f.bytes.unwrap_or(0));
    }
    s += "steps, in the order they run:\n";
    let order = plan_order(plan).unwrap_or_default();
    for (k, &i) in order.iter().enumerate() {
        let inst = &plan.steps[i];
        let step = reg
            .iter()
            .find(|x| x.id == inst.step && x.version == inst.version);
        let params = step
            .and_then(|st| canonical(inst, st).ok())
            .map(|r| r.text())
            .unwrap_or_default();
        s += &format!(
            "  [{}/{}] {} ({}) {params}\n",
            k + 1,
            order.len(),
            inst.step_ref(),
            inst.id
        );
    }
    if let Some((reused, compute)) = reuse {
        s += &format!("in the run folder: {reused} steps reused, {compute} to compute\n");
    }
    s
}

/// The plan of `a` as it will run: read, `--set` applied, inputs found and hashed; the plan as written and its checked, expanded form.
type Ready = (Plan, Plan, HashMap<String, PathBuf>);

fn ready(a: &Args, reg: &[Step]) -> Result<Ready, Outcome> {
    let plan_path = a.plan.clone().unwrap_or_default();
    let text = std::fs::read(&plan_path).map_err(|e| {
        let err = Error::new("err.cli.file").with("path", plan_path.display());
        let msg = format!("{}: {e}", plan_path.display());
        jfail(&err, &msg, "check the path of the plan")
    })?;
    let hint = "a plan is {\"format\":\"mzflow/2\",\"inputs\":[..],\"steps\":[..]}; `mzlab-cli flow steps --id STEP --template` writes one to start from";
    let mut plan =
        parse(&text).map_err(|e| jfail(&e, &crate::error_text::human_error(&e), hint))?;
    apply_sets(&mut plan, reg, &a.sets).map_err(|e| {
        // the CLI keeps the text apart from the error: the page reads it from the parameters
        let of = |k: &str| {
            e.params
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.as_str())
        };
        let err = Error::new("err.cli.set")
            .with("set", of("set").unwrap_or(""))
            .with("message", of("message").unwrap_or(""));
        jfail(
            &err,
            of("message").unwrap_or(""),
            "mzlab-cli flow run --help",
        )
    })?;
    let plan_dir = plan_path
        .parent()
        .map_or(PathBuf::from("."), Path::to_path_buf);
    let (mut found, from) = locate(&plan, &a.ins, &plan_dir).map_err(|(err, msg)| {
        jfail(
            &err,
            &msg,
            "pass the file, or the folder that holds it, with --in",
        )
    })?;
    // a dry run writes nothing in the folder of the run
    let scratch = made_from::Scratch::new();
    let dir = match &a.out {
        Some(out) if !a.dry => out.join("inputs"),
        _ => scratch.0.clone(),
    };
    let made = made_from::settle(&mut plan, &from, &dir)
        .map_err(|e| jfail(&e, &e.to_string(), "try `mzlab-cli file convert` on it"))?;
    found.extend(made);
    let hint = "the file differs from the one the plan names (sha256); remove the sha256 from the plan to accept it";
    fill_inputs(&mut plan, |n| found[n].clone()).map_err(|e| jfail(&e, &e.to_string(), hint))?;
    if a.dry {
        // the mzML goes with the scratch folder: the file to look at is the one it was made from
        found.extend(from.into_iter().map(|(name, o)| (name, o.path)));
    }
    match prepare(plan.clone(), reg) {
        Ok(Ok(r)) => Ok((plan, r, found)),
        Ok(Err(problems)) => Err(invalid(&problems)),
        Err(e) => Err(jfail(
            &e,
            &e.to_string(),
            "fix the plan in the Flow page or with --set",
        )),
    }
}

/// `mzlab-cli flow run ARGS...` (the arguments after `flow run`).
pub fn run(args: Vec<String>, meter: Option<Meter>) -> Outcome {
    let a = match parse_args(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => {
            let err = Error::new("err.cli.usage").with("message", &e);
            return jfail(&err, &e, "mzlab-cli flow run --help");
        }
    };
    let reg = steps();
    let (plan, ready, found) = match ready(&a, &reg) {
        Ok(r) => r,
        Err(o) => return o,
    };
    let list = ready
        .inputs
        .iter()
        .find(|f| f.ty.as_deref() == Some("samples"));
    let list = list.and_then(|f| std::fs::read_to_string(found.get(&f.name)?).ok());
    if let Some(line) = list.and_then(|text| link_warning(&ready, &text)) {
        crate::said::say(&format!("warning: {line}"));
    }
    if a.dry {
        let probe =
            |out: &PathBuf| crate::flow_out::probe_found(&ready, found.clone(), out, a.fresh);
        let reuse = match a.out.as_ref().map(probe).transpose() {
            Ok(r) => r,
            Err(e) => return jfail(&e, &e.to_string(), "mzlab-cli flow run --help"),
        };
        let text = if a.style.json {
            crate::flow_json::dry_json(&ready, &reg, &found, reuse)
        } else {
            dry_text(&ready, &reg, &found, reuse)
        };
        return Outcome::ok(text.into_bytes());
    }
    let out = a.out.unwrap_or_default();
    let limit = a
        .max_runtime
        .map(|s| crate::flow_out::limit::Limit::new(s, crate::flow_out::limit::wall()));
    let opts = (a.fresh, a.budget_mb, a.style, limit);
    // no more threads than jobs: a plan has at most steps x files of them; the choice is logged
    let most = (plan.steps.len() * found.len().max(1)).max(1);
    let workers = a.workers.min(most);
    let note = (workers < a.workers).then(|| {
        format!(
            "note: --workers {} lowered to {workers}: the plan has at most {most} jobs\n",
            a.workers
        )
    });
    let mut o = crate::flow_out::write_run(&plan, &ready, found, out, workers, meter, opts);
    o.stderr = note.unwrap_or_default() + &o.stderr;
    o
}

/// Reads, checks and runs a workflow file; returns the run and its `prov/1` text. Files of the plan are read from `dir`, outputs written to `work`.
pub fn run_plan(
    text: &[u8],
    dir: &Path,
    work: &Path,
    workers: usize,
    meter: Option<Meter>,
) -> mzlab_core::Result<(Run, String)> {
    crate::flow_out::run_plan_cached(text, dir, work, workers, meter, None)
}
