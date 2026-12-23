//! `mzlab-cli quant targets`: a table of (m/z, RT window) targets integrated in many files, one pass per file (`mzlab_feat::quant_targets::run`, the
//! function of the Flow step `quant.targets@1` and of the browser). Files are mzML, maker's files and folders the readers take, or `.mzidx`; their
//! indexes are built once per run (or taken from `--cache DIR`), files on `--workers` threads. Progress goes to stderr, the long table (or `quant-targets/1` with `--json`) to stdout.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Value;

use mzlab_feat::quant_targets::{FilePass, Job as Prepared, Outcome as Integrated, MAX_WORKERS};

use crate::extract;
use crate::partial_read;
use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant targets: every target of a table integrated in every file, one pass per file.

usage: mzlab-cli quant targets --targets FILE|- INPUT... [--da D] [--min-sn N] [--offset 0|DA|auto|auto:MZ[@RT]] [--blank-pattern GLOBS]
                               [--standards GLOBS] [--rt-ref off|auto|ID[@RT]] [--sample LIST]
                               [--ions [--scan-type ems|epi|q1|sim|other]]
                               [--set NAME=VALUE...] [--log PATH] [--format csv|json] [--json] [--dry-run] [--out PATH] [--workers N] [--cache DIR]

  --targets FILE   (- reads the standard input) CSV (id,mz,rt_min,rt_max[,polarity][,role][,compound]) or JSON ([{...}] or {\"targets\":[...]}); polarity + or - (empty: every scan),
                   role target, standard or parent (where --offset auto measures the offset), or quantifier and qualifier: the ions of one compound
                   (same name in the compound column; a compound needs one quantifier), for SIM ions or ions of a full scan. The table then ends with
                   ion_ratio (qualifier area over quantifier area, both detected, apexes within 0.25 min), ion_ratio_ref, ion_ratio_tol, ion_ratio_eu and
                   ion_ratio_40, as peak table --columns ionratio writes them
  INPUT            mzML files, maker's files or folders (.d, .raw, .wiff), folders holding them, or .mzidx indexes; every file
                   name must be new (two files of one name are refused), and a .mzidx beside its source file is skipped
  --da D           half-window of every XIC, Da, 0.001 to 5 (default 0.5)
  --min-sn N       lowest S/N of a detected peak (default 3)
  --offset         m/z offset (observed - true): 0 (default), a number of Da (|D| <= 0.6), auto (measured per file and polarity on the first
                   standard/parent row; none: 0, logged) or auto:MZ[@RT] (measured on that ion)
  --rt-ref         keep the RT windows on an internal reference when batches drift: off (default), auto (first standard/parent row) or a
                   target id, each with @RT where it is expected (else its window center); per file every window moves by the apex found
                   minus that (never on a weak peak), written in the rt_shift_min column and the log; the search half-width is rt_span (0.6 min)
  --sample LIST    the samples to integrate of every input with several (a .wiff): ids as `sample list` gives them, `1,3,5` or `2-4`; each becomes one
                   file of the table, named by its sample name (the file name only breaks a tie; stderr says how each name was made, --dry-run and
                   --json carry `members`: name, FILE@ID, sample id). Without it such an input is its first sample and stderr says so
  --ions           also write area, height and S/N in ions (area_ions, height_ions, sn_ions) and the factor of each file and polarity (ions_per_cps, ion_source =
                   method|data, ion_scan_type) after every other column; the cps columns and the bytes without --ions are unchanged. The factor is the time of
                   a point from the method values (--set), else 1 / the ion quantum of the file; the log (files[].ion_scale) has the evidence and the choice
  --scan-type K    with --ions: the scan type that sets the time of a point (ems, epi, q1, sim, other); default: read from the scans of each file
  --blank-pattern  comma list of case-insensitive globs over the file names: the blanks; a target detected in a blank flags the samples in_blank
  --standards      the same kind of list for the standards: the median of their ion ratios is the reference (none: the ratios are written, not judged)
  --set NAME=VALUE any parameter of the step quant.targets@1 (repeatable): min_points (5) and min_shape (0.5, Gaussian correlation) of an
                   acceptable shape; shape gates, off at 0: min_half (scans at or over half the height), max_fwhm (s), max_asym (1 = symmetric);
                   ms_level (1), smooth_half (0 = automatic per trace) and valley (10 %) of the peak auto-lr engine;
                   with --ions the method values dwell_ms (sim), scan_s, step_da, mass_lo and mass_hi (q1, ems, epi), each above 0; fill_ms never changes the ions
  --log PATH       write the log (quant-targets-log/1: parameters, the offset of every file with its evidence, automatic choices, decisions =
                   the value, limit and pass of every check of each forced row, warnings)
  --format F       csv (default: file,id,area,height,sn,rt,flag,state,points,shape,start_rt,end_rt,peaks_in_window,smooth_half,mz_offset_da) or json
                   (quant-targets/1: the same rows as objects and the log); --json is --format json
  --dry-run        print quant-targets-plan/1 (files, blanks, targets, rows) and read no data
  --out PATH       write the table there instead of the standard output
  --workers N      files read at once, 1 to 8 (default: one per core, at most 8); the bytes written do not depend on it

Weak peaks in blanks or matrix counted as detected? Raise --min-sn and add a shape gate: --set min_half=3 (noise blips are 1-2 scans wide);
the rejected rows stay (state forced, numbers kept) and --log decisions says which check failed.
Every row is written: area counts x s, height counts, rt min. State: detected (S/N >= --min-sn and an acceptable shape),
forced (a peak under a threshold, numbers kept and flagged), absent (no peak) or na (not measured). Flags (;-joined, ok when none):
no_scans (na: no scan of that level and polarity, or the run ended before the middle of the window), no_peak, below_threshold (S/N under --min-sn, numbers kept), bad_shape, edge (apex on the first or last scan of the window), in_blank.
A damaged or cut file keeps its rows: stderr names it, --json lists it in `partial` (file, declared, read, cause) and the exit code is 3.
Exit codes: 0 ok; 2 usage (bad option or parameter, --scan-type or a method value without --ions); 3 a file read only in part; 4 targets table or a file missing or unreadable; 5 a --sample id the file does not have; 6 --out or --log cannot be written.";

struct Job {
    targets: PathBuf,
    inputs: Vec<PathBuf>,
    params: Vec<(String, Value)>,
    log: Option<PathBuf>,
    json: bool,
    dry: bool,
    out: Option<PathBuf>,
    workers: Option<usize>,
    /// `--sample`: the ids to take of every input with several samples
    sample: Option<Vec<u32>>,
}

/// The flags that are step parameters: flag, parameter name.
const PARAMS: [(&str, &str); 6] = [
    ("--da", "da"),
    ("--min-sn", "min_sn"),
    ("--offset", "offset"),
    ("--blank-pattern", "blank_pattern"),
    ("--standards", "standards"),
    ("--rt-ref", "rt_ref"),
];

fn job(args: Vec<String>) -> std::result::Result<Option<Job>, String> {
    let json = args.iter().any(|a| a == "--json");
    let mut valued: Vec<&str> = PARAMS.iter().map(|p| p.0).collect();
    valued.extend([
        "--targets",
        "--set",
        "--log",
        "--format",
        "--out",
        "--workers",
        "--sample",
        "--scan-type",
    ]);
    let Some(p) = extract::parse(args, &valued, &["--dry-run", "--ions"])? else {
        return Ok(None);
    };
    let targets = p
        .get("--targets")
        .ok_or("quant targets needs --targets FILE")?;
    if p.pos.is_empty() {
        return Err("quant targets needs at least one file or folder".into());
    }
    let mut params: Vec<(String, Value)> = PARAMS
        .iter()
        .filter_map(|(f, k)| p.get(f).map(|v| (k.to_string(), Value::Str(v.to_string()))))
        .collect();
    if p.flag("--ions") {
        params.push(("ions".into(), Value::Str("true".into())));
    }
    if let Some(k) = p.get("--scan-type") {
        params.push(("scan_type".into(), Value::Str(k.into())));
    }
    for s in p.all("--set") {
        let (k, v) = s
            .split_once('=')
            .ok_or(format!("--set takes NAME=VALUE, not {s}"))?;
        params.push((k.trim().to_string(), Value::Str(v.to_string())));
    }
    let csv = match p.get("--format") {
        None => !json,
        Some("csv") if json => return Err("--json and --format csv exclude each other".into()),
        Some("csv") => true,
        Some("json") => false,
        Some(_) => return Err("--format takes csv or json".into()),
    };
    let workers = match p.get("--workers") {
        None => None,
        Some(v) => Some(
            v.parse::<usize>()
                .ok()
                .filter(|n| (1..=MAX_WORKERS).contains(n))
                .ok_or(format!(
                    "--workers {v}: expected a whole number from 1 to {MAX_WORKERS}"
                ))?,
        ),
    };
    let sample = match p.get("--sample") {
        None => None,
        Some(v) => {
            Some(crate::sample_select::parse(v).map_err(|e| crate::error_text::human_error(&e))?)
        }
    };
    Ok(Some(Job {
        sample,
        workers,
        targets: targets.into(),
        inputs: p.pos.iter().map(PathBuf::from).collect(),
        params,
        log: p.get("--log").map(Into::into),
        json: !csv,
        dry: p.flag("--dry-run"),
        out: p.out(),
    }))
}

fn input_error(path: &Path, e: impl std::fmt::Display) -> Error {
    crate::error_text::file_error(path.display(), &e)
}

/// The files the inputs name, each once, in the order given (a folder: its files in name order). The rows name a file by its file name, so two
/// files of one name (in two subfolders, say) are refused; a `.mzidx` beside the file it was built from (same folder and stem) is skipped,
/// so that file is not integrated twice.
fn files(inputs: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut known = mzlab_lettori::estensioni();
    known.extend([".mzml", ".mzidx"]);
    let mut out: Vec<PathBuf> = Vec::new();
    for p in inputs {
        if !p.exists() {
            return Err(input_error(p, "no such file or folder"));
        }
        if p.is_dir() && !crate::flow_set::is_set_folder(p) {
            crate::convert_scan::scan(p, Path::new(""), &known, (&mut out, &mut Vec::new()))
                .map_err(|e| input_error(p, e))?;
        } else {
            out.push(p.clone());
        }
    }
    let mut seen: Vec<PathBuf> = Vec::new();
    out.retain(|p| {
        let c = p.canonicalize().unwrap_or_else(|_| p.clone());
        !seen.contains(&c) && {
            seen.push(c);
            true
        }
    });
    let stem = |p: &Path| p.with_extension("");
    let sources: Vec<PathBuf> = out
        .iter()
        .filter(|p| !is_index(p))
        .map(|p| stem(p))
        .collect();
    out.retain(|p| {
        let beside = is_index(p) && sources.contains(&stem(p));
        if beside {
            crate::said::say(&format!(
                "note: {} skipped: its source file is an input",
                p.display()
            ));
        }
        !beside
    });
    let mut names: Vec<String> = Vec::new();
    for p in &out {
        let n = name_of(p);
        if names.contains(&n) {
            return Err(Error::new("err.cli.input.twice").with("input", n));
        }
        names.push(n);
    }
    if out.is_empty() {
        return Err(Error::new("err.quant.targets.noFiles"));
    }
    Ok(out)
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned())
}

fn is_index(p: &Path) -> bool {
    name_of(p).to_lowercase().ends_with(".mzidx")
}

/// The bytes of the target list (`-`: the standard input).
fn read(path: &Path) -> Result<Vec<u8>> {
    if path.as_os_str() == "-" {
        let input = crate::argv::read_input("-");
        return input.map_err(|e| input_error(Path::new("- (standard input)"), e));
    }
    std::fs::read(path).map_err(|e| input_error(path, e))
}

/// Files at once when `--workers` is not given: one per core, at most `MAX_WORKERS` (past a few, one disk only seeks between the files) and at
/// most one per file.
fn default_workers(files: usize) -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(MAX_WORKERS)
        .min(files)
        .max(1)
}

/// A file of the run: its dataset, the label that picks its sample (empty: the first or only one) and the name its rows carry.
struct Item {
    path: PathBuf,
    label: String,
    name: String,
}

/// The items of the run, the `members` of the answer (empty without `--sample`) and the stderr notes. Without `--sample` an input that holds several samples
/// is its first and a note names the way to the others; with it each chosen sample is an item named by `sample_members` (the label rule of `features`).
fn items(paths: &[PathBuf], sample: &Option<Vec<u32>>) -> Result<(Vec<Item>, String, String)> {
    let Some(want) = sample else {
        let notes = paths
            .iter()
            .map(|p| crate::sample_select::members::first_sample_note(p, "note.quant.firstSample"))
            .collect();
        let items = paths
            .iter()
            .map(|p| Item {
                path: p.clone(),
                label: String::new(),
                name: name_of(p),
            })
            .collect();
        return Ok((items, String::new(), notes));
    };
    let picked = crate::sample_select::members::expand(paths, want)?;
    let notes = crate::sample_select::members::notes(&picked);
    let mut o = mzlab_core::json::Out::default();
    o.raw("\"members\":[");
    let mut first = true;
    for m in picked.iter().filter(|m| m.id.is_some()) {
        let id = m.id.unwrap_or(0);
        o.raw(if first { "{\"name\":" } else { ",{\"name\":" })
            .str(&m.column)
            .raw(",\"member\":")
            .str(&format!("{}@{id}", name_of(&m.path)))
            .raw(&format!(",\"sample_id\":{id},\"sample\":"))
            .str(&m.sample)
            .raw(",\"label\":")
            .str(match m.kind {
                crate::sample_label::Kind::Own => "own",
                crate::sample_label::Kind::Tie => "tie",
                crate::sample_label::Kind::Numbered => "numbered",
            })
            .raw("}");
        first = false;
    }
    o.raw("]");
    let items: Vec<Item> = picked
        .into_iter()
        .map(|m| Item {
            name: if m.id.is_some() {
                m.column
            } else {
                name_of(&m.path)
            },
            path: m.path,
            label: m.label,
        })
        .collect();
    // a column and the name of another input may still be one name
    let mut seen: Vec<&str> = Vec::new();
    for i in &items {
        if seen.contains(&i.name.as_str()) {
            return Err(Error::new("err.cli.input.twice").with("input", i.name.clone()));
        }
        seen.push(&i.name);
    }
    Ok((items, o.0, notes))
}

/// The passes in file order, with what each read left out recorded for this thread (exit 3) and, when there is some, the member
/// `"partial":[{"file","declared","read","cause"}]` of the answer.
fn told(
    passes: Vec<(Result<FilePass>, Vec<partial_read::Partial>)>,
    items: &[Item],
) -> Result<(Vec<FilePass>, Option<String>)> {
    let mut whole = Vec::with_capacity(passes.len());
    let mut partial = Vec::new();
    for ((made, lost), item) in passes.into_iter().zip(items) {
        whole.push(made?);
        partial.extend(lost.first().map(|p| {
            let name = crate::extract::jstr(&item.name);
            format!("{{\"file\":{name},{}}}", partial_read::fields(p))
        }));
        partial_read::give(lost);
    }
    let member = (!partial.is_empty()).then(|| format!("\"partial\":[{}]", partial.join(",")));
    Ok((whole, member))
}

fn run_job(j: &Job, said: &mut String) -> Result<(String, String)> {
    let targets = read(&j.targets)?;
    let found = files(&j.inputs)?;
    let (items, members, notes) = items(&found, &j.sample)?;
    *said = notes;
    let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
    if j.dry {
        let plan = mzlab_feat::quant_targets::plan(&names, &targets, &j.params)?;
        let plan = if members.is_empty() {
            plan
        } else {
            with_key(plan, &members)
        };
        return Ok((plan, String::new()));
    }
    // parameters and table are checked before any index is built
    let workers = j.workers.unwrap_or_else(|| default_workers(items.len()));
    let job =
        mzlab_feat::quant_targets::prepare(&names, &targets, &j.params)?.with_workers(workers);
    let (out, partial) = integrate(&job, &items, workers)?;
    say_warnings(&out);
    for h in &out.hints {
        crate::said::say(&hint_line(h));
    }
    // the hints also go in the --json answer, beside the log and only when there are some: the log file stays the bytes of the site, whose
    // .wasm has no hints (docs/agenti/quant-targets.md)
    let mut table = if j.json { out.json() } else { out.csv };
    if j.json && !members.is_empty() {
        table = with_key(table, &members);
    }
    if let Some(p) = partial.filter(|_| j.json) {
        table = with_key(table, &p);
    }
    Ok(match hints_json(&out.hints) {
        Some(h) if j.json => (with_key(table, &h), out.log),
        _ => (table, out.log),
    })
}

fn say_warnings(out: &Integrated) {
    for w in &out.warnings {
        let text = crate::error_text::catalog_text(w).unwrap_or_default();
        crate::said::say(&format!("warning: {text} ({w})"));
    }
}

/// The passes of `job` over the files of `items` on `workers` threads, joined, with the `partial` member of the answer when a read left something out.
fn integrate(
    job: &Prepared,
    items: &[Item],
    workers: usize,
) -> Result<(Integrated, Option<String>)> {
    let n = items.len();
    // the bytes do not depend on the workers, so the count is said on stderr and not in the log
    eprintln!("note: {n} files on {workers} workers");
    let budget =
        mzlab_core::budget_auto::index_budget(mzlab_core::budget_auto::native_auto_mb(), workers);
    extract::with_tmp("quant", |tmp| {
        // each file is one pass on its own thread: its index (built here unless given), then every target; the passes are joined in file order
        let pass = |k: usize| {
            let it = &items[k];
            let p = &it.path;
            eprintln!("[{}/{n}] {}", k + 1, it.name);
            if is_index(p) {
                return job.file(k, crate::flow_base::open(p)?);
            }
            let idx = tmp.join(format!("{k}.mzidx"));
            crate::flow_pace::build_index_of(p, &it.label, &idx, budget)?;
            let pass = job.file(k, crate::flow_base::open(&idx)?);
            let _ = std::fs::remove_file(&idx);
            pass
        };
        // what a read left out is recorded by its thread: taken here with the pass, said in file order by `told`
        let passes = crate::par::par_map_with(workers, n, |k| {
            let seen = partial_read::count();
            let made = pass(k);
            (made, partial_read::take(seen))
        });
        let (whole, partial) = told(passes, items)?;
        Ok((job.finish(whole), partial))
    })
}

/// The run of `quant ion-ratio --targets`: the list integrated in every file with the defaults of `quant targets`, `standard` saying from the names of the
/// files which are standards. `None`: no ion of a compound in the list.
pub(crate) fn ion_ratios(
    targets: &str,
    inputs: &[String],
    standard: Vec<bool>,
) -> Result<Option<Integrated>> {
    let bytes = read(Path::new(targets))?;
    let items: Vec<Item> = (inputs.iter())
        .map(|p| Item {
            path: p.into(),
            label: String::new(),
            name: crate::quant_ion_ratio_cmd::shown(inputs, p),
        })
        .collect();
    let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
    let workers = default_workers(items.len());
    let job = mzlab_feat::quant_targets::prepare(&names, &bytes, &[])?
        .with_workers(workers)
        .with_standards(standard);
    if !job.has_ratios() {
        return Ok(None);
    }
    let (out, _) = integrate(&job, &items, workers)?;
    say_warnings(&out);
    Ok(Some(out))
}

/// `"hints":[{"key","params":{...},"text"}]` of the run, or `None` when the data pointed at no switch.
fn hints_json(hints: &[mzlab_feat::quant_targets::Hint]) -> Option<String> {
    if hints.is_empty() {
        return None;
    }
    let mut o = mzlab_core::json::Out::default();
    o.raw("\"hints\":[");
    for (i, h) in hints.iter().enumerate() {
        o.raw(if i > 0 { ",{\"key\":" } else { "{\"key\":" })
            .str(h.key)
            .raw(",\"params\":{");
        for (k, (name, v)) in h.params.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" })
                .str(name)
                .raw(":")
                .str(v);
        }
        o.raw("},\"text\":").str(&hint_text(h)).raw("}");
    }
    Some(o.0 + "]")
}

/// `json` (an object) with the member `member` added at its end.
fn with_key(mut json: String, member: &str) -> String {
    if let Some(i) = json.rfind('}') {
        json.insert_str(i, &format!(",{member}"));
    }
    json
}

/// The catalogue text of a hint with its `{name}` words filled.
fn hint_text(h: &mzlab_feat::quant_targets::Hint) -> String {
    let mut t = crate::error_text::catalog_text(h.key)
        .unwrap_or_default()
        .to_string();
    for (k, v) in &h.params {
        t = t.replace(&format!("{{{k}}}"), v);
    }
    t
}

/// A hint as one stderr line: its text, then the key.
fn hint_line(h: &mzlab_feat::quant_targets::Hint) -> String {
    format!("hint: {} ({})", hint_text(h), h.key)
}

pub fn run(args: Vec<String>) -> Outcome {
    let j = match job(args) {
        Ok(Some(j)) => j,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let mut said = String::new();
    let (table, log) = match run_job(&j, &mut said) {
        Ok(t) => t,
        Err(e) => return crate::sample_select::fail(&e),
    };
    if let Some(p) = j.log.as_ref().filter(|_| !j.dry)
        && let Err(e) = crate::emit::write_whole(p, log.as_bytes())
    {
        return Outcome::fail_error(
            &Error::new("err.cli.out")
                .with("path", p.display())
                .with("detail", e),
        );
    }
    let mut done = crate::emit(table, &j.out);
    done.stderr += &said;
    done
}
