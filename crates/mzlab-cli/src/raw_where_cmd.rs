//! `mzlab-cli raw where FILE... --mz X [--ppm N | --tol DA]` (`raw-where/1`, `docs/agenti/raw-ms2.md`): where is this m/z in each file: the apex of its MS1
//! trace, the scans above the noise and the MS2 scans fragmenting it. The row of each file is the `/api/rawms2?op=where` route the app and the site answer
//! (`mzlab_core::rawms2`), so its bytes are the route's; this file reads the flags, opens each sample and adds the `provenance`. A mass found nowhere is
//! exit 0 with `summary.found_anywhere` false (the verdict is data, as in `raw xic`; exit 2 is a usage error in every command).

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Out};
use mzlab_core::rawms2::Ask;
use mzlab_core::routes::Query;

use crate::extract::{self, jstr, Parsed};
use crate::raw_cmd::{
    choice, error_entry, missing, partial_warnings, prov_file, provenance, whole_run,
};
use crate::raw_plan::plan_of;
use crate::raw_xic_ask::enc;
use crate::raw_xic_cmd::entry_json;
use crate::Outcome;

pub const WHERE_HELP: &str = "mzlab-cli raw where: where is this m/z in these files. JSON (raw-where/1).
  One row per file: the apex of the MS1 trace of the mass (rt, intensity), the scans above the noise, the MS2 scans whose precursor is within the
  tolerance (count, first rt, the one nearest to the apex with its precursor). A file without signal keeps its row with found false, never hidden.
  noise: the median of the non-zero points of the trace at or under half of its top (the top itself for a flat line); signal = above 3 x noise.

usage: mzlab-cli raw where FILE... --mz X [--ppm N | --tol DA] [--polarity +|-] [--sample ID] [--dry-run] [--out PATH]

  --ppm, --tol  window around the mass; default 5 ppm when the analyzer of the MS1 scans is high resolution (Orbitrap, FT, TOF), else 0.5 Da (`tolerance.source`)
exit 0 answered (found nowhere is `summary.found_anywhere` false), 1 a file could not be read (its entry has `error`), 2 usage, 4 a file is missing,
5 unknown sample, 6 --out not writable";

struct WhereAsk {
    files: Vec<PathBuf>,
    ask: Ask,
    pol: Option<i8>,
}

fn ask_of(p: &Parsed) -> std::result::Result<WhereAsk, Error> {
    if p.pos.is_empty() {
        return Err(Error::new("err.cli.rawwhere.needsFile"));
    }
    let mz = p
        .get("--mz")
        .ok_or_else(|| Error::new("err.cli.rawwhere.needsMz"))?;
    let mut query = format!("op=where&mz={}", enc(mz));
    for (flag, key) in [("--tol", "tol"), ("--ppm", "ppm")] {
        if let Some(v) = p.get(flag) {
            query += &format!("&{key}={}", enc(v));
        }
    }
    let pol = match p.get("--polarity") {
        None => None,
        Some("+") => Some(1),
        Some("-") => Some(-1),
        Some(v) => return Err(Error::new("err.cli.rawwhere.polarity").with("value", v)),
    };
    // the route reads the same text, so a value the site would refuse is refused here before any file is opened
    let ask = Ask::of(&Query::parse(&query))?;
    Ok(WhereAsk {
        files: p.pos.iter().map(PathBuf::from).collect(),
        ask,
        pol,
    })
}

/// `provenance.params`: the question with the polarity and sample named (the tolerance chosen from the data is in each file's entry).
fn params_json(p: &Parsed, a: &WhereAsk) -> String {
    let mut o = Out::default();
    o.raw("{\"mz\":").opt(a.ask.mz).raw(",\"tolerance\":");
    match a.ask.tol {
        Some(mzlab_core::rawms2::Tol::Da(d)) => {
            o.raw("{\"value\":").num(d).raw(",\"unit\":\"Da\"}")
        }
        Some(mzlab_core::rawms2::Tol::Ppm(d)) => {
            o.raw("{\"value\":").num(d).raw(",\"unit\":\"ppm\"}")
        }
        None => o.raw("null"),
    };
    o.raw(",\"polarity\":").raw(
        &a.pol
            .map_or("null".into(), |p| jstr(if p > 0 { "+" } else { "-" })),
    );
    o.raw(",\"sample\":")
        .raw(&p.get("--sample").map_or("null".into(), jstr))
        .raw("}");
    o.0
}

/// What one file answered: its entry, its row (with `file` and `sample`), whether the mass was found, provenance and choices.
struct Answer {
    entry: String,
    row: String,
    found: bool,
    prov: String,
    warnings: Vec<String>,
    choices: Vec<String>,
    note: String,
}

fn one(f: &Path, sample: Option<u32>, a: &WhereAsk) -> Result<Answer> {
    extract::with_tmp("raw", |tmp| {
        let seen = crate::partial_read::count();
        let mut s = extract::open_sample(f, sample, tmp)?;
        s.routes.pol = a.pol;
        let out = s.routes.raw_ms2(&a.ask)?;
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
            &out.members,
        );
        let row = out.rows.first().map_or("{}", String::as_str);
        let found = row.contains("\"found\":true");
        let mut choices = Vec::new();
        if sample.is_none() && s.sample.is_some() {
            choices.push(choice(
                "sample",
                &sid,
                "the first sample of the file (--sample picks another)",
            ));
        }
        let part = |k: &str| {
            parse(format!("{{{}}}", out.members).as_bytes())
                .ok()
                .and_then(|v| {
                    v.get(k).map(|t| {
                        let mut o = Out::default();
                        mzlab_core::json::write_value(&mut o, t);
                        o.0
                    })
                })
                .unwrap_or_else(|| "null".into())
        };
        choices.push(choice(
            &format!("tolerance {}", s.name),
            &part("tolerance"),
            "the window around the mass: --ppm or --tol when given, else 5 ppm when the analyzer of the MS1 scans is high resolution (Orbitrap, FT, TOF), else 0.5 Da",
        ));
        choices.push(choice(
            &format!("noise {}", s.name),
            &part("noise"),
            "the signal is above 3 x the median of the non-zero points of the trace at or under half of its top",
        ));
        let mut warnings = Vec::new();
        partial_warnings(seen, &s.name, s.sample, &mut warnings);
        Ok(Answer {
            entry,
            row: format!(
                "{{\"file\":{},\"sample\":{sid},{}",
                jstr(&s.name),
                &row[1..]
            ),
            found,
            prov: prov_file(&s.name, &sha, size, s.sample),
            warnings,
            choices,
            note: s.note,
        })
    })
}

pub fn where_run(args: Vec<String>) -> Outcome {
    let command: Vec<String> = ["mzlab-cli", "raw", "where"]
        .iter()
        .map(|s| s.to_string())
        .chain(args.iter().cloned())
        .collect();
    let valued = ["--mz", "--tol", "--ppm", "--polarity", "--sample", "--out"];
    let p = match extract::parse(args, &valued, &["--dry-run"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{WHERE_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let a = match ask_of(&p) {
        Ok(a) => a,
        Err(e) => return Outcome::fail_error(&e),
    };
    if let Some(e) = missing(&a.files) {
        return crate::sample_select::fail(&e);
    }
    let params = params_json(&p, &a);
    if p.flag("--dry-run") {
        return plan_of(&p, &a.files, "raw where", &params);
    }
    let (mut entries, mut rows, mut provs, mut warnings, mut choices, mut notes) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        String::new(),
    );
    let (mut n_found, mut bad) = (0, false);
    for f in &a.files {
        let sample = match p.sample(f) {
            Ok(s) => s,
            Err(m) => return Outcome::fail(&m),
        };
        match one(f, sample, &a) {
            Ok(r) => {
                n_found += usize::from(r.found);
                entries.push(r.entry);
                rows.push(r.row);
                provs.push(r.prov);
                warnings.extend(r.warnings);
                choices.extend(r.choices);
                notes += &r.note;
            }
            Err(e) if whole_run(&e) => return crate::sample_select::fail(&e),
            Err(e) => {
                bad = true;
                entries.push(error_entry(f, &e, "raw where"));
            }
        }
    }
    let text = format!(
        "{{\"schema\":\"raw-where/1\",\"query\":{params},\"files\":[{}],\"summary\":{{\"n_files\":{},\"n_found\":{n_found},\"found_anywhere\":{}}},\"rows\":[{}],\"warnings\":[{}],{}}}\n",
        entries.join(","),
        a.files.len(),
        n_found > 0,
        rows.join(","),
        warnings.join(","),
        provenance(&command, &provs, &params, &choices)
    );
    let mut o = crate::emit(text, &p.out());
    if o.code == 0 {
        o.stderr = notes;
        if n_found == 0 && !bad {
            o.stderr +=
                "raw where: the mass was found in no file (max below 3 x noise); see the rows\n";
        }
        if bad {
            o.code = crate::exit::DATA;
        }
    }
    o
}

#[cfg(test)]
#[path = "raw_where_cmd_tests.rs"]
pub(crate) mod tests;
