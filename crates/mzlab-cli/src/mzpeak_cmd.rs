//! `mzlab-cli file mzpeak INPUT... --out FOLDER`: mzML and vendor files as mzPeak archives (HUPO-PSI, draft 0.9). An mzML is written as it is
//! (`mzlab_lettori::mzpeak_write`, the writer of the site and of the app); any other file becomes an mzML first, in a work folder, by `file convert`.
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out, Value};
use mzlab_lettori::mzpeak_write::{self, Summary, VERSION};

use crate::Outcome;

#[cfg(test)]
#[path = "mzpeak_cmd_tests.rs"]
mod tests;

pub(crate) const HELP: &str = "mzlab-cli file mzpeak: mzML and vendor files to mzPeak, the archive format of HUPO-PSI (draft 0.9).

usage: mzlab-cli file mzpeak INPUT... --out FOLDER [--sample LIST] [--name file|sample] [--peaks WHICH] [--spectrum TYPE] [--dad-delay D] [--workers N] [--keep-origin] [--force] [--json] [--dry-run]

  INPUT...       mzML files (also .mzML.gz), vendor files, makers' folders, or folders of them
  --out FOLDER   where NAME.mzpeak is written, one for each mzML or sample
  --force        replaces the .mzpeak files that are in FOLDER already; without it the run stops before it writes anything (exit 6)
  --json         the mzpeak-write/1 document on stdout: {schema, dry_run, version, out, items}; one item for each archive: input, output, sha256, bytes,
                 spectra, wavelength_spectra, chromatograms, points; or input, error, cause
  --dry-run      says which archives would be written, without writing anything
  --help         this text

For the inputs that are not mzML yet, the options of `file convert`: they become mzML first, in a work folder of --out that is removed at the end
  --sample LIST  which samples: 1,3,5 or 2-4
  --name WHICH   the archive is called after the file (default) or after the sample
  --peaks WHICH  the peaks written: file (default), profile or mzlab (centroids of mzLab)
  --spectrum TYPE
                 the type of the spectra: auto (default), profile or centroid
  --dad-delay D  moves the UV traces onto the MS clock: auto or signed minutes
  --workers N    files converted at once
  --keep-origin  keeps the folder, computer and user names of the file

The format is a draft: an archive says its version (0.9.0), and a reader of a later version may refuse it. Keep the original file. Every m/z, time and
intensity is kept with its number type. `mzlab-cli file convert` turns an .mzpeak back into mzML.

progress goes to stderr (one line per file), stdout lists the archives; exit codes: 0 done, 1 a file failed (the others are written), 2 usage, 3 written, but a vendor file was read in part
(a warning names it), 4 an input is missing or holds nothing to convert, 5 a --sample id the dataset does not have, 6 an archive exists (no --force) or cannot be written";

/// The options handed to `file convert` with their value, and the one that has none.
const PASSED: [&str; 6] = [
    "--sample",
    "--name",
    "--peaks",
    "--spectrum",
    "--dad-delay",
    "--workers",
];

#[derive(Default)]
struct Args {
    inputs: Vec<PathBuf>,
    out: PathBuf,
    passed: Vec<String>,
    force: bool,
    json: bool,
    dry: bool,
}

fn parse_args(args: Vec<String>) -> std::result::Result<Option<Args>, String> {
    let mut a = Args::default();
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--help" | "-h" => return Ok(None),
            "--force" => a.force = true,
            "--json" => a.json = true,
            "--dry-run" => a.dry = true,
            "--keep-origin" => a.passed.push(x),
            o if o == "--out" || PASSED.contains(&o) => {
                let v = it.next().ok_or(format!("{x} needs a value"))?;
                if o == "--out" {
                    a.out = v.into();
                } else {
                    a.passed.extend([x, v]);
                }
            }
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ => a.inputs.push(x.into()),
        }
    }
    if a.inputs.is_empty() {
        return Err("no input: pass a file, a maker's folder or a folder that holds them".into());
    }
    if a.out.as_os_str().is_empty() {
        return Err("file mzpeak needs --out FOLDER".into());
    }
    Ok(Some(a))
}

/// One archive to write.
struct Job {
    /// The file the user gave.
    input: String,
    /// The mzML it is written from, and why there is none.
    mzml: std::result::Result<PathBuf, String>,
    to: PathBuf,
}

/// The work folder, removed at the end.
struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The mzML name `p` without `.mzML` or `.mzML.gz`; `None` for any other file.
fn mzml_stem(p: &Path) -> Option<String> {
    let name = p.file_name()?.to_string_lossy().into_owned();
    let low = name.to_ascii_lowercase();
    let end = [".mzml", ".mzml.gz"].iter().find(|e| low.ends_with(**e))?;
    p.is_file().then(|| name[..name.len() - end.len()].into())
}

fn text(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(|v| v.str())
        .unwrap_or_default()
        .to_string()
}

/// The jobs of the inputs that are not mzML, from the `convert/1` document of `file convert`, with its exit code and what it said. A run that
/// answers no document (usage, missing input) is the outcome of this command.
fn converted(
    a: &Args,
    others: &[PathBuf],
    work: &Path,
    dry: bool,
) -> std::result::Result<(Vec<Job>, u8, String), Outcome> {
    let mut args: Vec<String> = others.iter().map(|p| p.display().to_string()).collect();
    args.extend(["--out".into(), work.display().to_string(), "--json".into()]);
    args.extend(a.passed.iter().cloned());
    args.extend(dry.then(|| "--dry-run".to_string()));
    let o = crate::convert::run(args);
    let Ok(doc) = parse(&o.stdout) else {
        return Err(o);
    };
    let items = doc.get("items").map(|v| v.arr()).unwrap_or_default();
    let jobs = items.iter().map(|i| {
        let input = text(i, "input");
        // an mzML met in a folder has no output of its own: it is written as it is
        let given = PathBuf::from(&input);
        let made = match text(i, "output") {
            o if !o.is_empty() => Ok(PathBuf::from(o)),
            _ if i.get("reason").is_some() => Ok(given.clone()),
            _ => Err(text(i, "cause")),
        };
        let stem = mzml_stem(made.as_ref().unwrap_or(&given))
            .or_else(|| Some(made.as_ref().ok()?.file_stem()?.to_string_lossy().into()))
            .unwrap_or_else(|| text(i, "label"));
        Job {
            input,
            to: a.out.join(format!("{stem}.mzpeak")),
            mzml: made,
        }
    });
    // what the readers have to say of the files; the counts and the causes are said again for the archives
    let said = o.stderr.lines().filter(|l| {
        (l.starts_with("warning:") || l.starts_with("note:"))
            && !l.ends_with(crate::convert_scan::MZML_REASON)
    });
    let said = said.map(|l| format!("{l}\n")).collect();
    Ok((jobs.collect(), o.code, said))
}

/// Every archive to write, by what the inputs are (`dry`: nothing is converted).
fn jobs(a: &Args, work: &Path, dry: bool) -> std::result::Result<(Vec<Job>, u8, String), Outcome> {
    let (mut list, mut others) = (Vec::new(), Vec::new());
    for p in &a.inputs {
        match mzml_stem(p) {
            Some(stem) => list.push(Job {
                input: p.display().to_string(),
                mzml: Ok(p.clone()),
                to: a.out.join(format!("{stem}.mzpeak")),
            }),
            None => others.push(p.clone()),
        }
    }
    if others.is_empty() {
        return Ok((list, 0, String::new()));
    }
    let (more, code, said) = converted(a, &others, work, dry)?;
    list.extend(more);
    Ok((list, code, said))
}

/// Two inputs of one name, or an archive that is there already without `--force`.
fn refused(a: &Args, list: &[Job]) -> Option<Outcome> {
    let mut seen = std::collections::BTreeMap::new();
    for j in list {
        let key = j.to.to_string_lossy().to_lowercase();
        if let Some(first) = seen.insert(key, &j.input) {
            let what = format!("{} and {first} would both be {}", j.input, j.to.display());
            return Some(
                Outcome::fail(&what)
                    .with_hint("give them one at a time, each with its own --out folder"),
            );
        }
    }
    let there: Vec<&Path> = list.iter().map(|j| &*j.to).filter(|p| p.exists()).collect();
    let first = there.first().filter(|_| !a.force)?;
    let e = Error::new("err.pack.exists")
        .with("path", first.display())
        .with("count", there.len());
    Some(Outcome::fail_error(&e))
}

/// The mzML `from` as the archive `to`, made in `work` so that a failed run leaves nothing half written.
fn archive(from: &Path, to: &Path, work: &Path) -> Result<(Summary, String)> {
    let read = |e| Error::io("err.cli.file", e).with("path", from.display());
    let wrote = |e| crate::emit::output_error(to, e);
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    let mut src = File::open(from).map_err(read)?;
    let mut name = name.into_owned();
    if name.to_ascii_lowercase().ends_with(".gz") {
        name.truncate(name.len() - 3);
        src = unzipped(src, &work.join("unzipped.mzML"))?;
    }
    let size = src.metadata().map_err(read)?.len();
    let part = work.join("archive.part");
    let _held = mzlab_core::partial::track(&part);
    let mut out = BufWriter::with_capacity(1 << 20, File::create(&part).map_err(wrote)?);
    let sum = mzpeak_write::write(&mut src, size, &name, &mut out, &mut |_| {})?;
    out.flush().map_err(wrote)?;
    drop(out);
    let (_, sha) = crate::flow_set::digest_known(&part, None)?;
    std::fs::rename(&part, to).map_err(wrote)?;
    Ok((sum, sha))
}

/// The gzip `src` unpacked in the file `to`, every member, as the readers do.
fn unzipped(src: File, to: &Path) -> Result<File> {
    let bad = |e| Error::io("err.file.zlib", e);
    let most = mzlab_core::gunzip::most(src.metadata().map_err(bad)?.len());
    let members = mzlab_core::gunzip::Members::new(std::io::BufReader::new(src));
    let mut out = File::create(to).map_err(|e| crate::emit::output_error(to, e))?;
    let n = std::io::copy(&mut std::io::Read::take(members, most + 1), &mut out).map_err(bad)?;
    if n > most {
        return Err(Error::new("err.file.gzHuge").with("gb", most / 1_000_000_000));
    }
    File::open(to).map_err(bad)
}

/// What became of a job: planned, written, or the cause of its failure.
enum Done {
    Planned,
    Written(Summary, String),
    Failed(String),
}

fn document(a: &Args, items: &[(Job, Done)]) -> String {
    let mut o = Out::default();
    o.raw("{\"schema\":\"mzpeak-write/1\",\"dry_run\":")
        .raw(if a.dry { "true" } else { "false" })
        .raw(",\"version\":")
        .str(VERSION)
        .raw(",\"out\":")
        .str(&a.out.display().to_string())
        .raw(",\"items\":[");
    for (i, (j, d)) in items.iter().enumerate() {
        o.raw(if i > 0 {
            ",\n{\"input\":"
        } else {
            "\n{\"input\":"
        })
        .str(&j.input);
        if let Done::Failed(cause) = d {
            let key = cause.split(' ').next().unwrap_or_default();
            o.raw(",\"error\":").str(key).raw(",\"cause\":").str(cause);
        } else {
            o.raw(",\"output\":").str(&j.to.display().to_string());
        }
        if let Done::Written(s, sha) = d {
            o.raw(",\"sha256\":").str(sha);
            let counts = [
                ("bytes", s.bytes),
                ("spectra", s.spectra),
                ("wavelength_spectra", s.wavelength_spectra),
                ("chromatograms", s.chromatograms),
                ("points", s.points),
            ];
            for (k, n) in counts {
                o.raw(",").str(k).raw(":").int(n as i64);
            }
        }
        o.raw("}");
    }
    o.raw("\n]}\n");
    o.0
}

/// The cause of a failure that belongs to the folder of the output (no room, no permission), not to the input: exit 6, as in `file convert`.
fn unwritten(d: &Done) -> Option<&str> {
    const KEYS: [&str; 4] = [
        "err.cli.out",
        "err.run.output",
        "err.file.mzmlWrite",
        "err.file.mzpeakWrite",
    ];
    match d {
        Done::Failed(cause) => cause
            .split_whitespace()
            .next()
            .is_some_and(|k| KEYS.contains(&k))
            .then_some(cause),
        _ => None,
    }
}

/// The answer: the archives on stdout, the failures on stderr, the exit code.
fn answer(a: &Args, items: &[(Job, Done)], code: u8, mut said: String) -> Outcome {
    let mut lines = String::new();
    let mut failed = 0;
    for (j, d) in items {
        match d {
            Done::Failed(cause) => {
                failed += 1;
                said += &format!("error: {}: {}\n", j.input, crate::error_text::human(cause));
            }
            _ => lines += &format!("{}\n", j.to.display()),
        }
    }
    let total = items.len();
    let done = total - failed;
    let verb = if a.dry { "would be written" } else { "written" };
    said += &format!("done: {done} mzPeak {verb} to {}\n", a.out.display());
    let stdout = if a.json { document(a, items) } else { lines };
    let mut o = Outcome::ok(stdout.into_bytes());
    if failed > 0 {
        let message = format!("{failed} of {total} failed ({done} {verb})");
        let hint = "the lines above say why for each file; the others are written";
        o.code = crate::exit::DATA;
        o.error = Some(crate::convert_report::failure(
            &[failed, total, done, 0],
            message,
            hint,
        ));
        if let Some(cause) = items.iter().find_map(|(_, d)| unwritten(d)) {
            let e = Error::new("err.cli.out")
                .with("path", a.out.display())
                .with("detail", crate::error_text::human(cause));
            let whole = Outcome::fail_error(&e);
            (o.code, o.error) = (whole.code, whole.error);
        }
    } else if code == crate::exit::INTEGRITY {
        o.code = code;
    }
    o.stderr = said;
    o
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let a = match parse_args(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e).with_hint("mzlab-cli file mzpeak --help"),
    };
    let work = a.out.join(format!(".mzpeak-{}", std::process::id()));
    // the names first, so that nothing is converted for an archive that cannot be written
    let (plan, _, said) = match jobs(&a, &work, true) {
        Ok(p) => p,
        Err(o) => return o,
    };
    if let Some(o) = refused(&a, &plan) {
        return o;
    }
    if a.dry {
        let as_planned = |j: Job| match j.mzml.clone() {
            Ok(_) => (j, Done::Planned),
            Err(cause) => (j, Done::Failed(cause)),
        };
        let items: Vec<_> = plan.into_iter().map(as_planned).collect();
        return answer(&a, &items, 0, said);
    }
    if let Err(e) = std::fs::create_dir_all(&work) {
        return Outcome::fail_error(&crate::emit::output_error(&a.out, e));
    }
    let work = Work(work);
    let (list, code, said) = match jobs(&a, &work.0, false) {
        Ok(p) => p,
        Err(o) => return o,
    };
    let total = list.len();
    let mut items = Vec::new();
    for (k, j) in list.into_iter().enumerate() {
        let made = j.mzml.clone().and_then(|from| {
            let r = archive(&from, &j.to, &work.0).map_err(|e| e.to_string());
            // the mzML of a vendor file is as large as the run: gone as soon as it is used
            if from.starts_with(&work.0) {
                let _ = std::fs::remove_file(from);
            }
            r
        });
        let how = made.as_ref().map_or("failed", |_| "written");
        crate::said::say(&format!("[{}/{total}] {} ... {how}", k + 1, j.input));
        let done = made.map_or_else(Done::Failed, |(s, sha)| Done::Written(s, sha));
        items.push((j, done));
    }
    answer(&a, &items, code, said)
}
