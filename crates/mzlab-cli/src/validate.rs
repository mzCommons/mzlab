//! `mzlab-cli file validate FILE...`: is this mzML valid? Structure, PSI-MS vocabulary and, for `indexedmzML`, offsets and SHA-1 (`mzlab_core::mzml_validate`).
//! One line per finding on the standard output; the summary of each file on the standard error. Exit 0: no error in any file; 1: errors; 2: usage; 4: a
//! file that cannot be read.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::gunzip::{self, Members};
use mzlab_core::mzml_validate::{json_files, validate_with_event_limit, Problem, Report};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli file validate: is the mzML valid (structure, PSI-MS vocabulary, index and SHA-1)?

usage: mzlab-cli file validate FILE.mzML... [--json] [--help]

  FILE...   one or more mzML (plain or indexedmzML, optionally compressed as .mzML.gz)
  --json    one document on the standard output: {\"schema\":\"mzml-validation/1\",\"files\":[{file, valid, indexed, spectra, chromatograms, problems: [{severity, path, code, message}]}]}

Without --json each finding is a line `error|warning PATH MESSAGE` (PATH is the XML path, MESSAGE starts with the code of the check); with
several files each line starts with `FILE: `. The summary of every file goes to the standard error. Exit code: 0 no error in any file,
1 at least one error (the document stays on the standard output), 2 usage, 4 a file that cannot be read (one error/1 under --json). Warnings (obsolete terms, a value without its unit) never change the code;
the first 1000 are listed and the rest counted (`unlisted_warnings` under --json). A file with 1000 errors is not read further.";

struct Args {
    files: Vec<PathBuf>,
    json: bool,
}

fn parse(args: impl Iterator<Item = String>) -> Result<Option<Args>, String> {
    let mut a = Args {
        files: Vec::new(),
        json: false,
    };
    for x in args {
        match x.as_str() {
            "--help" | "-h" => return Ok(None),
            "--json" => a.json = true,
            o if o.starts_with("--") => return Err(format!("unknown option {o}")),
            _ => a.files.push(PathBuf::from(x)),
        }
    }
    if a.files.is_empty() {
        return Err("validate needs at least one file".into());
    }
    Ok(Some(a))
}

fn line(file: Option<&str>, p: &Problem) -> String {
    let path = if p.path.is_empty() { "-" } else { &p.path };
    let prefix = file.map(|f| format!("{f}: ")).unwrap_or_default();
    format!(
        "{prefix}{} {path} {}: {}\n",
        p.severity.as_str(),
        p.code,
        p.message
    )
}

fn summary(file: &str, r: &Report) -> String {
    let verdict = if r.is_valid() { "valid" } else { "INVALID" };
    let kind = if r.indexed { "indexed" } else { "plain" };
    format!(
        "{file}: {verdict} ({kind}, {} spectra, {} chromatograms, {} errors, {} warnings)\n",
        r.spectra,
        r.chromatograms,
        r.errors(),
        r.warnings()
    )
}

// The XML parser turns read failures into findings. Keep decoder failures separate
// so a bad gzip is reported as unreadable even when the XML itself was complete.
struct CheckedGzip<R> {
    inner: R,
    failure: Option<String>,
}

impl<R: Read> Read for CheckedGzip<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf).inspect_err(|e| {
            if e.kind() != io::ErrorKind::Interrupted {
                self.failure = Some(e.to_string());
            }
        })
    }
}

fn read_file(path: &Path, file: File, event_limit: usize) -> Result<Report, String> {
    if !path
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".mzml.gz")
    {
        return validate_with_event_limit(file, event_limit).map_err(|e| e.to_string());
    }
    let cap = gunzip::most(file.metadata().map_err(|e| e.to_string())?.len());
    let mut stream = CheckedGzip {
        inner: Members::new(BufReader::new(file)).take(cap.saturating_add(1)),
        failure: None,
    };
    let report = validate_with_event_limit(&mut stream, event_limit);
    if let Some(error) = stream.failure {
        return Err(error);
    }
    // Validation can stop early. Still check every member and its trailer.
    io::copy(&mut stream.inner, &mut io::sink()).map_err(|e| e.to_string())?;
    if stream.inner.limit() == 0 {
        return Err(gunzip::huge(cap).to_string());
    }
    report.map_err(|e| e.to_string())
}

pub fn run(args: impl Iterator<Item = String>) -> Outcome {
    // Per XML event, independent of the expansion limit for the entire file.
    run_with_limit(args, 64 << 20)
}

pub(super) fn run_with_limit(args: impl Iterator<Item = String>, event_limit: usize) -> Outcome {
    let a = match parse(args) {
        Ok(Some(a)) => a,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let (mut text, mut err) = (String::new(), String::new());
    let (mut done, mut bad) = (Vec::new(), false);
    let mut unreadable: Option<String> = None;
    for f in &a.files {
        let name = f.file_name().map_or(f.display().to_string(), |n| {
            n.to_string_lossy().into_owned()
        });
        let read = (if f.is_dir() {
            Err("a folder, not a file".to_string())
        } else {
            File::open(f).map_err(|e| e.to_string())
        })
        .and_then(|h| read_file(f, h, event_limit));
        let r = match read {
            Ok(r) => r,
            Err(cause) => {
                err += &format!("{name}: cannot be read: {cause}\n");
                unreadable.get_or_insert_with(|| f.display().to_string());
                continue;
            }
        };
        bad |= !r.is_valid();
        let prefix = (a.files.len() > 1).then_some(name.as_str());
        text += &r
            .problems
            .iter()
            .map(|p| line(prefix, p))
            .collect::<String>();
        err += &summary(&name, &r);
        done.push((name, r));
    }
    let stdout = if a.json { json_files(&done) } else { text };
    if let Some(path) = unreadable {
        // the files that could be read still ride along: under --json they become the `report` of the error/1
        let mut o = Outcome::fail_error(&Error::new("err.cli.file").with("path", path))
            .with_hint("check the path; validate reads mzML files, not folders");
        o.stderr += &err;
        o.stdout = stdout.into_bytes();
        return o;
    }
    Outcome {
        code: u8::from(bad),
        stdout: stdout.into_bytes(),
        stderr: err,
        error: None,
    }
}
