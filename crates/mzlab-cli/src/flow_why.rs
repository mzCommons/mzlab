//! `mzlab-cli flow missing RUNDIR`: why an ion the user expects is not in the results of a run (`why-missing/1`, `mzlab_feat::why`). It reads the
//! table, the index and the detection of each file, the estimates, `flt.json` and `tpg.json` the run kept, and runs nothing again. The bytes are those of the
//! browser (`table_why` of `table`) and of the app (`feat/table` `why`): one engine, `mzlab_ops::run::table::core::why_json`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::idxread::Index;
use mzlab_core::json::{Out, Value};
use mzlab_feat::why::Files;
use mzlab_ops::run::table::core;

use crate::cmd::features::samples_of;
use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli flow missing: why an ion is not in the results of a run (why-missing/1).

usage: mzlab-cli flow missing RUNDIR (--mz M | --formula F [--adduct A]) [--ppm P | --da D] [--rt MIN] [--table NAME] [--samples FILE.json] [--parent FILE] [--json] [--out PATH]

It reads what the run kept (the table, the index and detection of each file, est-*.json, flt.json, tpg.json) and runs nothing again. The answer names the first step where the signal stops, with the number that decided it and its limit: no signal, under the noise floor or the minimum height, not taken for a peak, a peak the table has no row for, an ion of another group, a row a filter hides, a row that is not a candidate product. A file the run did not keep is said (`missing`), never guessed.

  RUNDIR      the folder of a flow run
  --mz M      the ion; or --formula F with --adduct A (default [M+H]+)
  --ppm P     the window (default 5), or --da D in Da (default 0.5 when the run read the m/z in Da)
  --rt MIN    only a signal within 0.1 min of this time
  --table N   the table in RUNDIR (default: the one the page shows, with the products when the plan searched them; else gap.mzfeat, else the only .mzfeat)
  --samples F a samples/1 document (default: samples.json in RUNDIR or beside it, else proposed from the file names)
  --parent F  the parent.json of the plan (default: the one in RUNDIR or beside it, if any); its ion counts as searched
  --json      the why-missing/1 document (default: its sentence)
Exit codes: 0 answered; 2 usage; 4 RUNDIR, table or samples not readable; 6 other errors.";

/// The table of the step that links the products (`tp.link`), which the page shows in the place of the one of the gap filling.
fn linked(dir: &Path) -> Option<String> {
    let plan = mzlab_core::json::parse(&std::fs::read(dir.join("plan.json")).ok()?).ok()?;
    let step = plan.get("steps")?.arr().iter().find(|s| {
        s.get("step")
            .and_then(Value::str)
            .is_some_and(|n| n.starts_with("tp.link@"))
    })?;
    Some(format!("{}.mzfeat", step.get("id")?.str()?))
}

fn table_of(dir: &Path, given: Option<&str>) -> Result<PathBuf> {
    if let Some(n) = given {
        return Ok(dir.join(n));
    }
    for name in [linked(dir), Some("gap.mzfeat".to_string())] {
        if let Some(p) = name.map(|n| dir.join(n)).filter(|p| p.is_file()) {
            return Ok(p);
        }
    }
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| crate::error_text::file_error(dir.display(), &e))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "mzfeat"))
        .collect();
    match all.len() {
        1 => Ok(all.remove(0)),
        _ => {
            Err(Error::new("err.cli.file")
                .with("path", dir.join("gap.mzfeat").display().to_string()))
        }
    }
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| crate::error_text::file_error(path.display(), &e))
}

/// The names of the files of the series, in the order of the table: those it records, else those of the samples.
fn series_names(table: &[u8], samples: &str) -> Result<Vec<String>> {
    let names = mzlab_feat::store::table_names(&mut table.to_vec(), table.len() as u64)?;
    if !names.is_empty() {
        return Ok(names);
    }
    Ok(mzlab_feat::samples::from_json(samples.as_bytes())?
        .into_iter()
        .map(|s| s.file)
        .collect())
}

fn stem(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .map_or(name.to_string(), |n| n.to_string_lossy().into_owned());
    base.rsplit_once('.')
        .map_or(base.clone(), |(s, _)| s.to_string())
}

/// The first of `names` that is a file in `dir`.
fn first(dir: &Path, names: &[String]) -> Option<PathBuf> {
    names.iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

/// A document of the plan: `flow batch` writes it beside the run folder.
fn plan_file(dir: &Path, name: &str) -> Option<PathBuf> {
    first(dir, &[name.to_string(), format!("../{name}")])
}

fn text_of(path: Option<PathBuf>) -> Option<String> {
    String::from_utf8(std::fs::read(path?).ok()?).ok()
}

/// Candidate file-name roots for each series column: `plan.json` (`file_roots`) joined with `prov.json` entity labels maps multi-sample inputs
/// (`FILE.wiff@2` -> `FILE-2`) and case-colliding names to the exact artifact names written by `flow run`. A matched or ambiguous mapping never
/// falls back to a bare `stem(name)` so a missing mapped artifact cannot borrow another sample's file; only truly unmapped names fall back.
pub(crate) struct FileRoots {
    by_label: HashMap<String, Option<String>>,
    by_label_stem: HashMap<String, Option<String>>,
    by_input: HashMap<String, String>,
}

fn record_root(map: &mut HashMap<String, Option<String>>, key: String, root: &str) {
    map.entry(key)
        .and_modify(|slot| {
            if slot.as_deref() != Some(root) {
                *slot = None;
            }
        })
        .or_insert_with(|| Some(root.to_string()));
}

impl FileRoots {
    pub(crate) fn load(dir: &Path) -> Self {
        let mut by_input = HashMap::new();
        let mut by_label_stem = HashMap::new();
        if let Some(plan) = std::fs::read(dir.join("plan.json"))
            .ok()
            .and_then(|b| mzlab_core::flow::parse(&b).ok())
        {
            for (input, root) in plan.inputs.iter().zip(mzlab_core::flow::file_roots(&plan)) {
                record_root(&mut by_label_stem, stem(&input.name), &root);
                by_input.insert(input.name.clone(), root);
            }
        }
        let mut by_label = HashMap::new();
        if let Some(prov) = std::fs::read(dir.join("prov.json"))
            .ok()
            .and_then(|b| mzlab_core::json::parse(&b).ok())
        {
            let entities = prov.get("entity").map(Value::entries).unwrap_or(&[]);
            for (key, val) in entities {
                let Some(root) = key.strip_prefix("file:").and_then(|n| by_input.get(n)) else {
                    continue;
                };
                let Some(label) = val.get("label").and_then(Value::str) else {
                    continue;
                };
                record_root(&mut by_label, label.to_string(), root);
                record_root(&mut by_label_stem, stem(label), root);
            }
        }
        Self {
            by_label,
            by_label_stem,
            by_input,
        }
    }

    /// The roots the run folder records for `name` (none when two files share it); `None` when it records nothing about it.
    pub(crate) fn mapped(&self, name: &str) -> Option<Vec<String>> {
        if let Some(slot) = self.by_label.get(name) {
            return Some(slot.iter().cloned().collect());
        }
        if let Some(r) = self.by_input.get(name) {
            return Some(vec![r.clone()]);
        }
        let slot = self.by_label_stem.get(&stem(name))?;
        Some(slot.iter().cloned().collect())
    }

    fn candidates(&self, name: &str) -> Vec<String> {
        if let Some(mapped) = self.mapped(name) {
            return mapped;
        }
        let s = stem(name);
        if s.is_empty() {
            Vec::new()
        } else {
            vec![s]
        }
    }
}

fn find_artifact(
    dir: &Path,
    roots: &[String],
    names: impl Fn(&str) -> [String; 2],
) -> Option<PathBuf> {
    for r in roots {
        let pair = names(r);
        if let Some(p) = first(dir, &pair) {
            return Some(p);
        }
    }
    None
}

/// The request of the engine: the ion, and the small documents of the run (`estimates` in the order of the files).
fn request(p: &Parsed, dir: &Path, roots: &[Vec<String>]) -> std::result::Result<String, String> {
    let mut o = Out::default();
    o.raw("{");
    match (p.num("--mz")?, p.get("--formula")) {
        (Some(mz), _) => o.raw("\"mz\":").num(mz),
        (None, Some(f)) => o
            .raw("\"formula\":")
            .str(f)
            .raw(",\"adduct\":")
            .str(p.get("--adduct").unwrap_or("[M+H]+")),
        _ => return Err("flow missing needs --mz, or --formula".into()),
    };
    o.raw(",\"ppm\":")
        .opt(p.num("--ppm")?)
        .raw(",\"da\":")
        .opt(p.num("--da")?)
        .raw(",\"rt\":")
        .opt(p.num("--rt")?);
    o.raw(",\"estimates\":[");
    for (k, cand) in roots.iter().enumerate() {
        let text = text_of(find_artifact(dir, cand, |s| {
            [format!("est-{s}.json"), format!("{s}.est.json")]
        }));
        o.raw(if k > 0 { "," } else { "" });
        match text {
            Some(t) => o.str(&t),
            None => o.raw("null"),
        };
    }
    o.raw("]");
    let parent = p
        .get("--parent")
        .map(PathBuf::from)
        .or_else(|| plan_file(dir, "parent.json"));
    for (key, path) in [
        ("filter", first(dir, &["flt.json".into()])),
        ("filter_products", first(dir, &["tpv.json".into()])),
        ("hypotheses", first(dir, &["tpg.json".into()])),
        ("parent", parent),
    ] {
        o.raw(",\"").raw(key).raw("\":");
        match text_of(path) {
            Some(t) => o.str(&t),
            None => o.raw("null"),
        };
    }
    o.raw("}");
    Ok(o.0)
}

fn answer(p: &Parsed) -> Result<String> {
    let [dir] = p.pos.as_slice() else {
        return Err(
            Error::new("err.cli.usage").with("message", "flow missing takes one run folder")
        );
    };
    let dir = Path::new(dir);
    let table = read(&table_of(dir, p.get("--table"))?)?;
    let given = p
        .get("--samples")
        .map(PathBuf::from)
        .or_else(|| plan_file(dir, "samples.json"));
    let (samples, _) = samples_of(given.as_deref(), &table)?;
    let names = series_names(&table, &samples)?;
    let file_roots = FileRoots::load(dir);
    let roots: Vec<Vec<String>> = names.iter().map(|n| file_roots.candidates(n)).collect();
    let req =
        request(p, dir, &roots).map_err(|d| Error::new("err.cli.usage").with("message", d))?;
    let index = |k: usize| -> Result<Option<Index<std::fs::File>>> {
        let cand = roots.get(k).map_or(&[][..], Vec::as_slice);
        let Some(path) = find_artifact(dir, cand, |s| {
            [format!("idx-{s}.mzidx"), format!("{s}.mzidx")]
        }) else {
            return Ok(None);
        };
        let f = std::fs::File::open(&path)
            .map_err(|e| crate::error_text::file_error(path.display(), &e))?;
        let n = f.metadata().map_or(0, |m| m.len());
        Index::open(f, n).map(Some)
    };
    let det = |k: usize| -> Result<Option<(Vec<u8>, u64)>> {
        let cand = roots.get(k).map_or(&[][..], Vec::as_slice);
        let Some(path) = find_artifact(dir, cand, |s| {
            [format!("det-{s}.mzfeatf"), format!("{s}.mzfeatf")]
        }) else {
            return Ok(None);
        };
        let bytes = read(&path)?;
        let n = bytes.len() as u64;
        Ok(Some((bytes, n)))
    };
    let mut kept = Files::new(index, det);
    core::why_json(
        &mut table.clone(),
        table.len() as u64,
        &samples,
        &req,
        &mut kept,
    )
}

pub fn run(args: Vec<String>) -> Outcome {
    let names = [
        "--mz",
        "--formula",
        "--adduct",
        "--ppm",
        "--da",
        "--rt",
        "--table",
        "--samples",
        "--parent",
        "--out",
    ];
    let json = args.iter().any(|a| a == "--json");
    let p = match extract::parse(args, &names, &[]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    match answer(&p) {
        Err(e) if e.key == "err.cli.usage" => Outcome::fail(&format!(
            "flow missing: {}",
            e.params
                .iter()
                .map(|(_, v)| v.clone())
                .collect::<Vec<_>>()
                .join(" ")
        )),
        Err(e) => Outcome::fail_error(&e),
        Ok(text) if json => crate::emit(text + "\n", &p.out()),
        Ok(text) => {
            let v = mzlab_core::json::parse(text.as_bytes()).ok();
            let line = v
                .as_ref()
                .and_then(|v| v.get("message"))
                .and_then(|m| m.str())
                .unwrap_or("")
                .to_string();
            crate::emit(line + "\n", &p.out())
        }
    }
}

#[cfg(test)]
#[path = "flow_why_tests.rs"]
mod tests;
