//! `mzlab-cli raw mdf FILE... --md LO-HI [--mz LO,HI] [--ms-level N] [--polarity +|-]` (`raw-mdf/1`, `docs/agenti/for-agents.md`): the mass-defect-filtered
//! chromatogram of each file. The row of each file is the `/api/mdf` route the app and the site answer (`mzlab_core::rawxic_mdf`), so its bytes are the
//! route's; this file reads the flags, opens each sample and adds the `provenance`.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::Out;
use mzlab_core::routes::Query;

use crate::extract::{self, jstr, Parsed};
use crate::raw_cmd::{
    choice, error_entry, missing, partial_warnings, prov_file, provenance, whole_run,
};
use crate::raw_plan::plan_of;
use crate::raw_xic_ask::enc;
use crate::raw_xic_cmd::entry_json;
use crate::Outcome;

pub const MDF_HELP: &str = "mzlab-cli raw mdf: the mass-defect-filtered chromatogram of these files. JSON (raw-mdf/1).
  The mass defect of a peak is its m/z minus the integer below it (250.95 has 0.95). One row per file: the retention times and the summed intensity of the
  peaks whose defect is in --md and whose m/z is in --mz, in every scan of the level. A range that holds no peak gives a row of zeros, never a hidden file.

usage: mzlab-cli raw mdf FILE... --md LO-HI [--mz LO,HI] [--ms-level N] [--polarity +|-] [--sample ID] [--dry-run] [--out PATH]

  --md        defect window, both numbers from 0 to under 1, LO not above HI (0.90-0.99 keeps the PFAS-like defects)
  --mz        m/z range, default 0,3000
  --ms-level  level of the scans, default 1
exit 0 answered, 1 a file could not be read (its entry has `error`), 2 usage, 4 a file is missing, 5 unknown sample, 6 --out not writable";

struct MdfAsk {
    files: Vec<PathBuf>,
    query: String,
    pol: Option<i8>,
}

fn ask_of(p: &Parsed) -> std::result::Result<MdfAsk, Error> {
    if p.pos.is_empty() {
        return Err(Error::new("err.cli.rawmdf.needsFile"));
    }
    let md = p
        .get("--md")
        .ok_or_else(|| Error::new("err.cli.rawmdf.needsMd"))?;
    let mut query = format!("md={}", enc(md));
    if let Some(r) = p.get("--mz") {
        let (a, b) = r.split_once(',').unwrap_or((r, ""));
        query += &format!("&mz0={}&mz1={}", enc(a), enc(b));
    }
    if let Some(v) = p.get("--ms-level") {
        query += &format!("&ms_level={}", enc(v));
    }
    let pol = match p.get("--polarity") {
        None => None,
        Some("+") => Some(1),
        Some("-") => Some(-1),
        Some(v) => return Err(Error::new("err.cli.rawmdf.polarity").with("value", v)),
    };
    Ok(MdfAsk {
        files: p.pos.iter().map(PathBuf::from).collect(),
        query,
        pol,
    })
}

/// `provenance.params`: the question as the route reads it, with the polarity and sample named.
fn params_json(p: &Parsed, a: &MdfAsk) -> String {
    let mut o = Out::default();
    o.raw("{\"query\":")
        .raw(&jstr(&a.query))
        .raw(",\"polarity\":")
        .raw(
            &a.pol
                .map_or("null".into(), |p| jstr(if p > 0 { "+" } else { "-" })),
        )
        .raw(",\"sample\":")
        .raw(&p.get("--sample").map_or("null".into(), jstr))
        .raw("}");
    o.0
}

/// What one file answered: its entry, its row (with `file` and `sample`), provenance and choices.
struct Answer {
    entry: String,
    row: String,
    prov: String,
    warnings: Vec<String>,
    choices: Vec<String>,
    note: String,
}

fn one(f: &Path, sample: Option<u32>, a: &MdfAsk) -> Result<Answer> {
    extract::with_tmp("raw", |tmp| {
        let seen = crate::partial_read::count();
        let mut s = extract::open_sample(f, sample, tmp)?;
        s.routes.pol = a.pol;
        let text = s
            .routes
            .mdf_route(&Query::parse(&a.query))?
            .ok_or_else(|| crate::error_text::answer_error("/api/mdf"))?;
        let sha = s
            .routes
            .idx
            .source
            .get("sha256")
            .and_then(|v| v.str())
            .unwrap_or("")
            .to_string();
        let size = std::fs::metadata(f)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| m.len());
        let sid = s.sample.map_or("null".into(), |i| i.to_string());
        let sname = s
            .listing
            .iter()
            .find(|l| Some(l.0) == s.sample)
            .map_or(s.name.clone(), |l| l.1.clone());
        let entry = entry_json(
            &s.name,
            &s.container,
            &sha,
            size,
            &sid,
            &sname,
            "\"filter\":\"mass defect\"",
        );
        let mut choices = Vec::new();
        if sample.is_none() && s.sample.is_some() {
            choices.push(choice(
                "sample",
                &sid,
                "the first sample of the file (--sample picks another)",
            ));
        }
        let mut warnings = Vec::new();
        partial_warnings(seen, &s.name, s.sample, &mut warnings);
        Ok(Answer {
            entry,
            row: format!(
                "{{\"file\":{},\"sample\":{sid},{}",
                jstr(&s.name),
                &text[1..]
            ),
            prov: prov_file(&s.name, &sha, size, s.sample),
            warnings,
            choices,
            note: s.note,
        })
    })
}

/// The answers of every file, in order: `Err` is the outcome that ends the whole run (a bad sample selector); a file that cannot be read keeps its
/// `error` entry and sets `bad`.
struct Run {
    entries: Vec<String>,
    rows: Vec<String>,
    provs: Vec<String>,
    warnings: Vec<String>,
    choices: Vec<String>,
    notes: String,
    bad: bool,
}

fn run_files(p: &Parsed, a: &MdfAsk) -> std::result::Result<Run, Outcome> {
    let mut r = Run {
        entries: Vec::new(),
        rows: Vec::new(),
        provs: Vec::new(),
        warnings: Vec::new(),
        choices: Vec::new(),
        notes: String::new(),
        bad: false,
    };
    for f in &a.files {
        let sample = p.sample(f).map_err(|m| Outcome::fail(&m))?;
        match one(f, sample, a) {
            Ok(x) => {
                r.entries.push(x.entry);
                r.rows.push(x.row);
                r.provs.push(x.prov);
                r.warnings.extend(x.warnings);
                r.choices.extend(x.choices);
                r.notes += &x.note;
            }
            Err(e) if whole_run(&e) => return Err(crate::sample_select::fail(&e)),
            Err(e) => {
                r.bad = true;
                r.entries.push(error_entry(f, &e, "raw mdf"));
            }
        }
    }
    Ok(r)
}

pub fn mdf_run(args: Vec<String>) -> Outcome {
    let command: Vec<String> = ["mzlab-cli", "raw", "mdf"]
        .iter()
        .map(|s| s.to_string())
        .chain(args.iter().cloned())
        .collect();
    let valued = [
        "--md",
        "--mz",
        "--ms-level",
        "--polarity",
        "--sample",
        "--out",
    ];
    let p = match extract::parse(args, &valued, &["--dry-run"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{MDF_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let a = match ask_of(&p) {
        Ok(a) => a,
        Err(e) => return Outcome::fail_error(&e),
    };
    // the route reads the same text, so a window the site would refuse is refused here before any file is opened
    if let Err(e) = mzlab_core::rawxic_mdf::check(&Query::parse(&a.query)) {
        return Outcome::fail_error(&e);
    }
    if let Some(e) = missing(&a.files) {
        return crate::sample_select::fail(&e);
    }
    let params = params_json(&p, &a);
    if p.flag("--dry-run") {
        return plan_of(&p, &a.files, "raw mdf", &params);
    }
    let r = match run_files(&p, &a) {
        Ok(r) => r,
        Err(o) => return o,
    };
    let text = format!(
        "{{\"schema\":\"raw-mdf/1\",\"query\":{params},\"files\":[{}],\"summary\":{{\"n_files\":{}}},\"rows\":[{}],\"warnings\":[{}],{}}}\n",
        r.entries.join(","),
        a.files.len(),
        r.rows.join(","),
        r.warnings.join(","),
        provenance(&command, &r.provs, &params, &r.choices)
    );
    let mut o = crate::emit(text, &p.out());
    if o.code == 0 {
        o.stderr = r.notes;
        if r.bad {
            o.code = crate::exit::DATA;
        }
    }
    o
}

#[cfg(test)]
#[path = "raw_mdf_cmd_tests.rs"]
pub(crate) mod tests;
