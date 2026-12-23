//! `mzlab-cli llm inspect FILE|DIR...` and `mzlab-cli llm params FILE|DIR...|--inspection FILE|-`: the `inspection/1` and the `param-proposal/1` of mzML
//! files, without any model. The files are indexed in parallel (`par.rs`) and joined in order, so the bytes do not depend on the workers; `params` can
//! reuse an inspection instead of indexing again. The sources are the answers of the engine routes the page asks for the same files (items of `Item.info()`, `/api/scan_stats`, `/api/mrm`,
//! `/api/metodo`, `samples/1 propose`), assembled in the same order as `flow/lazy/flow-llm-facts.js`, so the page and the CLI give the same bytes.

use std::fs::File;
use std::path::{Path, PathBuf};

use mzlab_core::idxread::Index;
use mzlab_core::idxread::ReadAt;
use mzlab_core::json::{parse, Out, Value};
use mzlab_core::lr::{open_items, Sample};
use mzlab_core::mzidx::build_mzml;
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::samples;
use mzlab_core::upload::prepare;
use mzlab_llm::inspect::build;
use mzlab_llm::params_rules::propose_with;

use crate::flow::steps;
use crate::Outcome;

/// The largest method document read from a header (the page's `DOC_MAX`).
const DOC_MAX: u64 = mzlab_core::method_fit::DOC_MAX as u64;
/// The default budget of the inspection, in tokens (the page's).
pub(crate) const BUDGET: u64 = 30000;

fn quoted(s: &str) -> String {
    let mut o = Out::default();
    o.str(s);
    o.0
}

/// The mzML files of `dir`, sorted by name (the order the page opens them in the tests).
fn files_of(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("mzml"))
        })
        .collect();
    v.sort();
    Ok(v)
}

/// The files the arguments name: a folder gives its mzML files sorted by name, a file stays where it was given (the order of the series is the user's).
/// A file named twice (also through a folder) is refused: it would shift the injection order of the others.
pub(crate) fn inputs(args: &[String]) -> Result<Vec<PathBuf>, Outcome> {
    let mut v: Vec<PathBuf> = Vec::new();
    for a in args {
        let p = Path::new(a);
        if p.is_dir() {
            v.extend(files_of(p).map_err(|e| Outcome::fail(&e))?);
        } else {
            std::fs::metadata(p).map_err(|e| Outcome::fail(&format!("{a}: {e}")))?;
            v.push(p.to_path_buf());
        }
    }
    let key = |p: &PathBuf| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
    let mut seen = std::collections::BTreeSet::new();
    for p in &v {
        if !seen.insert(key(p)) {
            return Err(Outcome::fail_error(
                &mzlab_core::error::Error::new("err.llm.inputs.twice").with("path", p.display()),
            ));
        }
    }
    Ok(v)
}

/// The facts of one mzML, read by offset from the file and from its index (in the cache, or a scratch file removed at the end).
fn open_in(path: &Path, name: &str, tmp: &Path) -> mzlab_core::error::Result<String> {
    let unreadable = |_| mzlab_core::error::Error::new("err.file.unreadable");
    let (mut f, mut head) = (File::open(path).map_err(unreadable)?, vec![0u8; 4096]);
    let size = f.metadata().map_err(unreadable)?.len();
    head.truncate(size.min(4096) as usize);
    if size == 0 {
        return Err(mzlab_core::error::Error::new("err.file.empty").with("name", name));
    }
    f.read_at(0, &mut head)?;
    if !head.windows(4).any(|w| w == b"mzML") {
        return Err(mzlab_core::error::Error::new("err.file.notMzml").with("name", name));
    }
    // the file and its index are read by offset: no copy of either is held in memory
    let idx_path = tmp.join("0.mzidx");
    let budget = mzlab_core::budget_auto::native_index_budget();
    if crate::flow_pace::reads_as_mzml(path) {
        crate::flow_pace::build_index_of(path, "", &idx_path, budget)?;
    } else {
        let p = prepare(&mut f, size, name)?;
        let src = std::io::BufReader::new(File::open(path).map_err(unreadable)?);
        let mut out = File::create(&idx_path).map_err(unreadable)?;
        build_mzml(&p.table, src, &mut out, budget)?;
    }
    let idx_file = File::open(&idx_path).map_err(unreadable)?;
    let len = idx_file.metadata().map_err(unreadable)?.len();
    let mut idx = Index::open(idx_file, len)?;
    let mut m = Mzml::new(f, size);
    let name = name.to_string();
    let items: Vec<String> = open_items(&mut idx, &mut m, &name, &Sample::default())?
        .into_iter()
        .map(|i| i.info)
        .collect();
    let srm = items.iter().any(|i| {
        parse(i.as_bytes())
            .ok()
            .and_then(|v| v.get("srm").and_then(Value::f64))
            .is_some_and(|n| n > 0.0)
    });
    let mut o = format!(
        "{{\"name\":{},\"items\":[{}],\"scan_stats\":{}",
        quoted(&name),
        items.join(","),
        mzlab_core::scanstats::scan_stats_json(&idx.scans)
    );
    if srm {
        let end = idx.scans.last().map_or(0, |s| s.end);
        let chroms = m.chromatograms(end)?;
        o += &format!(
            ",\"mrm\":{}",
            mzlab_core::fileroutes::mrm_transitions(&mut m, &chroms)?
        );
    }
    if let Some(doc) = m.method(&name, DOC_MAX)? {
        o += &format!(",\"method\":{doc}");
    }
    Ok(o)
}

/// The source of one file: `{name, items, scan_stats, mrm?, method?, sample}`, or `{name, error}` when the engine cannot open it.
fn file_source(path: &Path, sample: &Value, order: usize) -> String {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let open = || -> mzlab_core::error::Result<String> {
        crate::extract::with_tmp("llm", |tmp| open_in(path, &name, tmp))
    };
    let kind = sample.get("kind").and_then(Value::str).unwrap_or("sample");
    let tail = format!(
        ",\"sample\":{{\"kind\":{},\"injection_order\":{order}}}}}",
        quoted(kind)
    );
    match open() {
        Ok(o) => o + &tail,
        Err(e) => format!(
            "{{\"name\":{},\"error\":{{\"error_key\":{}}}}}",
            quoted(&name),
            quoted(e.key)
        ),
    }
}

/// The sources of `inspection/1` for `files`, indexed on `workers` threads.
pub(crate) fn sources_with(
    files: &[PathBuf],
    hide: bool,
    workers: usize,
) -> Result<String, String> {
    let names: Vec<String> = files
        .iter()
        .map(|p| {
            format!(
                "{{\"name\":{}}}",
                quoted(p.file_name().and_then(|n| n.to_str()).unwrap_or(""))
            )
        })
        .collect();
    let proposed = samples::route("propose", &format!("{{\"files\":[{}]}}", names.join(",")))
        .map_err(|e| e.to_string())?;
    let proposed = parse(proposed.as_bytes()).map_err(|e| e.to_string())?;
    let samples = proposed.get("samples").map_or(&[][..], Value::arr);
    let parts = crate::par::par_map_with(workers, files.len(), |k| {
        file_source(&files[k], samples.get(k).unwrap_or(&Value::Null), k + 1)
    });
    Ok(format!(
        "{{\"profile\":\"research\",\"hide_names\":{hide},\"files\":[{}]}}",
        parts.join(",")
    ))
}

/// The `inspection/1` of `files`, indexed on `workers` threads.
pub(crate) fn inspection_with(
    files: &[PathBuf],
    hide: bool,
    budget: u64,
    workers: usize,
) -> Result<String, String> {
    let src = parse(sources_with(files, hide, workers)?.as_bytes()).map_err(|e| e.to_string())?;
    build(&src, budget).map_err(|e| e.to_string())
}

/// The `inspection/1` of `files`, one worker per core.
pub(crate) fn inspection(files: &[PathBuf], hide: bool, budget: u64) -> Result<String, String> {
    let workers = std::thread::available_parallelism().map_or(1, |w| w.get());
    inspection_with(files, hide, budget, workers)
}

struct Opts {
    inputs: Vec<String>,
    hide: Option<bool>,
    budget: Option<u64>,
    answers: Option<String>,
    inspection: Option<String>,
    estimate: bool,
    emit: Option<String>,
}

fn opts(args: Vec<String>, usage: &str, allow_estimate: bool) -> Result<Opts, Outcome> {
    let mut o = Opts {
        inputs: Vec::new(),
        hide: None,
        budget: None,
        answers: None,
        inspection: None,
        estimate: false,
        emit: None,
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--hide-names" => o.hide = Some(true),
            "--estimate" if allow_estimate => o.estimate = true,
            "--budget" => match it.next().and_then(|b| b.parse().ok()) {
                Some(b) => o.budget = Some(b),
                None => return Err(Outcome::fail("--budget needs a number")),
            },
            "--answers" => match it.next() {
                Some(p) => o.answers = Some(p),
                None => return Err(Outcome::fail("--answers needs a file")),
            },
            "--emit-set" if allow_estimate => match it.next() {
                Some(p) => o.emit = Some(p),
                None => return Err(Outcome::fail("--emit-set needs a plan file")),
            },
            "--inspection" => match it.next() {
                Some(p) => o.inspection = Some(p),
                None => return Err(Outcome::fail("--inspection needs a file or -")),
            },
            x if !x.starts_with('-') => o.inputs.push(x.to_string()),
            x => return Err(Outcome::fail(&format!("unknown option {x}"))),
        }
    }
    if o.inputs.is_empty() == o.inspection.is_none() {
        return Err(Outcome::fail(usage));
    }
    Ok(o)
}

/// `llm inspect FILE|DIR... [--budget N] [--hide-names]`.
pub(crate) fn inspect(args: Vec<String>) -> Outcome {
    const USAGE: &str = "usage: mzlab-cli llm inspect FILE|DIR... [--budget N] [--hide-names]";
    let o = match opts(args, USAGE, false) {
        Ok(o) => o,
        Err(e) => return e,
    };
    if o.inspection.is_some() || o.answers.is_some() {
        return Outcome::fail(USAGE);
    }
    let go = || -> Result<String, Outcome> {
        let files = inputs(&o.inputs)?;
        if files.is_empty() {
            return Err(Outcome::fail_error(&crate::error_text::file_error(
                o.inputs.join(" "),
                "no file to inspect: a folder needs .mzML files inside",
            )));
        }
        inspection(&files, o.hide.unwrap_or(false), o.budget.unwrap_or(BUDGET))
            .map_err(|e| Outcome::fail(&e))
    };
    match go() {
        Err(e) => e,
        Ok(t) => {
            // nothing readable is exit 4 like a missing file; the inspection still rides in the `error/1` as `report`
            let readable = parse(t.as_bytes())
                .ok()
                .and_then(|v| v.get("series")?.get("readable")?.f64());
            let mut out = Outcome::ok((t + "\n").into_bytes());
            if readable == Some(0.0) {
                let mut e = Outcome::fail_error(&crate::error_text::file_error(
                    o.inputs.join(" "),
                    "no file could be read",
                ));
                e.stdout = std::mem::take(&mut out.stdout);
                return e;
            }
            out
        }
    }
}

/// The inspection in `bytes` (read from `from`, a path or `-`): it must be an `inspection/1`.
fn checked_inspection(bytes: Vec<u8>, from: &str) -> Result<String, Outcome> {
    let invalid = || {
        Outcome::fail_error(
            &mzlab_core::error::Error::new("err.llm.inspection.invalid").with("from", from),
        )
    };
    let text = String::from_utf8(bytes).map_err(|_| invalid())?;
    let ok = parse(text.as_bytes())
        .ok()
        .and_then(|v| {
            v.get("schema")
                .and_then(Value::str)
                .map(|s| s == "inspection/1")
        })
        .unwrap_or(false);
    if ok {
        Ok(text)
    } else {
        Err(invalid())
    }
}

/// The answers file: unreadable is an input error (4), not JSON a usage error (2).
fn read_answers(p: &str) -> Result<Value, Outcome> {
    use mzlab_core::error::Error;
    let bytes =
        std::fs::read(p).map_err(|e| Outcome::fail_error(&crate::error_text::file_error(p, &e)))?;
    parse(&bytes)
        .map_err(|_| Outcome::fail_error(&Error::new("err.llm.answers.invalid").with("from", p)))
}

/// The inspection a file holds, or the bytes of the reader that stands for standard input (`-`).
pub(crate) fn read_inspection_from(
    from: &str,
    stdin: &mut dyn std::io::Read,
) -> Result<String, Outcome> {
    let mut b = Vec::new();
    if from == "-" {
        stdin
            .read_to_end(&mut b)
            .map_err(|e| Outcome::fail(&format!("-: {e}")))?;
    } else {
        b = std::fs::read(from).map_err(|e| Outcome::fail(&format!("{from}: {e}")))?;
    }
    checked_inspection(b, from)
}

/// `llm params FILE|DIR... [--answers FILE] [--budget N] [--hide-names]` or `llm params --inspection FILE|- [--answers FILE]`: the rules on the
/// inspection of the same files, or on one already made (no second indexing; its budget and hidden names are the ones it was made with).
pub(crate) fn params(args: Vec<String>) -> Outcome {
    params_with(args, &mut crate::argv::stdin())
}

/// `params` with the reader that stands for standard input given (`--inspection -`).
pub(crate) fn params_with(args: Vec<String>, stdin: &mut dyn std::io::Read) -> Outcome {
    const USAGE: &str = "usage: mzlab-cli llm params FILE|DIR... [--answers FILE] [--budget N] [--hide-names] [--estimate] | --inspection FILE|- [--answers FILE]; [--emit-set PLAN.json]";
    let o = match opts(args, USAGE, true) {
        Ok(o) => o,
        Err(e) => return e,
    };
    if o.inspection.is_some() && (o.budget.is_some() || o.hide.is_some() || o.estimate) {
        return Outcome::fail_error(&mzlab_core::error::Error::new("err.llm.inspection.settled"));
    }
    let plan = match o
        .emit
        .as_deref()
        .map(crate::llm::params_set::plan_of)
        .transpose()
    {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut go = || -> Result<String, Outcome> {
        // `--estimate`: the estimate/1 of the same files is quoted on each proposal that is also an estimate parameter (an inspection given has no files to measure)
        let mut estimate = Value::Null;
        let insp = match &o.inspection {
            Some(from) => read_inspection_from(from, stdin)?,
            None => {
                let files = inputs(&o.inputs)?;
                if o.estimate {
                    estimate =
                        crate::estimate_cmd::estimate_of_files(&files).unwrap_or(Value::Null);
                }
                inspection(&files, o.hide.unwrap_or(false), o.budget.unwrap_or(BUDGET))
                    .map_err(|e| Outcome::fail(&e))?
            }
        };
        let answers = match &o.answers {
            Some(p) => read_answers(p)?,
            None => Value::Null,
        };
        let insp = parse(insp.as_bytes()).map_err(|e| Outcome::fail(&e.to_string()))?;
        propose_with(&insp, &answers, &estimate, &steps())
            .map_err(|e| Outcome::fail(&e.to_string()))
    };
    match (go(), plan) {
        (Err(e), _) => e,
        (Ok(t), None) => Outcome::ok((t + "\n").into_bytes()),
        (Ok(t), Some(plan)) => crate::llm::params_set::lines(&t, &plan),
    }
}
