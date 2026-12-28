//! `mzlab-cli mol parent-ms2 FILE [--scan N] [--sample ID] [--card CARD] [--out PATH] [--json]`: the reference MS2 of a parent card read from its
//! mzML or vendor file (`parentms2/1`): the scan must be in the file (`err.parent.scan`, exit 5), the SHA-256 of the file is compared with the card's,
//! the peaks are listed. The bytes of `mzlab_core::parentms2::check` (mzML) and `parentms2_set::check_set` (`.raw`, `.wiff`, `.D`), which the engine
//! `.wasm` (`parent_ms2`, `parent_ms2_native`: the Flow parent card) and the app call too.

use std::path::PathBuf;

use mzlab_core::error::Error;
use mzlab_core::json::{self, Value};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli mol parent-ms2: check the reference MS2 of a parent card (parentms2/1).

usage: mzlab-cli mol parent-ms2 FILE [--scan N] [--sample ID] [--card CARD] [--out PATH] [--json]

  FILE           the reference spectrum: an mzML (read once in blocks, any size) or a vendor file: a Thermo .raw, a SCIEX .wiff (its .wiff.scan
                 beside it), an Agilent .D folder; its SHA-256 and the spectrum of the scan. The SHA-256 is that of the .wiff (not the .wiff.scan),
                 the .raw, the AcqData/MSScan.bin of a .D, as mol parent --ms2 keeps it; source.hashed names it
  --scan N       the scan number, as spectrum get --scan reads it (the scan=N of the id, else the position + 1); default: the card's
  --sample ID    the sample of a vendor file with several (.wiff); default the card's ms2.sample, else the first (source.sample says which,
                 a note on standard error)
  --card CARD    a parent/1 card (mol parent --ms2 FILE --scan N [--sample ID] --json): its scan and sample, and its SHA-256 compared with
                 the file's (same_file); --scan and --sample given here win
  --out PATH     write there instead of the standard output
  --json         parentms2/1 (without it: a short text; warnings go to standard error)

Warnings (never a refusal): level (the scan is MS1), empty (no peaks), sha256 (the file is not the one the card names).
Exit codes: 1 the file is not a readable mzML or vendor file; 2 bad option or card; 4 missing file or card; 5 the file has no such scan (err.parent.scan) or sample (err.sample.unknown); 6 --out.";

#[derive(Default)]
struct Args {
    file: Option<String>,
    scan: Option<i64>,
    sample: Option<u32>,
    card: Option<String>,
    out: Option<PathBuf>,
    json: bool,
}

fn parse(args: Vec<String>) -> Result<Args, Outcome> {
    let mut r = Args::default();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Err(Outcome::ok(format!("{HELP}\n").into_bytes())),
            "--json" => r.json = true,
            "--out" => {
                r.out = Some(PathBuf::from(
                    it.next()
                        .ok_or_else(|| Outcome::fail("--out needs a path"))?,
                ))
            }
            "--card" => {
                r.card = Some(
                    it.next()
                        .ok_or_else(|| Outcome::fail("--card needs a parent/1 file"))?,
                )
            }
            "--scan" => match it.next().map(|s| s.parse::<i64>()) {
                Some(Ok(n)) if n >= 0 => r.scan = Some(n),
                _ => return Err(Outcome::fail("--scan needs a whole number, 0 or more")),
            },
            "--sample" => match it.next().map(|s| s.parse::<u32>()) {
                Some(Ok(n)) => r.sample = Some(n),
                _ => {
                    return Err(Outcome::fail(
                        "--sample needs a sample id (sample list FILE)",
                    ))
                }
            },
            o if o.starts_with("--") => return Err(Outcome::fail(&format!("unknown option {o}"))),
            _ if r.file.is_none() => r.file = Some(a),
            _ => return Err(Outcome::fail("mol parent-ms2 takes one FILE")),
        }
    }
    Ok(r)
}

/// The `ms2` of a card: scan, SHA-256 and sample.
struct CardMs2 {
    scan: Option<i64>,
    sha: Option<String>,
    sample: Option<u32>,
}

/// The scan, SHA-256 and sample of the `ms2` of a card.
fn card_of(path: &str) -> Result<CardMs2, Outcome> {
    let bytes = std::fs::read(path)
        .map_err(|_| Outcome::fail_error(&Error::new("err.cli.file").with("path", path)))?;
    let bad = || Outcome::fail(&format!("{path} is not a parent/1 card with an ms2"));
    let v = json::parse(&bytes).map_err(|_| bad())?;
    let m = v.get("ms2").filter(|m| !m.is_null()).ok_or_else(bad)?;
    let sample = match m.get("sample").filter(|s| !s.is_null()) {
        None => None,
        Some(s) => Some(
            s.f64()
                .filter(|x| x.fract() == 0.0 && *x >= 0.0 && *x <= f64::from(u32::MAX))
                .ok_or_else(bad)? as u32,
        ),
    };
    Ok(CardMs2 {
        scan: m.get("scan").and_then(Value::f64).map(|x| x as i64),
        sha: m.get("sha256").and_then(Value::str).map(str::to_string),
        sample,
    })
}

pub fn run(args: Vec<String>) -> Outcome {
    let a = match parse(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let Some(file) = a.file.as_deref() else {
        return Outcome::fail("mol parent-ms2 needs the FILE of the reference MS2");
    };
    let card = match a.card.as_deref().map(card_of).transpose() {
        Ok(c) => c.unwrap_or(CardMs2 {
            scan: None,
            sha: None,
            sample: None,
        }),
        Err(o) => return o,
    };
    let card_sha = card.sha;
    let Some(scan) = a.scan.or(card.scan) else {
        return Outcome::fail("mol parent-ms2 needs --scan N (or a --card that names one)");
    };
    let path = std::path::Path::new(file);
    let name = path
        .file_name()
        .map_or(file.to_string(), |n| n.to_string_lossy().into_owned());
    let mzml = crate::extract::is_mzml(path);
    if mzml && a.sample.is_some() {
        return Outcome::fail("--sample is for a vendor file with several samples, not an mzML");
    }
    // the card's sample is used for a vendor file; an mzML holds one sample, so it is set aside with a note
    let mut note = String::new();
    let sample = match (a.sample, card.sample) {
        (Some(s), _) => Some(s),
        (None, Some(s)) if mzml => {
            note = format!(
                "note: the card names sample {s}; {name} is an mzML of one sample, read as it is\n"
            );
            None
        }
        (None, s) => s,
    };
    let answer = if mzml {
        let Ok(f) = std::fs::File::open(file) else {
            return Outcome::fail_error(&Error::new("err.cli.file").with("path", file));
        };
        mzlab_core::parentms2::check(std::io::BufReader::new(f), &name, scan, card_sha.as_deref())
    } else {
        vendor(path, &name, sample, scan, card_sha.as_deref())
    };
    match answer {
        Ok(doc) => {
            let mut o = crate::emit(
                if a.json {
                    format!("{doc}\n")
                } else {
                    text(&doc)
                },
                &a.out,
            );
            if o.code == 0 {
                o.stderr += &note;
                o.stderr += &warnings(&doc);
                if sample.is_none() {
                    o.stderr += &several(&doc);
                }
            }
            o
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

/// `parentms2/1` of a vendor file (`.raw`, `.wiff`, `.D`), opened as `spectrum get` opens it.
fn vendor(
    path: &std::path::Path,
    name: &str,
    sample: Option<u32>,
    scan: i64,
    card_sha: Option<&str>,
) -> mzlab_core::Result<String> {
    if !path.exists() {
        return Err(Error::new("err.cli.file").with("path", path.display()));
    }
    let fs = crate::flow_set::file_set(path)?;
    let mut open = |fs, id: Option<u32>| {
        crate::lock_mass_opt::open_sample(fs, &mzlab_core::readers::Limits::desktop(), id)
    };
    mzlab_core::parentms2_set::check_set(fs, &mut open, name, sample, scan, card_sha)
}

/// The note of a vendor file with several samples read without --sample (as `spectrum get`).
fn several(doc: &str) -> String {
    let Ok(v) = json::parse(doc.as_bytes()) else {
        return String::new();
    };
    let s = v.get("source");
    let n = |k: &str| s.and_then(|s| s.get(k)).and_then(Value::f64).unwrap_or(0.0);
    if n("samples") < 2.0 {
        return String::new();
    }
    format!(
        "note: {} has {} samples: this is sample {}; --sample ID for another\n",
        v.get("file").and_then(Value::str).unwrap_or(""),
        n("samples"),
        n("sample")
    )
}

/// One `warning: key = value` line per warning, for standard error.
fn warnings(doc: &str) -> String {
    let Ok(v) = json::parse(doc.as_bytes()) else {
        return String::new();
    };
    v.get("warnings")
        .map_or(&[][..], Value::arr)
        .iter()
        .map(|w| {
            let f = |k: &str| w.get(k).and_then(Value::str).unwrap_or("");
            format!("warning: {} = {}\n", f("key"), f("value"))
        })
        .collect()
}

/// The document as a few lines: file, scan, level, precursor and the most intense peaks.
fn text(doc: &str) -> String {
    let Ok(v) = json::parse(doc.as_bytes()) else {
        return String::new();
    };
    let s = v.get("spectrum");
    let n = |k: &str| {
        s.and_then(|s| s.get(k))
            .and_then(Value::f64)
            .map_or("-".to_string(), |x| format!("{x}"))
    };
    let mut t = format!(
        "{} scan {} MS{} rt {} min precursor {} peaks {}\nsha256 {}\n",
        v.get("file").and_then(Value::str).unwrap_or(""),
        v.get("scan").and_then(Value::f64).unwrap_or(0.0),
        n("ms_level"),
        n("rt_min"),
        n("precursor_mz"),
        n("peaks"),
        v.get("sha256").and_then(Value::str).unwrap_or("")
    );
    for p in s.and_then(|s| s.get("top")).map_or(&[][..], Value::arr) {
        let x = |i: usize| p.at(i).and_then(Value::f64).unwrap_or(0.0);
        t += &format!("{} {}\n", x(0), x(1));
    }
    t
}

#[cfg(test)]
#[path = "mol_parent_ms2_cmd_tests.rs"]
mod tests;
