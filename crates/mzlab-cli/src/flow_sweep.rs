//! `mzlab-cli flow sweep FILES --vary I.N=V1,V2 --out DIR`: the batch of the Flow button once for each combination of parameter values, and what changes in the
//! results. Each trial is the folder of a `flow batch` with those `--set`; a step another trial has done with the same inputs and parameters is taken from it.
//! The trials and the comparison are `mzlab_core::flow::sweep` and `mzlab_feat::flow_sweep`.

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::batch::Batch;
use mzlab_core::flow::sweep::{trials, vary, work, Trial, Vary};
use mzlab_feat::flow_results::Request;
use mzlab_feat::flow_sweep::{Done, Group, Near, Point, Sweep};

use super::args::{args_of, Args};
use super::own::unfinished;
use super::{answer, facts_of, planned, run_groups, settle, warn_roles, Ctx, Known};
use crate::cmd::flow::flow_results_cmd::of_run;
use crate::{exit, Outcome};

const HELP: &str = "mzlab-cli flow sweep: runs the Flow button once for each value of one or more parameters and compares the results (flowsweep/1).

usage: mzlab-cli flow sweep FILE... --out DIR --vary INSTANCE.NAME=V1,V2,V3 [--vary ...] [--one-at-a-time] [--max-trials N]
                            [--match-ppm P] [--match-da D] [--match-rt MIN] [--dry-run] [--json] [options of flow batch]

  FILE...            the files, as in `flow batch`
  --vary I.N=LIST    a parameter of the plan and the values to try: 1,2,5, or a range A:B:STEP, or both; `auto` leaves it as the plan has it (its default or
                     its estimate from the files). `;` separates the values when one has a comma. `algorithm` and `preset` are names too
  --one-at-a-time    the plan as it is, then each value of each --vary alone; without it every combination is a trial
  --max-trials N     refuse a longer list (default 100)
  --match-ppm P      how near two rows of two trials are to be one feature: ppm at high resolution (default 5)
  --match-da D       the same at unit resolution, in Da (default 0.3)
  --match-rt MIN     the same for the retention time (default 0.2)
  --out DIR          DIR/<trial>/ is the folder of a `flow batch` with the values of the trial (DIR/det.min_snr=5/g1/run ...); DIR/sweep.json is the answer,
                     DIR/sweep.csv has one line per trial and DIR/compare/<group>.csv one line per feature with its largest area in each trial
  --dry-run          the trials, their check, how many steps they have and how many are different; no file written
  --json             the flowsweep/1 document on stdout
  others             --set, --preset, --lib, --suspects, --lists, --tp..., --file-role, --file-time, --sample, --polarity, --workers, --budget-mb, --max-runtime
                     (of the whole sweep), --fresh and --progress, as in `flow batch`. --plan does not go with --vary

The trials run one after the other. A step with the same files and parameters in two trials is computed once: values of a parameter late in the plan cost
little, values of the detection cost a detection each. Run the same command again to resume; a value added later computes only what it changes.
The answer counts, per trial, the features, the products (--tp) and what no other trial has, and per group what every trial has and what only one has.
`mzlab-cli flow defaults STEP` lists the parameters of a step, `flow auto FILE...` the steps of the plan, `flow results DIR/<trial>/<group>` the table of a trial.
exit codes: 0 every trial complete, 1 a file or a group failed in a trial, 2 usage, 3 a value the plan refuses (nothing is run), 4 a file is unreadable, 5 --tp molecule not
usable, 6 cannot write, 9 time limit or Ctrl-C";

/// What `flow sweep` adds to the arguments of `flow batch`.
pub(super) struct Own {
    pub(super) vary: Vec<Vary>,
    pub(super) one_at_a_time: bool,
    pub(super) max: usize,
    near: Near,
    /// The arguments of `flow batch`.
    pub(super) rest: Vec<String>,
}

pub(super) fn own_of(args: Vec<String>) -> Result<Own, String> {
    let mut o = Own {
        vary: Vec::new(),
        one_at_a_time: false,
        max: 100,
        near: Near::default(),
        rest: Vec::new(),
    };
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        let mut value = || it.next().ok_or(format!("{x} needs a value"));
        match x.as_str() {
            "--vary" => o.vary.push(vary(&value()?)?),
            "--one-at-a-time" => o.one_at_a_time = true,
            "--max-trials" => {
                let n = value()?;
                let n = n.parse().map_err(|_| format!("{x} {n}: not a number"))?;
                o.max = n;
            }
            "--match-ppm" | "--match-da" | "--match-rt" => {
                let text = value()?;
                let v = text.parse().ok().filter(|v: &f64| v.is_finite() && *v > 0.0);
                let v = v.ok_or(format!("{x} {text}: not a positive number"))?;
                match x.as_str() {
                    "--match-ppm" => o.near.ppm = v,
                    "--match-da" => o.near.da = v,
                    _ => o.near.rt = v,
                }
            }
            "--plan" => return Err("--plan does not go with flow sweep: a plan of yours does not take the values of --vary".into()),
            _ => o.rest.push(x),
        }
    }
    if o.vary.is_empty() {
        return Err("flow sweep needs --vary INSTANCE.NAME=V1,V2".into());
    }
    // in a grid every trial writes its own value, so a `--set` of the same name would count nowhere; one at a time it is the value of the others
    let mut sets = o.rest.windows(2).filter(|w| w[0] == "--set");
    let lost = sets.find_map(|w| {
        let name = w[1].split_once('=')?.0;
        o.vary.iter().find(|v| v.param == name)
    });
    if let Some(v) = lost.filter(|_| !o.one_at_a_time) {
        return Err(format!(
            "--set {0}: {0} is in --vary too, whose values replace it; write the values in --vary only",
            v.param
        ));
    }
    Ok(o)
}

fn usage(message: &str) -> Outcome {
    let message = message.replace("flow batch needs", "flow sweep needs");
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", message))
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome::ok(format!("{HELP}\n").into_bytes());
    }
    let (own, base) = match own_of(args).and_then(|o| Ok((args_of(o.rest.clone())?, o))) {
        Ok((base, own)) => (own, base),
        Err(m) => return usage(&m),
    };
    match facts_of(&base) {
        Ok(known) => run_with(own, base, known),
        Err(o) => o,
    }
}

/// A trial ready to run: its arguments (the values as `--set`, its folder) and its plans.
struct Ready {
    a: Args,
    batch: Batch,
}

/// The sweep for files whose facts are known.
pub(super) fn run_with(own: Own, mut base: Args, known: Known) -> Outcome {
    let list = match trials(&own.vary, own.one_at_a_time, own.max) {
        Ok(t) => t,
        Err(m) => return usage(&m),
    };
    let libs = match settle(&mut base) {
        Ok(l) => l,
        Err(o) => return o,
    };
    let root = base.out.clone().unwrap_or_default();
    // every value is checked before the first trial starts: a wrong one costs no wait
    let mut ready = Vec::new();
    for t in &list {
        match prepare(&own, &base, t, &root, &known) {
            Ok(r) => ready.push(r),
            Err(o) => return o,
        }
    }
    let plans = ready.iter().flat_map(|r| &r.batch.auto.groups);
    let steps = work(
        plans.map(|g| (g.id.as_str(), &g.plan)),
        ready[0].batch.registry(),
    );
    let refused = ready.iter().any(|r| r.batch.code() == exit::INTEGRITY);
    if !base.dry && !refused {
        warn_roles(&ready[0].batch);
        crate::said::say(&format!(
            "{} trials: {} steps, {} different",
            list.len(),
            steps.0,
            steps.1
        ));
    }
    let mut codes = Vec::new();
    for k in 0..ready.len() {
        let done = if base.dry || refused {
            None
        } else {
            // with --fresh only what this command computed counts as done
            let others = (0..list.len()).filter(|&i| i != k && (i < k || !base.fresh));
            let lent = others.map(|i| root.join(&list[i].id));
            // and what the jobs of a queue before this one computed
            let lent = lent.chain(base.lent.iter().cloned()).collect();
            Some((
                lent,
                format!("trial {}/{}: {}", k + 1, list.len(), list[k].id),
            ))
        };
        let Ready { a, batch } = &mut ready[k];
        codes.push(match done {
            None => batch.code(),
            Some((lent, line)) => {
                let ctx = Ctx {
                    out: a.out.clone().unwrap_or_default(),
                    a,
                    facts: known.0.clone(),
                    libs: libs.clone(),
                    lent,
                };
                one_trial(&ctx, batch, &line)
            }
        });
    }
    let groups = groups_of(&ready, &list, &root, base.dry || refused);
    let sweep = Sweep {
        code: mzlab_feat::flow_sweep::code_of(&codes),
        one_at_a_time: own.one_at_a_time,
        vary: &own.vary,
        trials: &list,
        codes: &codes,
        groups: &groups,
        work: steps,
        near: own.near,
    };
    write(&sweep, &base, &root, base.dry || refused, &ready)
}

/// The plans of trial `t`.
fn prepare(
    own: &Own,
    base: &Args,
    t: &Trial,
    root: &Path,
    known: &Known,
) -> Result<Ready, Outcome> {
    let mut a = args_of(own.rest.clone()).map_err(|m| usage(&m))?;
    // one clock for the whole sweep, and the libraries and the molecule already read
    (a.clock, a.start) = (base.clock.clone(), base.start);
    a.max_runtime = base.max_runtime;
    a.plans = base.plans.clone();
    a.opts = base.opts.clone();
    a.opts.sets.extend(t.sets(&own.vary));
    a.out = Some(root.join(&t.id));
    let batch = planned(&a, &known.0, known.1.clone())?;
    Ok(Ready { a, batch })
}

/// Runs one trial and answers its exit code. One the time limit came before leaves its folder as it was.
fn one_trial(ctx: &Ctx, batch: &mut Batch, line: &str) -> u8 {
    if ctx.over() {
        (0..batch.auto.groups.len()).for_each(|k| batch.unreached(k));
        return batch.code();
    }
    if !ctx.a.jsonl {
        crate::said::say(line);
    }
    run_groups(ctx, batch);
    answer(ctx, batch).code
}

/// The groups with the state and the rows each trial left.
fn groups_of(ready: &[Ready], list: &[Trial], root: &Path, planned: bool) -> Vec<Group> {
    let first = &ready[0].batch.auto.groups;
    let group = |(k, g): (usize, &mzlab_core::flow::auto::Group)| {
        let mut done: Vec<Done> = Vec::new();
        let mut tables: Vec<Option<Vec<Point>>> = Vec::new();
        for (r, t) in ready.iter().zip(list) {
            let (state, key) = r.batch.state(k);
            let mut d = Done {
                state: state.into(),
                error_key: key.into(),
            };
            let there = !planned && matches!(state, "complete" | "partial");
            let rows = there.then(|| of_run(&root.join(&t.id).join(&g.id), &Request::default()));
            tables.push(match rows {
                Some(Ok(r)) => Some(r.points()),
                Some(Err(e)) => {
                    d.error_key = e.key.into();
                    None
                }
                None => None,
            });
            done.push(d);
        }
        Group {
            id: g.id.clone(),
            files: g.files.len(),
            unit: g.resolution == "lr",
            done,
            tables,
        }
    };
    first.iter().enumerate().map(group).collect()
}

/// Writes the document and the tables (not in a dry run) and answers the command.
fn write(s: &Sweep, a: &Args, root: &Path, dry: bool, ready: &[Ready]) -> Outcome {
    let made = s.finish();
    let mut files = made.files;
    files.push(("sweep.json".into(), made.json.clone()));
    for (path, text) in files.iter().filter(|_| !dry) {
        let to: PathBuf = root.join(path);
        let folder = to.parent().unwrap_or(root);
        let put = std::fs::create_dir_all(folder)
            .and_then(|()| crate::emit::write_whole(&to, text.as_bytes()));
        if let Err(e) = put {
            return Outcome::fail_error(&crate::emit::output_error(&to, e));
        }
    }
    let mut o = if s.code == exit::TIMEOUT && crate::entry::batch_interrupt::stopped() {
        Outcome::fail_error(&Error::new("err.flow.cancelled"))
    } else {
        Outcome::ok(Vec::new())
    };
    o.stdout = if a.json { made.json } else { made.text }.into_bytes();
    o.code = s.code;
    let first = &ready[0].batch;
    if first.auto.groups.is_empty() {
        o.stderr = super::super::flow_auto::none_planned(&first.auto);
    } else if o.code != 0 && o.stderr.is_empty() {
        if o.code == crate::exit::SELECTOR
            && let Some(message) =
                super::super::flow_auto::selector_error(first.auto.tp.as_ref(), &a.opts)
        {
            o.stderr = message;
            return o;
        }
        let lines = s.trials.iter().zip(ready);
        o.stderr = lines
            .map(|(t, r)| unfinished(&r.batch, &format!("{}/", t.id)))
            .collect();
        let groups = ready.iter().flat_map(|r| &r.batch.auto.groups);
        o = crate::flow_json::refused(o, groups, first.registry());
    }
    o
}

#[cfg(test)]
#[path = "flow_sweep_tests.rs"]
mod tests;
