//! `mzlab-cli flow report RUN --lib NEW...`: the spectra of a saved run searched again with another version of its library (`library-revision/1`). The run is a
//! folder of `flow run` or a package of `flow save`; it is read whole and checked, and never written. The comparison is `mzlab_feat::flow_reports::search`.

use std::path::{Path, PathBuf};

use mzlab_core::budget::{sha256_hex, sha256_hex_read};
use mzlab_core::error::{Error, Result};
use mzlab_core::flow::{value_text, Ref};
use mzlab_core::json::{parse, Value};
use mzlab_feat::flow_reports::search::{raw_name, revise, searches, Archive, Search};
use mzlab_feat::store::Slice;
use mzlab_lib::flowmatch::Named;
use mzlab_ops::flowpkg::{self, Package, Role};

use crate::{extract, Outcome};

pub const HELP: &str = "mzlab-cli flow report: the report of a run (run-report/2), or with --lib what a new version of its library changes.

usage: mzlab-cli flow report RUNDIR [--out FILE]
       mzlab-cli flow report RUNDIR --sheet BOOK.xlsx [--samples SAMPLES.json]
       mzlab-cli flow report RUNDIR --tables [--samples SAMPLES.json] [--out FILE]
       mzlab-cli flow report RUNDIR --facts | --check TEXT.md [--samples SAMPLES.json] [--out FILE]
       mzlab-cli flow report REQUEST.json [--inclusion ID] [--out FILE]
       mzlab-cli flow report RUN --lib FILE... [--old-lib FILE...] [--in PATH...] [--search ID] [--out FILE]

  RUN             the --out folder of `flow run`, or a package of `flow save`; it is only read
  --lib FILE      the new library (repeat it for a search with several files)
  --old-lib FILE  the library of the run: needed only when its saved hits cannot be the baseline (another version of mzLab made them)
  --in PATH       a folder or file with the raw files and the inputs of the run, found by their SHA-256: a package has no indexes, and
                  `table.match` reads its spectra from them (the files beside a run folder are looked at too)
  --search ID     the library search to repeat, when the run has more than one
  REQUEST.json    the inputs of the optional reports (flow-report-input/1), or a saved answer
  --inclusion ID  the inclusion list (CSV) of one recommended MS2 action of the follow-up report
  --sheet BOOK    the methods workbook of the run: every parameter with its unit, its default and whether it was changed, the files, the
                  libraries, the versions, what each step did, the levels and the references, on seven sheets
  --tables        the same seven sheets as JSON (methods-sheets/1)
  --facts         what a methods text of the run may state, as Markdown: versions, every parameter, the files by type and role, the lists, the levels
  --check TEXT    every number of a methods text against those facts (methods-check/1): `unknown` names the ones the run does not have, with exit 3.
                  It compares numbers, not sentences: a number of the run beside the wrong parameter passes
  --samples FILE  with --sheet, --tables, --facts or --check: the samples/1 of the run, for the role, time and condition of the files
output with --lib: library-revision/1. For each row the candidates gained, lost, stable or with another rank, a new tie, and the change of score, evidence and level.
A review holds only where nothing changed (`review_after`); the run keeps its own. No peak is integrated.
exit: 0 done (also with `status` unavailable and its `reason`); 2 usage; 3 the run changed or is damaged, or --check found a number it does not have; 4 a file is missing; 6 --out cannot be written

example: mzlab-cli flow report run --lib new.msp --out revision.json";

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| crate::error_text::file_error(path.display(), &e))
}

fn word<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap_or("")
}

/// The files given with `--in`, one level deep.
fn given(paths: &[&str]) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for p in paths.iter().map(Path::new) {
        if p.is_file() {
            out.push(p.to_path_buf());
            continue;
        }
        let list =
            std::fs::read_dir(p).map_err(|e| crate::error_text::file_error(p.display(), &e))?;
        out.extend(list.flatten().map(|e| e.path()).filter(|f| f.is_file()));
    }
    out.sort();
    Ok(out)
}

/// The file with the content of `entity` among `files`; only those of its size are hashed.
fn same_content(files: &[PathBuf], entity: &Value) -> Option<PathBuf> {
    let size = entity.get("bytes").and_then(Value::f64)?;
    let fits = |f: &&PathBuf| std::fs::metadata(f).is_ok_and(|m| m.len() as f64 == size);
    let sha = |f: &PathBuf| std::fs::File::open(f).and_then(sha256_hex_read).ok();
    let mut found = files.iter().filter(fits);
    found
        .find(|f| sha(f).as_deref() == Some(word(entity, "sha256")))
        .cloned()
}

/// The index `entity` of the raw file `name` built from the file alone, as the site does.
fn built(
    prov: &Value,
    (name, entity): (&str, &Value),
    near: &[PathBuf],
    idx: PathBuf,
) -> Result<Option<PathBuf>> {
    let raw = prov
        .get("entity")
        .and_then(|e| e.get(&format!("file:{name}")));
    let Some(raw) = raw.and_then(|e| same_content(near, e)) else {
        return Ok(None);
    };
    let budget = mzlab_core::budget_auto::native_index_budget();
    crate::idx_cache::through(&raw, "", &idx, budget)?;
    Ok(same_content(std::slice::from_ref(&idx), entity))
}

/// The files made by the instance `last` of the saved plan and the steps before it, run again in `work`; none when a raw file is not there. The index of a
/// run holds the name of the file it was made from, which is the output of `spectra.centroid` in the automatic plan.
fn made_again(
    prov: &Value,
    files: &[&[u8]],
    last: &str,
    near: &[PathBuf],
    work: &Path,
) -> Result<Vec<PathBuf>> {
    let sha = word(prov, "plan_sha256");
    let Some(text) = files.iter().find(|b| sha256_hex(b) == sha) else {
        return Ok(Vec::new());
    };
    let mut plan = mzlab_core::flow::parse(text)?;
    let (mut keep, mut names) = (vec![last.to_string()], Vec::new());
    let mut at = 0;
    while let Some(step) = keep.get(at).cloned() {
        at += 1;
        let ins = plan.instance(&step).map_or(&[][..], |s| &s.ins[..]);
        for r in ins.iter().flat_map(|p| &p.1) {
            match r {
                Ref::File(n) => names.push(n.clone()),
                Ref::Out { instance, .. } if !keep.contains(instance) => {
                    keep.push(instance.clone())
                }
                Ref::Out { .. } => {}
            }
        }
    }
    plan.steps.retain(|s| keep.contains(&s.id));
    plan.inputs.retain(|f| names.contains(&f.name));
    plan.final_table = None;
    let mut runner = crate::flow::FileRunner::new(work, work, None);
    for n in names {
        let entity = prov.get("entity").and_then(|e| e.get(&format!("file:{n}")));
        let Some(p) = entity.and_then(|e| same_content(near, e)) else {
            return Ok(Vec::new());
        };
        runner.inputs.insert(n, p);
    }
    std::fs::create_dir_all(work).map_err(crate::flow::io)?;
    let Ok(plan) = crate::flow_run::prepare(plan, &crate::flow::steps())? else {
        return Ok(Vec::new());
    };
    crate::flow_run::run_checked(&plan, text, &runner, 1)?;
    given(&[&work.display().to_string()])
}

/// The indexes a search read, in its order: those of the run folder, else made again from the raw files; each must have the bytes the record says.
fn indexes(
    prov: &Value,
    s: &Search,
    files: &[&[u8]],
    near: &[PathBuf],
    tmp: &Path,
) -> Result<Option<Vec<PathBuf>>> {
    let mut out = Vec::new();
    let mut again: Option<Vec<PathBuf>> = None;
    for (k, (key, entity)) in s.used(prov, "mzidx").into_iter().enumerate() {
        let mut found = same_content(near, entity);
        if found.is_none() && again.is_none() {
            let idx = tmp.join(format!("{k}.mzidx"));
            found = built(prov, (raw_name(key), entity), near, idx)?;
        }
        if found.is_none() {
            if again.is_none() {
                let last = key.split('.').next().unwrap_or(key);
                again = Some(made_again(prov, files, last, near, &tmp.join("again"))?);
            }
            found = same_content(again.as_deref().unwrap_or(&[]), entity);
        }
        match found {
            Some(p) => out.push(p),
            None => return Ok(None),
        }
    }
    Ok(Some(out))
}

/// The MGF `table.match` searched, made again from the table, the samples and the indexes of the run.
fn rows_mgf(
    prov: &Value,
    s: &Search,
    files: &[&[u8]],
    near: &[PathBuf],
    tmp: &Path,
) -> Result<Option<String>> {
    let of = |ty: &str| {
        let sha = word(s.used(prov, ty).first()?.1, "sha256");
        files.iter().copied().find(|b| sha256_hex(b) == sha)
    };
    let (Some(table), Some(samples)) = (of("table"), of("samples")) else {
        return Ok(None);
    };
    let Some(paths) = indexes(prov, s, files, near, tmp)? else {
        return Ok(None);
    };
    let params = s.activity.get("params").map_or(&[][..], Value::entries);
    mzlab_ops::run::table::rows_mgf::rows_mgf(
        &mut Slice(table),
        table.len() as u64,
        samples,
        params,
        &sha256_hex(table),
        |k| match paths.get(k) {
            Some(p) => crate::flow_base::open(p),
            None => Err(Error::new("err.flow.tablematch.files")),
        },
    )
    .map(Some)
}

/// The spectra the search `step` of a packed run read from the indexes among `near`, for the page of the app (`needs_packed` tells it when they are needed);
/// empty when a file is not there.
pub fn packed_rows(body: &[u8], step: &str, near: &[PathBuf]) -> Result<String> {
    let bad = || Error::new("err.flow.json");
    let all = mzlab_core::zip::unpack(body).map_err(|_| bad())?;
    let prov = all.iter().find(|f| f.0 == "prov.json").ok_or_else(bad)?;
    let prov = parse(prov.1)?;
    let files: Vec<&[u8]> = all.iter().map(|f| f.1).collect();
    let found = searches(&prov);
    let Some(s) = found.iter().find(|s| s.instance == step && s.from_rows()) else {
        return Ok(String::new());
    };
    let rows = extract::with_tmp("libraries", |tmp| rows_mgf(&prov, s, &files, near, tmp))?;
    Ok(rows.unwrap_or_default())
}

/// The attribution table to compare: the one of the table the search read, else the one the package shows first.
fn attribution<'a>(run: &'a Package, prov: &Value, s: Option<&Search>) -> Result<&'a [u8]> {
    let own = s.and_then(|s| s.attribution(prov));
    let info = parse(run.info(&[]).as_bytes())?;
    let find = |path: &str| run.parts.iter().find(|p| p.path() == path);
    own.and_then(|p| find(&p))
        .or_else(|| find(word(&info, "shown")))
        .map(|p| &p.bytes[..])
        .ok_or_else(|| Error::new("err.pack.flowMissing").with("role", "table"))
}

/// The members of the run, and the files on disk that may hold what it read. The rows are named with the samples of the run, wherever they are.
fn members(run: &Path, given_in: &[&str]) -> Result<(Package, Vec<PathBuf>)> {
    let mut near = given(given_in)?;
    if !run.is_dir() {
        return Ok((flowpkg::read(&read(run)?)?, near));
    }
    near.extend(given(&[&run.display().to_string()])?);
    // where the raw files and the samples often are
    let beside = std::fs::canonicalize(run).ok();
    if let Some(d) = beside.as_deref().and_then(Path::parent) {
        near.extend(given(&[&d.display().to_string()]).unwrap_or_default());
    }
    let prov = match std::fs::read(run.join("prov.json")) {
        Ok(b) => parse(&b)?,
        Err(_) => Value::Null,
    };
    let entities = prov.get("entity").map_or(&[][..], Value::entries);
    let samples = entities.iter().find(|e| word(&e.1, "type") == "samples");
    let samples = samples.and_then(|e| same_content(&near, &e.1));
    let (parts, _) = super::flow_package_cmd::gather(run, samples.as_deref())?;
    Ok((flowpkg::read(&flowpkg::write(parts)?)?, near))
}

fn revision(p: &extract::Parsed, run: &Path) -> Result<Value> {
    let (package, near) = members(run, &p.all("--in"))?;
    let part = |role: Role| package.parts.iter().find(|p| p.role == role);
    let prov = part(Role::Prov).map_or(Ok(Value::Null), |p| parse(&p.bytes))?;
    let step = p.get("--search");
    let found = searches(&prov);
    let mut asked = found
        .iter()
        .filter(|s| step.is_none_or(|id| s.instance == id));
    let search = asked.next().filter(|_| asked.next().is_none());

    let mut files: Vec<Vec<u8>> = package.parts.iter().map(|p| p.bytes.clone()).collect();
    // an input the levels read (standards, formulas of another program) is in no package
    for (key, e) in prov.get("entity").map_or(&[][..], Value::entries) {
        if key.starts_with("file:") && !matches!(word(e, "type"), "raw" | "library") {
            files.extend(same_content(&near, e).map(|f| read(&f)).transpose()?);
        }
    }
    let files: Vec<&[u8]> = files.iter().map(|b| &b[..]).collect();
    let rows = match search.filter(|s| s.from_rows()) {
        Some(s) => extract::with_tmp("libraries", |tmp| rows_mgf(&prov, s, &files, &near, tmp))?,
        None => None,
    };
    let attrib = parse(attribution(&package, &prov, search)?)?;
    let load = |flag: &str| {
        let all = p.all(flag);
        let one = |f: &&str| {
            let name = Path::new(f).file_name();
            let name = name.map_or(String::new(), |n| n.to_string_lossy().into_owned());
            Ok((name, read(Path::new(f))?))
        };
        all.iter().map(one).collect::<Result<Vec<_>>>()
    };
    let (new, old) = (load("--lib")?, load("--old-lib")?);
    fn named(l: &[(String, Vec<u8>)]) -> Vec<Named<'_>> {
        l.iter().map(|f| (f.0.as_str(), &f.1[..])).collect()
    }
    let archive = Archive {
        prov: &prov,
        attrib: &attrib,
        files: &files,
        rows: rows.as_deref().map(str::as_bytes),
    };
    revise(&archive, step, &named(&new), &named(&old))
}

/// `flow report RUN --lib ...`.
pub fn run(args: Vec<String>) -> Outcome {
    let valued = ["--lib", "--old-lib", "--in", "--search", "--out"];
    let p = match extract::parse(args, &valued, &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let ([run], false) = (&p.pos[..], p.all("--lib").is_empty()) else {
        return Outcome::fail("flow report --lib needs one run folder or package");
    };
    let run = Path::new(run);
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    let beside = |o: &PathBuf| match o.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(d) => real(d),
        None => real(Path::new(".")),
    };
    if p.out()
        .is_some_and(|o| real(&o).or_else(|| beside(&o)) == real(run) || beside(&o) == real(run))
    {
        return Outcome::fail("--out is in the run, which is only read: give another place");
    }
    match revision(&p, run) {
        Ok(doc) => {
            let mut done = crate::emit(value_text(&doc) + "\n", &p.out());
            if word(&doc, "status") == "unavailable" {
                let reason = word(&doc, "reason");
                let help = match reason {
                    "missing_source_spectrum" | "missing_level_inputs" => {
                        ": give the folder of the raw files and the samples of the run with --in"
                    }
                    "baseline_not_verified" => ": give the library of the run with --old-lib",
                    "more_than_one_library_search" => ": choose one with --search",
                    _ => "",
                };
                done.stderr += &format!("note: nothing was compared ({reason}){help}\n");
            }
            done
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

#[cfg(test)]
#[path = "flow_report_libraries_tests.rs"]
mod tests;
