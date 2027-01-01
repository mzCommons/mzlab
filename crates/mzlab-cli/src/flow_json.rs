//! JSON answers of `mzlab-cli` for agents (`--json`): `flowcheck/1`, `flowdry/1`, `flowrun/1`, `error/1` and the JSONL progress line, written beside
//! the text forms of `flow_run.rs` and `flow_out.rs`, which stay as they are (stderr never changes).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::auto::Group;
use mzlab_core::flow::{canonical, plan_order, Job, Plan, Platform, Problem, Run};
use mzlab_core::json::{Out, Value};
use mzlab_core::step::Step;

use crate::flow_run::problem_text;
use crate::Outcome;

#[path = "flow_check.rs"]
mod check;
pub(crate) use check::check;

/// Last element of the instance order that asks `progress_line` for JSONL: the instances come first, so their positions do not move.
pub(crate) const JSONL_MARK: &str = "\u{1}jsonl";
/// How a command answers: `json` puts one document on stdout; `jsonl` writes the progress lines of a run as JSON.
#[derive(Clone, Copy, Default)]
pub(crate) struct Style {
    pub json: bool,
    pub jsonl: bool,
    pub events: bool, // `--events`: the `flowlive/1` events of the run on stdout
}

fn params_obj(o: &mut Out, params: &[(&str, String)]) {
    o.raw("{");
    for (k, (name, v)) in params.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" })
            .str(name)
            .raw(":")
            .str(v);
    }
    o.raw("}");
}

/// Where in the plan the problem sits, the way the file spells it: `det.params.zzz` (a parameter), `det.in.index` (a port), the instance id,
/// or `steps` for a problem of the plan as a whole.
pub(crate) fn problem_path(p: &Problem) -> String {
    if p.instance.is_empty() {
        return "steps".into();
    }
    if !p.port.is_empty() {
        return format!("{}.in.{}", p.instance, p.port);
    }
    match p.params.iter().find(|(k, _)| *k == "param") {
        Some((_, name)) => format!("{}.params.{name}", p.instance),
        None => p.instance.clone(),
    }
}

/// One line for stderr: the problem, its path and its values (`det:err.flow.param.unknown at det.params.zzz (param=zzz)`).
fn problem_line(p: &Problem) -> String {
    let values: Vec<String> = p.params.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let tail = if values.is_empty() {
        String::new()
    } else {
        format!(" ({})", values.join(", "))
    };
    format!("{} at {}{tail}", problem_text(p), problem_path(p))
}

fn problem(o: &mut Out, p: &Problem) {
    o.raw("{\"instance\":")
        .str(&p.instance)
        .raw(",\"port\":")
        .str(&p.port)
        .raw(",\"error_key\":")
        .str(p.error_key)
        .raw(",\"path\":")
        .str(&problem_path(p))
        .raw(",\"params\":");
    params_obj(o, &p.params);
    o.raw("}");
}
fn problem_list(o: &mut Out, problems: &[Problem]) {
    o.raw("[");
    for (k, p) in problems.iter().enumerate() {
        o.raw(if k > 0 { "," } else { "" });
        problem(o, p);
    }
    o.raw("]");
}

/// `flowcheck/1`: whether the plan is valid and every problem, in the order `flow::check` gives them.
pub(crate) fn check_json(problems: &[Problem]) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"flowcheck/1\",\"valid\":")
        .raw(if problems.is_empty() { "true" } else { "false" })
        .raw(",\"problems\":");
    problem_list(&mut o, problems);
    o.raw("}\n");
    o.0
}

/// `error/1`: the exit code, the key and parameters of the error, its text without `error: `, the hint, the command that failed; `problems`
/// (plan not valid) only when there are some. Built once, by `contract::finish`, for every command that fails.
pub(crate) fn error_json(
    code: u8,
    f: &crate::Failure,
    message: &str,
    command: &str,
    report: Option<&str>,
) -> String {
    let params: Vec<(&str, String)> = f
        .params
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let mut o = Out::default();
    o.raw("{\"schema\":\"error/1\",\"code\":")
        .int(i64::from(code))
        .raw(",\"error_key\":")
        .str(&f.key)
        .raw(",\"params\":");
    params_obj(&mut o, &params);
    o.raw(",\"message\":")
        .str(message)
        .raw(",\"hint\":")
        .str(&f.hint)
        .raw(",\"command\":")
        .str(command);
    if let Some(p) = &f.problems {
        o.raw(",\"problems\":").raw(p);
    }
    if let Some(r) = report {
        o.raw(",\"report\":").raw(r);
    }
    o.raw("}");
    // a `report` lists its items on lines of their own; JSON strings escape their newlines, so none of these is data
    o.0.retain(|c| c != '\n');
    o.0.push('\n');
    o.0
}
/// The failure of `flow run`/`flow check` with its code, text and hint (stderr as ever; `error/1` is written by the dispatcher).
pub(crate) fn fail(err: &Error, msg: &str, hint: &str) -> Outcome {
    let mut o = Outcome {
        code: crate::exit::code_of(err),
        stdout: Vec::new(),
        stderr: format!("error: {msg}\nhint: {hint}\n"),
        error: None,
    };
    o.error = Some(Box::new(crate::Failure {
        key: err.key.to_string(),
        params: err
            .params
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        hint: hint.to_string(),
        problems: None,
        message: String::new(),
    }));
    o
}

/// The hint of an invalid plan: a step with no wired `samples` input names the commands that write one, a parameter problem names `estimate` and `flow defaults`, else the general one.
fn invalid_hint(problems: &[Problem]) -> String {
    let no_samples = problems
        .iter()
        .any(|p| p.port == "samples" && p.error_key == "err.flow.port.missing");
    // a parameter out of range, of the wrong type or unknown: the values the data suggest and the limits are one call away
    let params = problems
        .iter()
        .any(|p| p.error_key.starts_with("err.flow.param."));
    let key = |k: &str| problems.iter().any(|p| p.error_key == k);
    if no_samples {
        crate::samples_import::say("err.cli.samples.missing", &[])
    } else if key("err.flow.type") {
        "fix the plan in the Flow page or with --set; a step that reads an index takes the output of index.mzidx, not a file: wire the file into index.mzidx (input `type` \"raw\" for an mzML or a maker's file); ports and types: mzlab-cli flow steps --id STEP".to_string()
    } else if key("err.flow.port.unknown") {
        "fix the plan in the Flow page or with --set; the output ports of a step are in mzlab-cli flow steps --id STEP (`out`)".to_string()
    } else if params {
        "fix the plan in the Flow page or with --set; values measured on your files: mzlab-cli estimate FILE... --emit-set PLAN.json; limits and defaults: mzlab-cli flow defaults STEP".to_string()
    } else {
        "fix the plan in the Flow page or with --set".to_string()
    }
}

/// Exit 3 for a plan that is not valid: one problem per line on stderr, and the list of problems in the `error/1` document.
pub(crate) fn invalid(problems: &[Problem]) -> Outcome {
    let list: Vec<String> = problems.iter().map(problem_text).collect();
    let lines: Vec<String> = problems
        .iter()
        .map(|p| format!("  {}", problem_line(p)))
        .collect();
    let hint = invalid_hint(problems);
    let msg = format!("the plan is not valid:\n{}", lines.join("\n"));
    let err = mzlab_core::flow::check_error(problems).with("problems", list.join(" "));
    let mut o = fail(&err, &msg, &hint);
    let mut j = Out::default();
    problem_list(&mut j, problems);
    if let Some(f) = o.error.as_mut() {
        f.problems = Some(j.0);
    }
    o
}

/// `o` with the reason its groups cannot run: what the check says of each plan with a problem, the same line once (two trials of `flow sweep` can share it).
pub(crate) fn refused<'a>(
    mut o: Outcome,
    groups: impl Iterator<Item = &'a Group>,
    reg: &[Step],
) -> Outcome {
    let mut all: Vec<Problem> = Vec::new();
    for g in groups.filter(|g| !g.problems.is_empty()) {
        for p in mzlab_core::flow::check(&g.plan, reg, Platform::Native) {
            if !all.contains(&p) {
                all.push(p);
            }
        }
    }
    if !all.is_empty() {
        let why = invalid(&all);
        (o.code, o.stderr, o.error) = (why.code, why.stderr, why.error);
    }
    o
}

/// `flowdry/1`: the inputs where they were found and every instance in the order it runs, with its canonical parameters.
pub(crate) fn dry_json(
    plan: &Plan,
    reg: &[Step],
    found: &HashMap<String, PathBuf>,
    reuse: Option<(usize, usize)>,
) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"flowdry/1\",\"inputs\":[");
    for (k, f) in plan.inputs.iter().enumerate() {
        let at = found.get(&f.name).map(|p| p.display().to_string());
        o.raw(if k > 0 { ",{\"name\":" } else { "{\"name\":" })
            .str(&f.name)
            .raw(",\"path\":")
            .str(&at.unwrap_or_default())
            .raw(",\"bytes\":")
            .int(f.bytes.unwrap_or(0) as i64)
            .raw(",\"sha256\":")
            .str(&f.sha256)
            .raw("}");
    }
    o.raw("],\"steps\":[");
    let order = plan_order(plan).unwrap_or_default();
    for (k, &i) in order.iter().enumerate() {
        let inst = &plan.steps[i];
        let step = reg
            .iter()
            .find(|x| x.id == inst.step && x.version == inst.version);
        let resolved = step.and_then(|st| canonical(inst, st).ok());
        o.raw(if k > 0 { ",{\"n\":" } else { "{\"n\":" })
            .int(k as i64 + 1)
            .raw(",\"of\":")
            .int(order.len() as i64)
            .raw(",\"instance\":")
            .str(&inst.id)
            .raw(",\"step\":")
            .str(&inst.step_ref())
            .raw(",\"params\":")
            .raw(&resolved.as_ref().map_or("{}".into(), |r| r.text()))
            .raw(",\"params_sha256\":")
            .str(&resolved.map_or(String::new(), |r| r.params_sha256()))
            .raw("}");
    }
    o.raw("]");
    if let Some((reused, compute)) = reuse {
        o.raw(",\"reused\":")
            .int(reused as i64)
            .raw(",\"compute\":")
            .int(compute as i64);
    }
    o.raw("}\n");
    o.0
}

fn outputs(
    o: &mut Out,
    run: &Run,
    (instance, generated): (&str, &[String]),
    made: &mut Vec<(String, String)>,
) {
    o.raw("[");
    let mut first = true;
    for key in generated {
        let Some((_, a)) = run.entities.iter().find(|(k, _)| k == key) else {
            continue;
        };
        o.raw(if first { "{\"port\":" } else { ",{\"port\":" })
            .str(key.strip_prefix(&format!("{instance}.")).unwrap_or(key))
            .raw(",\"file\":")
            .str(a.label.as_deref().unwrap_or(""))
            .raw(",\"sha256\":")
            .str(&a.sha256)
            .raw(",\"bytes\":")
            .int(a.bytes as i64)
            .raw("}");
        made.push((key.clone(), a.sha256.clone()));
        first = false;
    }
    o.raw("]");
}

/// The `warn.*` keys of an instance and what its per-file jobs said of their files (a partial read: `declared`, `read`, `cause`), as `prov/1` has them;
/// and, where the files of a per-file step used different values, one per file (`by_file`); nothing when it has none of them.
fn noticed(o: &mut Out, warnings: &[String], (files, by_file): (&[(String, Value)], &[ByFile])) {
    if !warnings.is_empty() {
        o.raw(",\"warnings\":[");
        for (k, w) in warnings.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(w);
        }
        o.raw("]");
    }
    if !files.is_empty() {
        let mut by_name: Vec<&(String, mzlab_core::json::Value)> = files.iter().collect();
        by_name.sort_by(|x, y| x.0.cmp(&y.0));
        o.raw(",\"files\":{");
        for (k, (name, v)) in by_name.into_iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" })
                .str(name)
                .raw(":")
                .raw(&mzlab_core::flow::value_text(v));
        }
        o.raw("}");
    }
    if !by_file.is_empty() {
        mzlab_core::flow::by_file_member(o, by_file);
    }
}

/// What each file used where the files of a per-file step did not all use the same value (`Activity::by_file`).
type ByFile = (String, Vec<(String, Value, Value)>);

/// `flowrun/1`: how a run ended. Per instance the status (`ok|cached|error|skipped`), `ms`, the files it wrote with their SHA-256 and its warnings and
/// notes of files, as `prov/1` has them; the instances that did not run come last. `digest` (last key) is `mzrun::results_digest` of the outputs, the
/// `results_digest` of `flow record`: two runs with the same digest wrote the same bytes, whatever their `ms`.
pub(crate) fn run_json(
    code: u8,
    out: &Path,
    plan_sha256: &str,
    run: &Run,
    blank: &[crate::flow_out::blank::Blank],
) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"flowrun/1\",\"code\":")
        .int(i64::from(code))
        .raw(",\"out\":")
        .str(&out.display().to_string())
        .raw(",\"plan_sha256\":")
        .str(plan_sha256)
        .raw(",\"steps\":[");
    let mut made = Vec::new();
    for (k, a) in run.activities.iter().enumerate() {
        let status = match (&a.error, a.cached) {
            (Some(e), _) if e.error_key == crate::flow_out::limit::KEY => "stopped",
            (Some(_), _) => "error",
            (None, true) => "cached",
            _ => "ok",
        };
        o.raw(if k > 0 {
            ",{\"instance\":"
        } else {
            "{\"instance\":"
        })
        .str(&a.instance)
        .raw(",\"step\":")
        .str(&a.step)
        .raw(",\"status\":")
        .str(status)
        .raw(",\"ms\":")
        .num((a.ms * 10.0).round() / 10.0)
        .raw(",\"outputs\":");
        outputs(&mut o, run, (&a.instance, &a.generated), &mut made);
        o.raw(&crate::flow_out::blank::json(blank, &a.instance));
        noticed(&mut o, &a.warnings, (&a.files, &a.by_file));
        if let Some(e) = &a.error {
            let params: Vec<(&str, String)> = e
                .params
                .iter()
                .map(|(k, v)| (k.as_str(), v.clone()))
                .collect();
            o.raw(",\"error\":{\"error_key\":")
                .str(&e.error_key)
                .raw(",\"params\":");
            params_obj(&mut o, &params);
            o.raw("}");
        }
        o.raw("}");
    }
    for (k, id) in run.skipped.iter().enumerate() {
        let comma = if k > 0 || !run.activities.is_empty() {
            ","
        } else {
            ""
        };
        o.raw(comma)
            .raw("{\"instance\":")
            .str(id)
            .raw(",\"status\":\"skipped\",\"ms\":0,\"outputs\":[]}");
    }
    o.raw("],\"digest\":")
        .str(&mzlab_core::mzrun::results_digest(&made));
    if let Some(s) = crate::flow_out::limit::stopped(run).filter(|_| code == crate::exit::TIMEOUT) {
        o.raw(&crate::flow_out::limit::json(&s));
    }
    o.raw("}\n");
    o.0
}

/// The steps whose output can be read while the run goes on, as the page draws them: rows of the whole stage, not yet the final table.
fn stage(step: &str) -> Option<&'static str> {
    match step {
        "features.gapfill" => Some("groups"),
        "tp.link" => Some("products"),
        "tp.dig_lr" => Some("dig"),
        _ => None,
    }
}

/// One JSONL progress line of a job: `{"job":3,"of":9,"instance":…,"item":2,"status":"ok|cached|error","ms":12.4}`; `item` is the 1-based file of a
/// per-file step, else null. `item_name` identifies the plan input even on cache hits. A failed job adds `error_key`.
pub(crate) fn progress_jsonl(
    (order, file): (&[String], Option<&std::path::Path>),
    job: &Job,
    ms: f64,
    cached: bool,
    err: Option<&Error>,
) -> String {
    let total = order.len() - usize::from(order.last().is_some_and(|x| x == JSONL_MARK));
    let n = order
        .iter()
        .position(|id| *id == job.instance.id)
        .map_or(0, |k| k + 1);
    let mut o = Out::default();
    o.raw("{\"job\":")
        .int(n as i64)
        .raw(",\"of\":")
        .int(total as i64)
        .raw(",\"instance\":")
        .str(&job.instance.id)
        .raw(",\"step\":")
        .str(job.step.id)
        .raw(",\"item\":")
        .raw(&job.item.map_or("null".into(), |k| (k + 1).to_string()))
        .raw(",\"item_name\":");
    if let Some(name) = &job.item_name {
        o.str(name);
    } else {
        o.raw("null");
    }
    o.raw(",\"status\":")
        .str(match (err, cached) {
            (Some(_), _) => "error",
            (None, true) => "cached",
            _ => "ok",
        })
        .raw(",\"ms\":")
        .num((ms * 10.0).round() / 10.0);
    if let Some(e) = err {
        o.raw(",\"error_key\":").str(e.key);
    } else if let (Some(stage), Some(file)) = (stage(job.step.id), file) {
        o.raw(",\"partial\":{\"stage\":").str(stage);
        o.raw(",\"file\":").str(&file.to_string_lossy()).raw("}");
    }
    o.raw("}");
    o.0
}
