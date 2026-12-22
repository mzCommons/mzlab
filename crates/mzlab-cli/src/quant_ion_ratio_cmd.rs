//! `mzlab-cli quant ion-ratio`: the qualifier / quantifier area ratio of every MRM transition in every file, checked against the median of the standards with the
//! historic band of Commission Decision 2002/657/EC (`mzlab_feat::legacy::lr::mrm`, the function the site's `finder_lr` .wasm and the app call).

use std::fs::File;
use std::path::Path;

use mzlab_core::error::Error;
use mzlab_core::json::{Out, Value};
use mzlab_core::mzmlhead::Mzml;
use mzlab_feat::legacy::lr::{mrm, plan::FileLr};

use crate::Outcome;

pub const HELP: &str = "mzlab-cli quant ion-ratio: the ion-ratio check of MRM files (qualifier area over quantifier area, against the standards).

usage: mzlab-cli quant ion-ratio FILE.mzML... --standards NAME[,NAME...] [--rt-tol MIN] [--json] [--out PATH]

  FILE.mzML...     MRM files (plain mzML with SRM chromatograms); the quantifier is the transition named quant..., else the first by Q1 and Q3
  --standards      the files that are standards, by file name (comma-separated), or by path when two files share a name; the reference ratio is the median of their ratios
  --rt-tol MIN     half-window around the quantifier's time, minutes (default 0.25)
  --json           ion-ratio/1 on stdout: the table of the engine (ratios, ratio_ref, ratio_tol_eu, ratio_tol_40), with the citation
  --out PATH       write the output there instead of the standard output

For each qualifier, `fixed` is the verdict with +-30 % and `eu` the verdict with the historic band of Decision 2002/657/EC for its relative intensity (above 50 % +-20 %, 20-50 % +-25 %,
10-20 % +-30 %, 10 % or less +-50 %). It is not the +-40 % of Regulation (EU) 2021/808 and does not show compliance. `eu40` is a separate verdict with that +-40 % relative deviation from the reference (Annex I, point 1.2.4.1); it alone does not show compliance and is not a general threshold for environmental water. `n/a` means a ratio could not be judged (no peak or no reference). No concentration is computed.
Output: CSV file,type,transition,ratio,reference,tolerance_eu,fixed,eu,eu40 (one row per file and qualifier).
Exit codes: 0 ok; 2 usage; 3 no MRM transition in the files; 4 a file missing; 5 a --standards name is none of the files; 6 --out cannot be written.";

fn usage(msg: &str) -> Outcome {
    Outcome::fail_error(&Error::new("err.cli.usage").with("message", msg))
}

fn base(p: &str) -> String {
    Path::new(p)
        .file_name()
        .map_or_else(|| p.to_string(), |n| n.to_string_lossy().into_owned())
}

/// One CSV row per file and qualifier from the `analyse` JSON; the file-level `ratio_ok` is the verdict of the whole sample, the per-qualifier ones are the verdicts the engine decided (`ratio_ok_each`).
fn csv(doc: &Value) -> String {
    let mut s = String::from("file,type,transition,ratio,reference,tolerance_eu,fixed,eu,eu40\n");
    let (rf, te) = (doc.get("ratio_ref"), doc.get("ratio_tol_eu"));
    for r in doc.get("rows").map_or(&[][..], Value::arr) {
        let (Some(name), Some(ratios)) = (r.get("file").and_then(Value::str), r.get("ratios"))
        else {
            continue;
        };
        for (q, v) in ratios.entries() {
            let q = q.as_str();
            let ratio = v.f64();
            let reference = rf.and_then(|x| x.get(q)).and_then(Value::f64);
            let t = te.and_then(|x| x.get(q)).and_then(Value::f64);
            // the verdicts the engine decided on the unrounded ratio, not recomputed from the rounded numbers of the table
            let each = r.get("ratio_ok_each").and_then(|x| x.get(q));
            let judge = |k: &str| match each.and_then(|x| x.get(k)).and_then(Value::bool) {
                Some(true) => "pass",
                Some(false) => "fail",
                None => "n/a",
            };
            let n = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x}"));
            s += &format!(
                "{},{},{},{},{},{},{},{},{}\n",
                name.replace(',', " "),
                r.get("type").and_then(Value::str).unwrap_or(""),
                q,
                n(ratio),
                n(reference),
                n(t),
                judge("fixed"),
                judge("eu"),
                judge("eu40")
            );
        }
    }
    s
}

/// The name a file is shown and matched by: its file name, or its path when another input has the same file name (two folders), so the rows can be told apart.
fn shown(all: &[String], path: &str) -> String {
    let b = base(path);
    if all.iter().filter(|x| base(x) == b).count() > 1 {
        path.to_string()
    } else {
        b
    }
}

/// A `--standards` name that is the file name of several inputs cannot say which one is the standard: the error asks for the path.
fn same_name(all: &[String], std_names: &[&str]) -> Option<String> {
    let n = std_names
        .iter()
        .find(|n| all.iter().filter(|x| base(x) == **n).count() > 1)?;
    Some(format!(
        "--standards {n} matches more than one file: give the path of the standard (the files have the same name in different folders)"
    ))
}

/// A `--standards` name that is no input file: without this the file would pass for a sample and the check would have no reference.
fn no_such_standard(all: &[String], std_names: &[&str]) -> Option<Outcome> {
    let names: Vec<String> = all.iter().map(|p| shown(all, p)).collect();
    let n = std_names.iter().find(|n| !names.iter().any(|x| x == **n))?;
    let message = format!("--standards {n} is none of the files: {}", names.join(", "));
    let mut o = Outcome::fail_error(&Error::new("err.cli.usage").with("message", message));
    o.code = crate::exit::SELECTOR;
    Some(o)
}

/// Every file read as a standard or a sample, or the answer to give when one cannot be read.
fn read_files(paths: &[String], std_names: &[&str]) -> Result<Vec<mrm::MrmFile>, Outcome> {
    let mut files = Vec::new();
    for path in paths {
        let Ok(f) = File::open(path) else {
            return Err(Outcome::fail_error(
                &Error::new("err.session.fileNotFound").with("name", path),
            ));
        };
        let size = f.metadata().map_or(0, |m| m.len());
        let name = shown(paths, path);
        let meta = FileLr {
            name: name.clone(),
            label: name.clone(),
            kind_type: if std_names.contains(&name.as_str()) {
                "standard"
            } else {
                "sample"
            }
            .into(),
            kind: "mrm".into(),
            ..FileLr::default()
        };
        match mrm::file_from_mzml(&meta, &mut Mzml::new(f, size), 0) {
            Ok(m) => files.push(m),
            Err(e) => {
                let mut o = Outcome::fail_error(&e);
                o.code = 3;
                return Err(o);
            }
        }
    }
    Ok(files)
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(args, &["--standards", "--rt-tol", "--out"], &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let Some(stds) = p.get("--standards") else {
        return usage("quant ion-ratio needs --standards NAME[,NAME...] and one or more MRM files");
    };
    if p.pos.is_empty() {
        return usage("quant ion-ratio needs one or more MRM files");
    }
    let tol = match p.get("--rt-tol") {
        None => 0.25,
        Some(t) => match t.parse::<f64>() {
            Ok(v) if v > 0.0 => v,
            _ => return usage("--rt-tol must be a number of minutes above 0"),
        },
    };
    let std_names: Vec<&str> = stds
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if let Some(e) = same_name(&p.pos, &std_names) {
        return usage(&e);
    }
    if let Some(o) = no_such_standard(&p.pos, &std_names) {
        return o;
    }
    let files = match read_files(&p.pos, &std_names) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let Some(text) = mrm::analyse(&files, tol) else {
        let mut o = Outcome::fail_error(
            &Error::new("err.cli.usage").with("message", "no SRM transition in the files"),
        );
        o.code = 3;
        return o;
    };
    let body = if json {
        let mut o = Out::default();
        o.raw("{\"schema\":\"ion-ratio/1\",\"table\":")
            .raw(&text)
            .raw(",")
            .raw(&crate::citation::member())
            .raw("}\n");
        o.0
    } else {
        match mzlab_core::json::parse(text.as_bytes()) {
            Ok(d) => csv(&d),
            Err(_) => return usage("internal: the table of the engine is not JSON"),
        }
    };
    crate::emit(body, &p.out())
}

#[cfg(test)]
#[path = "quant_ion_ratio_cmd_tests.rs"]
mod tests;
