//! `mzlab-cli estimate FILE... [--axis da|ppm] [--polarity +|-] [--emit-set PLAN.json] [--json]` (AU-6): the parameters of detection measured on the files
//! (`features.estimate`, the function `flow run` and the page call) and put together by `mzlab_core::estimates` (`estimate/1`): per value the median over the
//! files with its figures, and the plan parameters it would set, each with the evidence. Nothing is written to a plan: `--emit-set` prints the `--set` lines.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::flow::value_text;
use mzlab_core::json::{self, Value};
use mzlab_core::jsonb::{text, write, Obj};
use mzlab_ops::run::feat::run_estimate::estimate_of;

use crate::extract::{self, Parsed};

#[path = "estimate_opt.rs"]
pub mod opt;
use crate::Outcome;

const HELP: &str = "mzlab-cli estimate: the detection parameters measured on the data of one or more files (noise floor, minimum height, m/z tolerance, RT tolerance, mass
defect, RT drift between files), put together over the files with the figures behind each value, and the plan parameters they would set. An estimate is a measurement of THESE files, never a
setting: nothing is applied, the lines are printed for you to pass with `--set`.

usage: mzlab-cli estimate FILE... [--axis da|ppm] [--polarity +|-] [--sample ID] [--samples FILE] [--band-width DA] [--moved MIN] [--search MIN] [--emit-set PLAN.json] [--optimize [--files N] [--budget TIME] [--weights NAME=N,...]] [--json] [--out PATH]

  FILE               an mzML, or any file the app reads; each file is measured on its own, the values are the median over the files
  --axis da|ppm      the m/z axis to measure with; default the one the file decides (unit resolution: da) and said in `files`
  --polarity +|-      the polarity to measure (1 and -1 also work); default the one the file decides
  --sample ID        one sample of a file with several (.wiff); default the first
  --samples FILE     samples/1 roles for the blank bands; default the roles the file names propose
  --band-width DA    width of the m/z bands of the blank level (default 50)
  --moved MIN        RT shift that counts as drift (default 0.1)
  --search MIN       RT window of the anchor search (default 1)
  --emit-set PLAN    print one `--set INSTANCE.NAME=VALUE` line per parameter of the plan's steps the estimates set, each with its evidence as a comment; the plan is not written
  --optimize         try a small grid of floor, min_height, tolerance and peak points around the measured values on a subset of the files; every trial is scored and printed (estimate-opt/1 with --json), the best as --set lines; nothing is applied
  --files N          --optimize: files in the subset (default 4: the first blank, the first QC, the rest evenly spread)
  --budget TIME      --optimize: stop between trials after TIME (90s, 20m); exit 9 with the trials done
  --weights LIST     --optimize: weights of the score components rows, shape, iso, blank, cv (default all 1; 0 leaves one out), as shape=2,blank=0.5
  --json             estimate/1: summary, files (their estimates/1), values (median, min, max, points, per file), params (set, current value, rule), skipped, hints, drift, blank (the blank level per m/z band), choices, notes
  --out PATH         write there instead of the standard output

Peak width and dead volume: the FWHM gives `peak_width_s` (half to twice the median, in seconds; only for instances of `features.detect` with `algorithm` centwave), the dead time gives `tp.dig_lr` `rt_min` (unit axis).
RT drift: the strongest ions of each file are matched to the file with most anchors; files whose anchors moved by 0.1 min or more give `rt_warp` lines (`loess`/`ransac` for `align` when uneven) (`drift`), never applied.
files that do not agree on polarity and axis: the group most files share gives the values, the others are listed in `left_out`; fewer than 3 files give a note, never a refusal.
exit 0 done, 1 a file gave no estimate or no value has a median (the others are answered), 2 usage or a samples file that is not samples/1, 3 the plan is not a plan, 4 a file, the plan or the samples file is missing, 5 unknown sample, 6 output not written, 9 --optimize stopped by --budget (the answer holds the trials done)";

/// The members of the `--set` comment of one proposed parameter.
fn comment(p: &Value, group: &str) -> String {
    if let Some(e) = p.get("evidence").and_then(Value::str) {
        return format!("drift: {e}; proposal, not applied");
    }
    let n = |k: &str| p.get(k).map(value_text).unwrap_or_default();
    let now = match p.get("current") {
        Some(Value::Null) | None => "the plan does not write it".to_string(),
        Some(v) => format!("the plan has {}", value_text(v)),
    };
    // a band (the FWHM): the figures are in seconds and the value spans half to twice the median
    let band = match p.get("value") {
        Some(Value::Arr(_)) => format!(
            " {}; the value is half to twice the median, centwave only (needs {}.algorithm=centwave)",
            p.get("unit").and_then(Value::str).unwrap_or(""),
            p.get("instance").and_then(Value::str).unwrap_or("")
        ),
        _ => String::new(),
    };
    format!(
        "{}: median of {} file(s) of {group}, min {}, max {}{band}; {now}",
        p.get("from").and_then(Value::str).unwrap_or(""),
        n("files"),
        n("min"),
        n("max")
    )
}

/// `--set` lines of the proposals, one per line, each with its evidence.
fn set_lines(doc: &Value) -> String {
    let s = doc.get("summary");
    let group = format!(
        "polarity {} axis {}",
        s.and_then(|s| s.get("polarity"))
            .map_or(String::new(), value_text),
        s.and_then(|s| s.get("axis"))
            .and_then(Value::str)
            .unwrap_or("")
    );
    doc.get("params")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|p| {
            format!(
                "--set {}   # {}\n",
                p.get("set").and_then(Value::str).unwrap_or(""),
                comment(p, &group)
            )
        })
        .collect()
}

/// The hints of the answer (`hints`: the `nominal` profile), one line each with the numbers; `lead` is what the line starts with. Nothing here is applied.
fn hint_lines(doc: &Value, lead: &str) -> String {
    doc.get("hints")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|h| {
            let n = |k: &str| h.get(k).map(value_text).unwrap_or_default();
            let pct = |k: &str| {
                let x = h.get(k).and_then(Value::f64).unwrap_or(0.0);
                value_text(&Value::Num((x * 1000.0).round() / 10.0))
            };
            format!(
                "{lead}--set {}   # hint, not applied: nominal-resolution signature in {} of {} file(s), {}% of candidate rows between the nominal and the lr height, {}% of them one ion split across the grids\n",
                h.get("set").and_then(Value::str).unwrap_or(""),
                n("files"),
                n("of"),
                pct("between_share"),
                pct("split_share")
            )
        })
        .collect()
}

/// The blank level per m/z band (`blank`), one line per band; empty when no file is a blank. Evidence only, nothing is set.
fn blank_lines(doc: &Value) -> String {
    let Some(b) = doc.get("blank") else {
        return String::new();
    };
    let bands = b.get("bands").map_or(&[][..], Value::arr);
    if bands.is_empty() {
        return String::new();
    }
    let n = |v: &Value, k: &str| v.get(k).map(value_text).unwrap_or_default();
    let mut out = format!("\nblank level per m/z band ({} Da, roles from {}; evidence, nothing is set):\nband (m/z)      median   min .. max   files  vs typical\n", n(b, "width"), b.get("roles").and_then(Value::str).unwrap_or(""));
    for v in bands {
        let band = format!("{} .. {}", n(v, "lo"), n(v, "hi"));
        let range = format!("{} .. {}", n(v, "min"), n(v, "max"));
        out += &format!(
            "{band:<15} {:<8} {range:<12} {:<6} {}\n",
            n(v, "median"),
            n(v, "files"),
            n(v, "vs_typical")
        );
    }
    out
}

/// The values and the proposals as an aligned table.
fn table(doc: &Value) -> String {
    let n = |v: &Value, k: &str| v.get(k).filter(|x| !x.is_null()).map(value_text);
    let mut out = String::from("value        median        min .. max   files  unit\n");
    for v in doc.get("values").map_or(&[][..], Value::arr) {
        let name = v.get("name").and_then(Value::str).unwrap_or("");
        let med = n(v, "median").unwrap_or_else(|| "-".into());
        let range = match (n(v, "min"), n(v, "max")) {
            (Some(a), Some(b)) => format!("{a} .. {b}"),
            _ => "-".into(),
        };
        let files = n(v, "files").unwrap_or_default();
        let unit = v.get("unit").and_then(Value::str).unwrap_or("");
        out += &format!("{name:<12} {med:<13} {range:<12} {files:<6} {unit}\n");
    }
    let lines = set_lines(doc);
    if !lines.is_empty() {
        out += "\nwould set (pass with --set; --emit-set PLAN.json names your instances):\n";
        out += &lines;
    }
    out += &blank_lines(doc);
    let hints = hint_lines(doc, "");
    if !hints.is_empty() {
        out += "\nhint (nothing is applied; pass it with --set to use it):\n";
        out += &hints;
    }
    out
}

/// The `estimates/1` of one file as an entry, with what the file decided on its own (`decided`).
fn entry(f: &Path, sample: Option<u32>, given: &[(String, Value)]) -> Result<(Value, String)> {
    extract::with_tmp("estimate", |tmp| {
        let mut s = extract::open_sample(f, sample, tmp)?;
        let (doc, decided) = estimate_of(&mut s.routes.idx, &s.name, given)?;
        let mut v = json::parse(doc.as_bytes())?;
        if let Value::Obj(members) = &mut v
            && !decided.is_empty()
        {
            let list = decided
                .into_iter()
                .map(|(k, val, proof)| {
                    Obj::new()
                        .put("name", text(&k))
                        .put("value", val)
                        .put("proof", proof)
                        .done()
                })
                .collect();
            members.push(("decided".into(), Value::Arr(list)));
        }
        Ok((v, s.note))
    })
}

/// `--axis` and `--polarity` as the values every file is measured with, or the usage error.
fn given_of(p: &Parsed) -> std::result::Result<Vec<(String, Value)>, Error> {
    let mut given = Vec::new();
    match p.get("--axis").map(str::to_lowercase).as_deref() {
        None => {}
        Some("da") => given.push(("axis".into(), Value::Str("Da".into()))),
        Some("ppm") => given.push(("axis".into(), Value::Str("ppm".into()))),
        Some(v) => return Err(Error::new("err.cli.estimate.axis").with("value", v)),
    }
    match p.get("--polarity") {
        None => {}
        Some("+" | "1") => given.push(("polarity".into(), Value::Num(1.0))),
        Some("-" | "-1") => given.push(("polarity".into(), Value::Num(-1.0))),
        Some(v) => return Err(Error::new("err.cli.estimate.polarity").with("value", v)),
    }
    let width = match p.get("--band-width") {
        None => mzlab_feat::params_bands::BAND_WIDTH,
        Some(v) => v
            .parse::<f64>()
            .ok()
            .filter(|w| (1.0..=1000.0).contains(w))
            .ok_or_else(|| Error::new("err.cli.estimate.bandWidth").with("value", v))?,
    };
    given.push(("band_width".into(), Value::Num(width)));
    Ok(given)
}

/// The `drift` limits of the request (`--moved`, `--search`, minutes, above 0), `null` when neither is given so the answer keeps its defaults.
fn drift_of(p: &Parsed) -> Result<Value> {
    let mut o = Obj::new();
    for (opt, key) in [("--moved", "min"), ("--search", "search")] {
        if let Some(v) = p.get(opt) {
            let x = v.parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0);
            let x = x.ok_or_else(|| {
                Error::new("err.cli.estimate.drift")
                    .with("option", opt)
                    .with("value", v)
            })?;
            o = o.n(key, x);
        }
    }
    let d = o.done();
    Ok(if d.entries().is_empty() {
        Value::Null
    } else {
        d
    })
}

/// The plan `--emit-set` names (`null` without it), or the failure to report.
fn plan_of(p: &Parsed) -> std::result::Result<Value, Outcome> {
    let Some(path) = p.get("--emit-set") else {
        return Ok(Value::Null);
    };
    let bytes = std::fs::read(path).map_err(|e| {
        let err = Error::new("err.flow.io").with("detail", format!("{path}: {e}"));
        Outcome::fail_error(&err)
    })?;
    match json::parse(&bytes) {
        Ok(v) if v.get("steps").is_some_and(|s| matches!(s, Value::Arr(_))) => Ok(v),
        Ok(_) => Err(Outcome::fail_error(
            &Error::new("err.flow.shape")
                .with("path", "steps")
                .with("expected", "array"),
        )),
        Err(_) => Err(Outcome::fail_error(&Error::new("err.flow.json"))),
    }
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let as_json = args.iter().any(|a| a == "--json");
    let p = match extract::parse(
        args,
        &[
            "--axis",
            "--polarity",
            "--sample",
            "--samples",
            "--band-width",
            "--moved",
            "--search",
            "--emit-set",
            "--out",
            "--files",
            "--budget",
            "--weights",
        ],
        &["--optimize"],
    ) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let files: Vec<PathBuf> = p.pos.iter().map(PathBuf::from).collect();
    if files.is_empty() {
        return Outcome::fail_error(&Error::new("err.cli.estimate.needsFile"));
    }
    if p.flag("--optimize") {
        return opt::run_optimize(&p, files, as_json);
    }
    if let Some(o) = (["--files", "--budget", "--weights"].iter()).find(|o| p.get(o).is_some()) {
        return Outcome::fail(&format!("{o} goes with --optimize"));
    }
    let given = match given_of(&p) {
        Ok(g) => g,
        Err(e) => return Outcome::fail_error(&e),
    };
    if let Some(e) = crate::raw_cmd::missing(&files) {
        return crate::sample_select::fail(&e);
    }
    let plan = match plan_of(&p) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let (mut entries, mut notes, mut bad) = (Vec::new(), String::new(), 0);
    for f in &files {
        let sample = match p.sample(f) {
            Ok(s) => s,
            Err(m) => return Outcome::fail_error(&Error::new("err.cli.usage").with("message", m)),
        };
        match entry(f, sample, &given) {
            Ok((v, note)) => {
                entries.push(v);
                notes += &note;
            }
            Err(e) if crate::raw_cmd::whole_run(&e) => return crate::sample_select::fail(&e),
            Err(e) => {
                bad += 1;
                // the values come from the other files: the one left out is said with its reason
                notes += &format!(
                    "warning: {}: {}\n",
                    f.display(),
                    crate::error_text::human_error(&e)
                );
                let t = crate::raw_cmd::error_entry(f, &e, "estimate");
                entries.push(json::parse(t.as_bytes()).unwrap_or(Value::Null));
            }
        }
    }
    let roles = match p.get("--samples") {
        None => Value::Null,
        Some(path) => match read_roles(path) {
            Ok(v) => v,
            Err(o) => return o,
        },
    };
    answer(&p, entries, plan, roles, notes, bad, as_json)
}

/// The `samples/1` document `--samples` names, or the failure to report (exit 4 missing, 3 not a samples document).
fn read_roles(path: &str) -> std::result::Result<Value, Outcome> {
    let bytes = std::fs::read(path).map_err(|e| {
        Outcome::fail_error(&Error::new("err.flow.io").with("detail", format!("{path}: {e}")))
    })?;
    let v = json::parse(&bytes).map_err(|_| Outcome::fail_error(&Error::new("err.flow.json")))?;
    mzlab_core::samples::from_json(&bytes).map_err(|e| Outcome::fail_error(&e))?;
    Ok(v)
}

/// The engine's document with the `blank` member (`mzlab_core::estimates_blank`) added before the closing brace.
fn with_blank(answer: &str, blank: &str) -> String {
    match answer.trim_end().strip_suffix('}') {
        Some(body) => format!("{body},\"blank\":{}}}\n", blank.trim_end()),
        None => answer.to_string(),
    }
}

/// The `estimate/1` of `files` for `llm params` (the first sample of each file, the polarity and axis each file decides): a file that gives no estimate is an
/// error entry that the aggregate counts in `summary.no_estimate`; `None` when no file could be put together.
pub(crate) fn estimate_of_files(files: &[PathBuf]) -> Option<Value> {
    let entries: Vec<Value> = files
        .iter()
        .map(|f| match entry(f, None, &[]) {
            Ok((v, _)) => v,
            Err(e) => {
                let t = crate::raw_cmd::error_entry(f, &e, "estimate");
                json::parse(t.as_bytes()).unwrap_or(Value::Null)
            }
        })
        .collect();
    let body = write(
        &Obj::new()
            .put("files", Value::Arr(entries))
            .put("plan", Value::Null)
            .done(),
    );
    json::parse(mzlab_core::estimates::route(&body).ok()?.as_bytes()).ok()
}

/// The engine's document with the `citation` member added at the end of the object and nothing else changed; a text that is not an object is returned as it is.
pub(crate) fn with_citation(answer: &str) -> String {
    match answer.trim_end().strip_suffix('}') {
        Some(body) if body.starts_with('{') => {
            format!("{body},{}}}\n", crate::citation::member())
        }
        _ => answer.to_string(),
    }
}

/// Said when every value is empty: the files hold no spectra the parameters can be measured on (an MRM file, for example).
const NOTHING_MEASURED: &str = "nothing could be measured: the files have no MS1 spectra to estimate these values from (a file of MRM channels or of MS2 scans only has none)";

/// Said when no file could be read: a line for each one says why.
const NO_FILE_READ: &str = "nothing could be measured: no file could be read";

/// The notes of the document, a line each.
fn note_lines(doc: &Value) -> String {
    let mut notes = String::new();
    for n in doc.get("notes").map_or(&[][..], Value::arr) {
        // the note's own text (`key` and `params` are what the document carries), never the raw JSON object
        let params = n.get("params").map_or_else(Vec::new, |m| {
            m.entries()
                .iter()
                .map(|(k, v)| (k.clone(), value_text(v)))
                .collect()
        });
        let key = n.get("key").and_then(Value::str).unwrap_or_default();
        notes += &format!("note: {}\n", crate::error_text::notice_text(key, params));
    }
    notes
}

/// Puts the entries together (`mzlab_core::estimates::route`) and prints the form asked for; exit 1 when a file gave no estimate or nothing was measured.
fn answer(
    p: &Parsed,
    entries: Vec<Value>,
    plan: Value,
    roles: Value,
    mut notes: String,
    bad: usize,
    as_json: bool,
) -> Outcome {
    let given = entries.len();
    let blank_body = write(
        &Obj::new()
            .put("files", Value::Arr(entries.clone()))
            .put("samples", roles)
            .done(),
    );
    let drift = match drift_of(p) {
        Ok(d) => d,
        Err(e) => return Outcome::fail_error(&e),
    };
    let mut req = Obj::new()
        .put("files", Value::Arr(entries))
        .put("plan", plan);
    if !drift.is_null() {
        req = req.put("drift", drift);
    }
    let body = write(&req.done());
    let answer = match mzlab_core::estimates::route(&body) {
        Ok(a) => a,
        Err(e) => return Outcome::fail_error(&e),
    };
    let answer = match mzlab_core::estimates_blank::route(&blank_body) {
        Ok(b) => with_blank(&answer, &b),
        Err(e) => return Outcome::fail_error(&e),
    };
    let doc = match json::parse(answer.as_bytes()) {
        Ok(d) => d,
        Err(e) => return Outcome::fail_error(&e),
    };
    let no_estimate = doc
        .get("summary")
        .and_then(|s| s.get("no_estimate"))
        .and_then(Value::f64)
        .unwrap_or(0.0);
    let empty = doc
        .get("values")
        .map_or(&[][..], Value::arr)
        .iter()
        .all(|v| v.get("median").is_none_or(Value::is_null));
    notes += &note_lines(&doc);
    let out = if as_json {
        with_citation(&answer)
    } else if p.get("--emit-set").is_some() {
        set_lines(&doc) + &hint_lines(&doc, "# ")
    } else {
        table(&doc)
    };
    let mut o = crate::emit(out, &p.out());
    if o.code == 0 {
        o.stderr = notes;
        if bad > 0 || no_estimate > 0.0 || empty {
            o.code = crate::exit::DATA;
        }
        if empty {
            // the first line of the error: without it only the notes were left, and one of them passed for the cause
            let cause = if bad == given {
                NO_FILE_READ
            } else {
                NOTHING_MEASURED
            };
            o.stderr = format!("error: {cause}\n{}", o.stderr);
        }
    }
    o
}
