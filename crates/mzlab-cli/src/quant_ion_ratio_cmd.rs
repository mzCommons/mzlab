//! `mzlab-cli quant ion-ratio`: the qualifier / quantifier area ratio of every MRM transition in every file, checked against the median of the standards with the
//! historic band of Commission Decision 2002/657/EC (`mzlab_feat::legacy::lr::mrm`, the function of the `finder_lr` .wasm). With a target
//! list (`--targets`, `quant_ion_ratio_list.rs`) the ions are SIM ions or extracted ions, which share no precursor.

use std::fs::File;
use std::path::Path;

use mzlab_core::csv_out::csv_cell;
use mzlab_core::error::Error;
use mzlab_core::json::{Out, Value};
use mzlab_core::mzmlhead::Mzml;
use mzlab_core::readers::Limits;
use mzlab_feat::legacy::lr::{mrm, plan::FileLr};

use crate::Outcome;

#[path = "quant_ion_ratio_list.rs"]
mod list;

pub const HELP: &str = "mzlab-cli quant ion-ratio: the ion-ratio check of MRM files, or of the ions of a target list in SIM and full-scan files (qualifier area over quantifier area, against the standards).

usage: mzlab-cli quant ion-ratio FILE... --standards NAME[,NAME...] [--rt-tol MIN | --targets LIST|-] [--json] [--out PATH]

  FILE...          MRM files: mzML, or the file or folder of a maker with one sample (convert a .wiff of several first). The quantifier of a compound
                   is the transition whose name says quant (Alphazine quantifier), else the first by Q1 and Q3 whose name does not say qual or confirm; two compounds of one precursor, told by name or polarity, stay apart
  --standards      the files that are standards, by file name (comma-separated), or by path when two files share a name; the reference ratio is the median of their ratios
  --rt-tol MIN     half-window around the quantifier's time, minutes (default 0.25)
  --targets LIST   SIM or full-scan files (GC-MS): the target list of quant targets (CSV or JSON: id,mz,rt_min,rt_max,role,compound; - reads the standard
                   input), where role quantifier and qualifier mark the ions of one compound. The peaks are those of quant targets with its defaults; a
                   ratio needs both peaks detected and their apexes within 0.25 min. transition is then the id of the qualifier
  --json           ion-ratio/1 on stdout: the table of the engine (ratios, ratio_ref, ratio_tol_eu, ratio_tol_40), with the citation;
                   with --targets also ions (id, compound, mz, quantifier, quantifier_mz)
  --out PATH       write the output there instead of the standard output

For each qualifier, `fixed` is the verdict with +-30 % and `eu` the verdict with the historic band of Decision 2002/657/EC for its relative intensity (above 50 % +-20 %, 20-50 % +-25 %,
10-20 % +-30 %, 10 % or less +-50 %). It is not the +-40 % of Regulation (EU) 2021/808 and does not show compliance. `eu40` is a separate verdict with that +-40 % relative deviation from the reference (Annex I, point 1.2.4.1); it alone does not show compliance and is not a general threshold for environmental water. `n/a` means a ratio could not be judged (no peak or no reference). No concentration is computed.
Output: CSV file,type,transition,ratio,reference,tolerance_eu,fixed,eu,eu40 (one row per file and qualifier).
Exit codes: 0 ok; 2 usage; 3 no MRM transition in the files; 4 a file missing or a --targets list that cannot be used; 5 a --standards name is none of the files; 6 --out cannot be written.";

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
                csv_cell(name, ','),
                r.get("type").and_then(Value::str).unwrap_or(""),
                csv_cell(q, ','),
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
pub(crate) fn shown(all: &[String], path: &str) -> String {
    let b = base(path);
    if all.iter().filter(|x| base(x) == b).count() > 1 {
        path.to_string()
    } else {
        b
    }
}

/// Which files (by position) a `--standards` name says: its path, else its file name or the end of its path (`day2/run.mzML`). Through MCP the files arrive
/// with the root in front and the names as written, so the end of the path has to be enough.
fn named(all: &[String], name: &str) -> Vec<usize> {
    let of = |hit: &dyn Fn(&str) -> bool| -> Vec<usize> {
        (0..all.len()).filter(|&i| hit(&all[i])).collect()
    };
    let same = of(&|p| p == name);
    if !same.is_empty() {
        return same;
    }
    let end = Path::new(name.strip_prefix("./").unwrap_or(name));
    of(&|p| Path::new(p).ends_with(end))
}

/// Whether each file is a standard. A name that no file has would leave the check without its reference, and one that several files have cannot say which:
/// both are refused. A file name may hold commas: the pieces of the list are joined until they name a file.
fn standards(all: &[String], list: &str) -> Result<Vec<bool>, Outcome> {
    let pieces: Vec<&str> = list.split(',').collect();
    let mut is_std = vec![false; all.len()];
    let mut i = 0;
    while i < pieces.len() {
        if pieces[i].trim().is_empty() {
            i += 1;
            continue;
        }
        let found = (i + 1..=pieces.len()).find_map(|j| {
            let name = pieces[i..j].join(",").trim().to_string();
            let hits = named(all, &name);
            (!hits.is_empty()).then_some((j, name, hits))
        });
        let Some((next, name, hits)) = found else {
            let names: Vec<String> = all.iter().map(|p| shown(all, p)).collect();
            let mut o = usage(&format!(
                "--standards {} is none of the files: {}",
                pieces[i].trim(),
                names.join(", ")
            ));
            o.code = crate::exit::SELECTOR;
            return Err(o);
        };
        if hits.iter().any(|&h| all[h] != all[hits[0]]) {
            return Err(usage(&format!(
                "--standards {name} matches more than one file: give the path of the standard (the files have the same name in different folders)"
            )));
        }
        hits.iter().for_each(|&h| is_std[h] = true);
        i = next;
    }
    if is_std.contains(&true) {
        Ok(is_std)
    } else {
        Err(usage("--standards is empty: name one or more of the files"))
    }
}

/// The transitions of one file: an mzML, or the file (or folder) of a maker with one sample.
fn read_one(path: &Path, meta: &FileLr) -> Result<mrm::MrmFile, Error> {
    if crate::flow_pace::reads_as_mzml(path) {
        let f = File::open(path).map_err(|e| Error::new("err.file.index").with("detail", e))?;
        let size = f.metadata().map_or(0, |m| m.len());
        return mrm::file_from_mzml(meta, &mut Mzml::new(f, size), 0);
    }
    let mut l = crate::lock_mass_opt::open(crate::flow_set::file_set(path)?, &Limits::desktop())?;
    let n = l.samples().len();
    if n > 1 {
        let why = format!("{} holds {n} samples: --standards cannot name one of them. Convert it first with file convert, one mzML per sample", meta.name);
        return Err(Error::new("err.cli.usage").with("message", why));
    }
    let shell = mzlab_core::readers_mzml::guscio(l.as_mut(), 0)?;
    let size = shell.len() as u64;
    mrm::file_from_mzml(meta, &mut Mzml::new(shell, size), 0)
}

/// Every file read as a standard or a sample, or the answer to give when one cannot be read.
fn read_files(paths: &[String], is_std: &[bool]) -> Result<Vec<mrm::MrmFile>, Outcome> {
    let mut files = Vec::new();
    for (path, &standard) in paths.iter().zip(is_std) {
        let name = shown(paths, path);
        let meta = FileLr {
            name: name.clone(),
            label: name.clone(),
            kind_type: if standard { "standard" } else { "sample" }.into(),
            kind: "mrm".into(),
            ..FileLr::default()
        };
        if !Path::new(path).exists() {
            return Err(Outcome::fail_error(
                &Error::new("err.session.fileNotFound").with("name", path),
            ));
        }
        match read_one(Path::new(path), &meta) {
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

fn from_transitions(paths: &[String], is_std: &[bool], tol: f64) -> Result<String, Outcome> {
    let files = read_files(paths, is_std)?;
    mrm::analyse(&files, tol).ok_or_else(|| {
        let why = "no SRM transition in the files (SIM and full-scan files need --targets)";
        let mut o = Outcome::fail_error(&Error::new("err.cli.usage").with("message", why));
        o.code = 3;
        o
    })
}

fn from_list(list: &str, paths: &[String], is_std: &[bool]) -> Result<String, Outcome> {
    let table = list::analyse(list, paths, is_std);
    table.map_err(|e| Outcome::fail_error(&e))?.ok_or_else(|| {
        usage("the --targets list has no ion pair: give its rows a compound and the role quantifier or qualifier")
    })
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(
        args,
        &["--standards", "--rt-tol", "--targets", "--out"],
        &[],
    ) {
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
            Ok(v) if v > 0.0 && v.is_finite() => v,
            _ => return usage("--rt-tol must be a number of minutes above 0"),
        },
    };
    let is_std = match standards(&p.pos, stds) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let table = match p.get("--targets") {
        Some(_) if p.get("--rt-tol").is_some() => {
            return usage(
                "--rt-tol is for MRM files: with --targets the list gives the window of each ion",
            );
        }
        Some(list) => from_list(list, &p.pos, &is_std),
        None => from_transitions(&p.pos, &is_std, tol),
    };
    let text = match table {
        Ok(t) => t,
        Err(o) => return o,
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
