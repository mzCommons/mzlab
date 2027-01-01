//! `mzlab-cli flow queue`: several studies (`flow batch` and `flow sweep` runs) one after the other, each in `DIR/<name>`, with one state per job in
//! `DIR/queue.json` (`flowqueue/1`). One job runs at a time, so a queue never asks for more memory than its largest job. A job that fails does not stop
//! the next ones; a step an earlier job has done with the same inputs and parameters is taken from it.

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::sweep::trials;
use mzlab_core::json::{parse, Value};
use mzlab_core::jsonb;
use mzlab_core::samples::is_device_name;

use super::args::{args_of, Args};
use super::{facts_of, run_with, sweep};
use crate::flow_out::limit;
use crate::{exit, fence, Outcome};

const HELP: &str = "mzlab-cli flow queue: runs several studies one after the other (flowqueue/1).

usage: mzlab-cli flow queue [JOBS.json] [--job JSON]... --out DIR [--in FOLDER]... [--dry-run] [--json] [--fresh] [--workers N] [--budget-mb N]
                            [--max-runtime TIME] [--progress text|jsonl]

  JOBS.json          {\"jobs\": [JOB, ...]}; a file of a job is a relative name under the folder of JOBS.json or of --in
  --job JSON         one more job, after those of JOBS.json (repeatable); its files are named as on a command line
  JOB                {\"name\": \"noise\", \"args\": [...]}: `name` (a-z, 0-9, - and _; not a Windows device name as con) is its folder DIR/<name>; `args` are the arguments of `flow batch`
                     (files and options), or of `flow sweep` when they hold --vary. --out, --json, --dry-run, --fresh, --workers, --budget-mb,
                     --max-runtime and --progress are options of the queue, not of a job
  --in FOLDER        where the files of JOBS.json are looked for first
  --out DIR          DIR/<name>/ is the folder of each job; DIR/queue.json is the answer, written again after each job
  --dry-run          reads the queue, plans and checks every job; no file written
  --json             the flowqueue/1 document on stdout; without it, one line per job
  --fresh            compute every step again
  --workers N        threads of each job, as in `flow batch`
  --budget-mb N      working memory of the alignment in MB, as in `flow batch`
  --progress jsonl   one JSON line per step on stderr, as in `flow batch`
  --max-runtime T    stop starting jobs after T (90s, 20m, 2h) in the whole queue; exit 9

example JOBS.json:
  {\"jobs\": [{\"name\": \"products\", \"args\": [\"t0.mzML\", \"t30.mzML\", \"--tp\", \"carbamazepine\"]},
            {\"name\": \"noise\", \"args\": [\"t0.mzML\", \"t30.mzML\", \"--vary\", \"det.min_height=500,1000,5000\"]}]}

The jobs run one at a time, in the order given. Run the same command again to resume: finished steps are not computed again. A state is `complete`,
`partial` (results written, a file or a group failed), `error` (no result: see `error_key`), `stopped`, `not processed` or, with --dry-run, `planned`.
exit codes: 0 every job complete, 1 a file or a group failed in a job, 2 usage, 3 a plan fails the check, 4 a file is unreadable,
5 --tp molecule not usable, 6 cannot write, 9 time limit or Ctrl-C. A queue or an option of a job that cannot be read runs nothing; what only the plan
of a job can refuse (a --set, a --vary) stops that job and the others run (--dry-run finds it first)";

/// The most jobs one queue takes.
const MOST: usize = 100;

/// The options a job may not have: the queue gives them to every job.
const OF_THE_QUEUE: &[&str] = &[
    "--out",
    "--json",
    "--dry-run",
    "--fresh",
    "--workers",
    "--budget-mb",
    "--max-runtime",
    "--progress",
    "--help",
    "-h",
];

#[derive(Default)]
struct Own {
    list: Option<PathBuf>,
    jobs: Vec<String>,
    ins: Vec<PathBuf>,
    out: Option<PathBuf>,
    dry: bool,
    json: bool,
    max_runtime: Option<f64>,
    /// The options every job takes as they are.
    shared: Vec<String>,
}

/// A job as the queue gives it.
struct Spec {
    name: String,
    args: Vec<String>,
    /// Where its files are looked for; empty for a job of `--job`, whose files are named as on a command line.
    folders: Vec<PathBuf>,
}

/// A job ready to run.
struct Job {
    name: String,
    a: Args,
    /// The values of a `flow sweep`.
    sweep: Option<sweep::Own>,
}

fn own_of(args: Vec<String>) -> Result<Own, String> {
    let mut o = Own::default();
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        let mut value = || it.next().ok_or(format!("{x} needs a value"));
        match x.as_str() {
            "--job" => o.jobs.push(value()?),
            "--in" => o.ins.push(value()?.into()),
            "--out" => o.out = Some(value()?.into()),
            "--dry-run" => o.dry = true,
            "--json" => o.json = true,
            "--fresh" => o.shared.push(x),
            "--workers" | "--budget-mb" | "--progress" => {
                let v = value()?;
                o.shared.extend([x, v]);
            }
            "--max-runtime" => o.max_runtime = Some(limit::parse(&value()?)?),
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            _ if o.list.is_none() => o.list = Some(x.into()),
            _ => return Err(format!("{x}: one JOBS.json only")),
        }
    }
    if o.list.is_none() && o.jobs.is_empty() {
        return Err("flow queue needs JOBS.json or --job".into());
    }
    if o.list.is_none() && !o.ins.is_empty() {
        return Err(
            "--in goes with JOBS.json: the files of --job are named as on a command line".into(),
        );
    }
    if o.out.is_none() && !o.dry {
        return Err("--out DIR is needed (or --dry-run)".into());
    }
    Ok(o)
}

/// Whether `name` may be a folder of `--out`.
fn folder_name(name: &str) -> bool {
    let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    !name.is_empty() && name.len() <= 64 && name.chars().all(ok) && !name.starts_with('-')
}

/// `Err` with the first key of `what` that is not one of `keys`, or that is written twice: it would be dropped without a word.
fn only(v: &Value, what: &str, keys: &[&str]) -> Result<(), String> {
    let Value::Obj(fields) = v else {
        return Ok(());
    };
    let has = keys.join("\", \"");
    for (i, (k, _)) in fields.iter().enumerate() {
        if !keys.contains(&k.as_str()) {
            return Err(format!("unknown key \"{k}\": {what} has \"{has}\""));
        }
        if fields[..i].iter().any(|f| f.0 == *k) {
            return Err(format!("\"{k}\" is written twice in {what}"));
        }
    }
    Ok(())
}

/// The job written as `v`.
fn spec(v: &Value, folders: &[PathBuf]) -> Result<Spec, String> {
    only(v, "a job", &["name", "args"])?;
    let name = v.get("name").and_then(Value::str).unwrap_or("");
    if !folder_name(name) {
        return Err(format!(
            "job \"{name}\": `name` is 1 to 64 of a-z, 0-9, - and _"
        ));
    }
    if is_device_name(name) {
        return Err(format!(
            "job \"{name}\": Windows keeps this name for a device, take another"
        ));
    }
    let args = v.get("args").map(Value::arr).unwrap_or_default();
    let words: Option<Vec<String>> = args.iter().map(|w| w.str().map(String::from)).collect();
    let args = words
        .filter(|w| !w.is_empty())
        .ok_or(format!("job {name}: `args` is a list of texts"))?;
    let taken = args.iter().find(|w| OF_THE_QUEUE.contains(&w.as_str()));
    if let Some(w) = taken {
        return Err(format!(
            "job {name}: {w} is an option of flow queue, not of a job"
        ));
    }
    Ok(Spec {
        name: name.into(),
        args,
        folders: folders.to_vec(),
    })
}

/// The jobs of JOBS.json and of each `--job`, in order.
fn specs(o: &Own) -> Result<Vec<Spec>, Outcome> {
    let mut out = Vec::new();
    if let Some(list) = &o.list {
        let bytes = std::fs::read(list).map_err(|_| {
            let e = Error::new("err.cli.file").with("path", list.display().to_string());
            Outcome::fail_error(&e)
        })?;
        let doc =
            parse(&bytes).map_err(|_| usage(&format!("{}: not a JSON file", list.display())))?;
        if doc
            .get("schema")
            .is_some_and(|s| s.str() != Some("flowjobs/1"))
        {
            return Err(usage("the schema of a list of jobs is flowjobs/1"));
        }
        only(&doc, "a list of jobs", &["schema", "jobs"]).map_err(|m| usage(&m))?;
        let jobs = doc.get("jobs").map(Value::arr).unwrap_or_default();
        if jobs.is_empty() {
            return Err(usage(&format!("{}: no `jobs`", list.display())));
        }
        if let Some(d) = o.ins.iter().find(|d| !d.is_dir()) {
            let e = Error::new("err.cli.file").with("path", d.display().to_string());
            return Err(Outcome::fail_error(&e));
        }
        let beside = list.parent().filter(|p| !p.as_os_str().is_empty());
        let mut folders = o.ins.clone();
        folders.push(beside.unwrap_or(Path::new(".")).to_path_buf());
        for j in jobs {
            out.push(spec(j, &folders).map_err(|m| usage(&m))?);
        }
    }
    for text in &o.jobs {
        let v = parse(text.as_bytes()).map_err(|_| usage("--job: not a JSON object"))?;
        out.push(spec(&v, &[]).map_err(|m| usage(&m))?);
    }
    if out.len() > MOST {
        return Err(usage(&format!(
            "{} jobs: a queue takes at most {MOST}",
            out.len()
        )));
    }
    for (k, s) in out.iter().enumerate() {
        if out[..k].iter().any(|x| x.name == s.name) {
            return Err(usage(&format!("job {}: the name is used twice", s.name)));
        }
    }
    Ok(out)
}

/// The path of a file of a job: of a listed job, the one under its folders; a file of `--job` stays as written.
fn placed(path: &Path, folders: &[PathBuf]) -> Result<PathBuf, Error> {
    let outside = || Error::new("err.mcp.path.outside").with("path", path.display().to_string());
    if folders.is_empty() {
        // through MCP it stays inside the root of the server
        let full = std::path::absolute(path).map_err(|_| outside())?;
        return fence::import_allowed(&full)
            .then(|| path.to_path_buf())
            .ok_or_else(outside);
    }
    let name = path.to_string_lossy();
    if !fence::is_below(&name) {
        return Err(Error::new("err.cli.usage").with(
            "message",
            format!("{name}: a file of JOBS.json is a relative name under its folder or --in"),
        ));
    }
    let there = folders.iter().find(|d| d.join(path).exists());
    let folder = there.unwrap_or(&folders[folders.len() - 1]);
    fence::below(folder, &name).ok_or_else(outside)
}

/// Every file the arguments of a job name.
fn place(a: &mut Args, folders: &[PathBuf]) -> Result<(), Error> {
    let lists = a.files.iter_mut().chain(a.libs.iter_mut());
    let more = a.suspects.iter_mut().chain(a.lists.iter_mut());
    let plans = a.plans.iter_mut().map(|(_, p)| p);
    for p in lists.chain(more).chain(plans) {
        *p = placed(p, folders)?;
    }
    Ok(())
}

/// The arguments of a job, read before anything runs: a mistake in one refuses the whole queue.
fn job(s: Spec, o: &Own) -> Result<Job, Outcome> {
    let mut args = s.args.clone();
    args.push("--json".into());
    if let Some(out) = &o.out {
        args.extend(["--out".into(), out.join(&s.name).display().to_string()]);
    }
    if o.dry {
        args.push("--dry-run".into());
    }
    args.extend(o.shared.iter().cloned());
    let wrong = |m: String| {
        let m = m.replace("flow batch needs", "needs");
        usage(&format!("job {}: {m}", s.name))
    };
    let (mut a, sweep) = if s.args.iter().any(|w| w == "--vary") {
        let own = sweep::own_of(args).map_err(wrong)?;
        (args_of(own.rest.clone()).map_err(wrong)?, Some(own))
    } else {
        (args_of(args).map_err(wrong)?, None)
    };
    place(&mut a, &s.folders).map_err(|e| Outcome::fail_error(&e))?;
    Ok(Job {
        name: s.name,
        a,
        sweep,
    })
}

/// What a job left.
struct Row {
    name: String,
    kind: &'static str,
    state: &'static str,
    code: u8,
    error: Option<(String, Vec<(String, String)>)>,
    result: Option<String>,
}

impl Row {
    fn value(&self) -> Value {
        let text = |t: &str| Value::Str(t.into());
        let (key, params) = match &self.error {
            Some((k, p)) => (text(k), p.as_slice()),
            None => (Value::Null, [].as_slice()),
        };
        let params = params.iter().map(|(k, v)| (k.clone(), text(v)));
        Value::Obj(vec![
            ("name".into(), text(&self.name)),
            ("kind".into(), text(self.kind)),
            ("state".into(), text(self.state)),
            ("code".into(), Value::Num(f64::from(self.code))),
            ("error_key".into(), key),
            ("params".into(), Value::Obj(params.collect())),
            (
                "result".into(),
                self.result.as_deref().map_or(Value::Null, text),
            ),
        ])
    }
}

fn kind_of(j: &Job) -> (&'static str, &'static str) {
    if j.sweep.is_some() {
        ("sweep", "sweep.json")
    } else {
        ("batch", "batch.json")
    }
}

/// The folders of a job whose finished steps the next jobs may take.
fn runs_of(j: &Job) -> Vec<PathBuf> {
    let root = j.a.out.clone().unwrap_or_default();
    match &j.sweep {
        None => vec![root],
        Some(s) => trials(&s.vary, s.one_at_a_time, s.max)
            .unwrap_or_default()
            .iter()
            .map(|t| root.join(&t.id))
            .collect(),
    }
}

/// Runs one job and says what it left.
fn one(j: Job, dry: bool) -> Row {
    let (kind, doc) = kind_of(&j);
    let name = j.name;
    let out = j.a.out.clone().unwrap_or_default();
    if !dry {
        // the document of an earlier try is not this run's
        let _ = std::fs::remove_file(out.join(doc));
    }
    let o = match facts_of(&j.a) {
        Err(o) => o,
        Ok((facts, unreadable)) => match j.sweep {
            Some(own) => sweep::run_with(own, j.a, (facts, unreadable)),
            None => run_with(j.a, facts, unreadable),
        },
    };
    for line in o.stderr.lines() {
        crate::said::say(&format!("{name}: {line}"));
    }
    // a command that got as far as its answer printed it (--json is on every job) and, unless dry, wrote it
    let answered = !o.stdout.is_empty();
    let result = (answered && !dry && out.join(doc).exists()).then(|| format!("{name}/{doc}"));
    let state = match o.code {
        0 if dry => "planned",
        0 => "complete",
        exit::TIMEOUT => "stopped",
        _ if result.is_some() && matches!(o.code, 1 | 5) => "partial",
        _ => "error",
    };
    Row {
        name,
        kind,
        state,
        code: o.code,
        error: o.error.map(|f| (f.key, f.params)),
        result,
    }
}

/// What is left to do, one line per job that is not complete: it is also the message of the `error/1` answer.
fn left(rows: &[Row]) -> String {
    let open = rows
        .iter()
        .filter(|r| !matches!(r.state, "complete" | "planned"));
    open.map(|r| {
        let key = r.error.as_ref().map_or("", |e| e.0.as_str());
        format!("error: {}: {} {key}", r.name, r.state)
            .trim_end()
            .to_string()
            + "\n"
    })
    .collect()
}

/// The `flowqueue/1` document and its text form.
fn answer(rows: &[Row], code: u8) -> (String, String) {
    let doc = Value::Obj(vec![
        ("schema".into(), Value::Str("flowqueue/1".into())),
        ("code".into(), Value::Num(f64::from(code))),
        (
            "jobs".into(),
            Value::Arr(rows.iter().map(Row::value).collect()),
        ),
    ]);
    let line = |r: &Row| {
        let more = r.result.as_deref();
        let more = more.or(r.error.as_ref().map(|e| e.0.as_str()));
        let more = more.map_or(String::new(), |m| format!("  {m}"));
        format!("{}  {}  {}{more}\n", r.name, r.kind, r.state)
    };
    (jsonb::write(&doc) + "\n", rows.iter().map(line).collect())
}

/// Writes `DIR/queue.json`.
fn record(out: &Path, rows: &[Row]) -> Result<(), Outcome> {
    let codes: Vec<u8> = rows.iter().map(|r| r.code).collect();
    let (doc, _) = answer(rows, mzlab_feat::flow_sweep::code_of(&codes));
    let to = out.join("queue.json");
    std::fs::create_dir_all(out)
        .and_then(|()| crate::emit::write_whole(&to, doc.as_bytes()))
        .map_err(|e| Outcome::fail_error(&crate::emit::output_error(&to, e)))
}

fn usage(message: &str) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", message))
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome::ok(format!("{HELP}\n").into_bytes());
    }
    let clock = limit::wall();
    let start = clock();
    let o = match own_of(args) {
        Ok(o) => o,
        Err(m) => return usage(&m),
    };
    let read = specs(&o).and_then(|s| s.into_iter().map(|s| job(s, &o)).collect());
    let jobs: Vec<Job> = match read {
        Ok(j) => j,
        Err(o) => return o,
    };
    let out = o.out.clone().unwrap_or_default();
    let waiting = |j: &Job| Row {
        name: j.name.clone(),
        kind: kind_of(j).0,
        state: "not processed",
        code: exit::TIMEOUT,
        error: None,
        result: None,
    };
    let mut rows: Vec<Row> = jobs.iter().map(waiting).collect();
    let mut lent = Vec::new();
    let of = jobs.len();
    for (k, mut j) in jobs.into_iter().enumerate() {
        let late = o.max_runtime.is_some_and(|t| clock() - start >= t);
        if late || crate::entry::batch_interrupt::stopped() {
            break;
        }
        if !o.dry {
            crate::said::say(&format!("job {}/{of}: {}", k + 1, j.name));
        }
        // one clock for the whole queue
        (j.a.clock, j.a.start) = (clock.clone(), start);
        j.a.max_runtime = o.max_runtime;
        j.a.lent = lent.clone();
        let mine = runs_of(&j);
        rows[k] = one(j, o.dry);
        if rows[k].result.is_some() {
            lent.extend(mine);
        }
        if !o.dry
            && let Err(e) = record(&out, &rows)
        {
            return e;
        }
    }
    let codes: Vec<u8> = rows.iter().map(|r| r.code).collect();
    let code = mzlab_feat::flow_sweep::code_of(&codes);
    // jobs the limit came before: the file says so too
    if !o.dry
        && let Err(e) = record(&out, &rows)
    {
        return e;
    }
    let (doc, text) = answer(&rows, code);
    let mut res = if code == exit::TIMEOUT && crate::entry::batch_interrupt::stopped() {
        Outcome::fail_error(&Error::new("err.flow.cancelled"))
    } else {
        Outcome::ok(Vec::new())
    };
    if res.stderr.is_empty() {
        res.stderr = left(&rows);
    }
    res.stdout = if o.json { doc } else { text }.into_bytes();
    res.code = code;
    res
}

#[cfg(test)]
#[path = "flow_queue_tests.rs"]
mod tests;
