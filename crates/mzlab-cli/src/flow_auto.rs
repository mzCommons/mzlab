//! `mzlab-cli flow auto FILES [--preset P] [--lib FILE]... [--set I.N=V]... [--out FOLDER] [--dry-run] [--json]`: the plan of the Flow button.
//! Reads what each file is (`file info`), splits the files into groups that may be processed together, and writes one `mzflow/2` plan and one `samples/1`
//! list per group (`mzlab_core::flow::auto`, presets in `crates/mzlab-core/data/flow-presets-1.json`). It reads no spectra beyond `file info`, uses no network
//! and starts nothing: the user starts a plan with `flow run`.

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::auto::{compile, Auto, Facts, Library, Options, Skipped};
use mzlab_core::flow::auto_tp::{parent_json, Candidate, Parent, TpRequest};
use mzlab_core::json::{self, Value};

use crate::Outcome;

const HELP: &str = "mzlab-cli flow auto: the plan of the Flow button, from the selected files (flowauto/1).

usage: mzlab-cli flow auto FILE... [--preset P] [--lib FILE]... [--set INSTANCE.NAME=VALUE]... [--out FOLDER] [--dry-run] [--json]

  --preset P     auto (default), q1, mrm, hrms or dia: a preset of flow-presets/1; auto picks one per group of files
  --lib F    a spectral library to match the MS2 spectra with (repeatable); without one the match is left out and the group says so
  --set I.N=V    your value for a parameter of the plan; it wins over the preset and over the estimates
  --tp MOLECULE  also search the transformation products of one molecule (name, synonym or formula; the local catalog only, no network): HR groups get tp.generate,
                 tp.link, tp.filter and the search of the missing ones, unit-resolution groups the weak tp.dig_lr apart, MRM groups none; one generation, at most 100 formulas
  --tp-adduct A  [M+H]+, [M+Na]+, [M+NH4]+, [M-H]- or [M+Cl]- (default: by the polarity of the group)
  --tp-max N     formulas kept per generation (default 100)
  --tp-confirmed  the roles and times of the files are confirmed: only then the kinetics step is planned
  --out FOLDER   write FOLDER/GROUP/mzflow.json and samples.json per group (run one: flow run FOLDER/g1/mzflow.json --in FOLDER/g1)
  --dry-run      write nothing (the default without --out); the answer is the same
  --json         the flowauto/1 document on stdout; without it, one line per group and per file left out

Files are split by LC method, polarity, resolution and acquisition; incompatible files are never aligned together. Roles come from the file names.
No network. Nothing is started.
exit codes: 0 done, 2 usage, 3 a plan fails the step check, 4 a file is unreadable, 5 the molecule of --tp is ambiguous, unknown or impossible (plans are still made, without TP), 6 cannot write, 1 no file could be planned";

/// One value of `file info` of a file, as the facts the compiler needs.
fn facts_of(path: &Path) -> Result<Facts, Outcome> {
    let name = path
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let o = crate::file_info_cmd::run(vec![path.to_string_lossy().into_owned()]);
    if o.code != 0 {
        return Err(o);
    }
    let kind = if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mzml"))
    {
        "mzml"
    } else {
        "raw"
    };
    let mut f = mzlab_core::flow::facts_of_info(&name, kind, None, &o.stdout)
        .map_err(|e| Outcome::fail_error(&e))?;
    // the hash the runner checks: a lone file hashes as its bytes, a dataset of several members (a `.d` folder, a `.wiff` with its scans) as the list of its members
    if let Ok((bytes, sha)) = crate::flow_set::digest_for(path, false) {
        (f.bytes, f.sha256) = (Some(bytes), sha);
    }
    Ok(f)
}

fn library_of(path: &Path) -> Result<Library, Outcome> {
    let sha = std::fs::File::open(path)
        .and_then(mzlab_core::budget::sha256_hex_read)
        .map_err(|e| Outcome::fail(&format!("{}: {e}", path.display())))?;
    Ok(Library {
        name: path
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        sha256: sha,
        bytes: std::fs::metadata(path).ok().map(|m| m.len()),
    })
}

struct Args {
    files: Vec<PathBuf>,
    libs: Vec<PathBuf>,
    opts: Options,
    out: Option<PathBuf>,
    json: bool,
    dry: bool,
}

fn tp_mut(o: &mut Options) -> &mut TpRequest {
    o.tp.get_or_insert_with(TpRequest::default)
}

/// The records of the local catalog that answer the typed text exactly (`mol find`, score 0); a formula typed finds no record, it stays a formula.
fn candidates_of(query: &str) -> Result<Vec<Candidate>, Outcome> {
    let o = crate::plain::mol_find_cmd::run(vec![query.into(), "--set".into(), "limit=50".into()]);
    if o.code != 0 {
        return Err(o);
    }
    let doc = json::parse(&o.stdout).map_err(|e| Outcome::fail_error(&e))?;
    let text = |h: &Value, k: &str| h.get(k).and_then(|v| v.str()).unwrap_or("").to_string();
    let typed: String = query.chars().filter(|c| !c.is_whitespace()).collect();
    Ok(doc
        .get("hits")
        .map(|h| h.arr())
        .unwrap_or_default()
        .iter()
        .filter(|h| matches!(h.get("score"), Some(Value::Num(n)) if *n == 0.0))
        .filter(|h| text(h, "formula") != typed)
        .map(|h| Candidate {
            id: text(h, "id"),
            name: text(h, "name"),
            formula: text(h, "formula"),
            smiles: text(h, "smiles"),
            synonyms: vec![query.to_string()],
        })
        .collect())
}

fn args_of(args: Vec<String>) -> Result<Args, Outcome> {
    let usage = |m: String| Outcome::fail_error(&Error::new("err.cli.usage").with("message", m));
    let mut a = Args {
        files: vec![],
        libs: vec![],
        opts: Options {
            preset: "auto".into(),
            ..Options::default()
        },
        out: None,
        json: false,
        dry: false,
    };
    let mut it = args.into_iter();
    while let Some(x) = it.next() {
        let value = |it: &mut std::vec::IntoIter<String>| {
            it.next().ok_or_else(|| usage(format!("{x} needs a value")))
        };
        match x.as_str() {
            "--json" => a.json = true,
            "--dry-run" => a.dry = true,
            "--preset" => a.opts.preset = value(&mut it)?,
            "--lib" => a.libs.push(PathBuf::from(value(&mut it)?)),
            "--set" => a.opts.sets.push(value(&mut it)?),
            "--tp" => tp_mut(&mut a.opts).query = value(&mut it)?,
            "--tp-adduct" => tp_mut(&mut a.opts).adduct = value(&mut it)?,
            "--tp-max" => {
                let v = value(&mut it)?;
                tp_mut(&mut a.opts).max_per_generation = v
                    .parse::<u32>()
                    .ok()
                    .filter(|n| (1..=1000).contains(n))
                    .ok_or_else(|| usage("--tp-max needs a whole number from 1 to 1000".into()))?;
            }
            "--tp-confirmed" => tp_mut(&mut a.opts).roles_confirmed = true,
            "--out" => a.out = Some(PathBuf::from(value(&mut it)?)),
            s if s.starts_with('-') => return Err(usage(format!("unknown option {s}"))),
            _ => a.files.push(PathBuf::from(x)),
        }
    }
    if a.files.is_empty() {
        return Err(usage("flow auto needs at least one file".into()));
    }
    Ok(a)
}

fn text_of(a: &Auto) -> String {
    let mut t = String::new();
    for g in &a.groups {
        t += &format!(
            "{}  {}  {} files  {}{}\n",
            g.id,
            g.preset,
            g.files.len(),
            g.reason,
            if g.problems.is_empty() {
                ""
            } else {
                "  (the plan fails the check)"
            }
        );
    }
    if let Some(p) = &a.tp {
        t += &format!("tp  {}\n", p.key());
    }
    for s in &a.skipped {
        t += &format!("left out  {}  {} {}\n", s.file, s.reason, s.detail);
    }
    t
}

fn write_plans(a: &Auto, dir: &Path) -> Result<(), Outcome> {
    let io = |e: std::io::Error| {
        Outcome::fail_error(
            &Error::new("err.cli.out")
                .with("path", dir.display().to_string())
                .with("message", e.to_string()),
        )
    };
    std::fs::create_dir_all(dir).map_err(io)?;
    for g in &a.groups {
        // one folder per group: the plan asks for the input `samples.json`, so `flow run DIR/gN/mzflow.json --in DIR/gN` finds it
        let sub = dir.join(&g.id);
        std::fs::create_dir_all(&sub).map_err(io)?;
        std::fs::write(
            sub.join("mzflow.json"),
            mzlab_core::flow::plan_json(&g.plan),
        )
        .map_err(io)?;
        std::fs::write(sub.join("samples.json"), &g.samples_json).map_err(io)?;
        // the plans of the TP option read `parent.json` as an input: it sits next to them, so `--in DIR/gN` finds it
        let adduct = g.tp.as_ref().map_or("", |t| t.adduct.as_str());
        if let Some(t) = a.tp.as_ref().and_then(|p| parent_json(p, adduct)) {
            std::fs::write(sub.join("parent.json"), t).map_err(io)?;
        }
    }
    Ok(())
}

/// What to say when every file was left out: how many, the first one with its reason, and what the user can do.
fn none_planned(a: &Auto) -> String {
    let first = a.skipped.first().map_or(String::new(), |s| {
        let detail = if s.detail.is_empty() {
            String::new()
        } else {
            format!(", {}", s.detail)
        };
        format!("; {}: {}{detail}", s.file, s.reason)
    });
    format!(
        "no plan: {} of {} files left out{first}. Look at a file with `file items FILE`, or choose a preset with --preset\n",
        a.skipped.len(),
        a.files
    )
}

/// The facts of every file; a file that cannot be read is left out and said (`unreadable`), as `flow batch` does, and the others are still planned.
/// When no file at all can be read, the failure of the first one is the answer (a missing input is exit 4).
fn read_facts(files: &[std::path::PathBuf]) -> Result<(Vec<Facts>, Vec<Skipped>), Outcome> {
    let (mut facts, mut unreadable, mut first_failure) = (Vec::new(), Vec::new(), None);
    for f in files {
        match facts_of(f) {
            Ok(x) => facts.push(x),
            Err(o) => {
                let detail = o.stderr.trim().to_string();
                first_failure.get_or_insert(o);
                unreadable.push(Skipped {
                    file: f
                        .file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into_owned()),
                    reason: "unreadable",
                    detail,
                });
            }
        }
    }
    match first_failure {
        Some(o) if facts.is_empty() => Err(o),
        _ => Ok((facts, unreadable)),
    }
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome::ok(format!("{HELP}\n").into_bytes());
    }
    let mut a = match args_of(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let (facts, unreadable) = match read_facts(&a.files) {
        Ok(x) => x,
        Err(o) => return o,
    };
    for l in &a.libs {
        match library_of(l) {
            Ok(x) => a.opts.libraries.push(x),
            Err(o) => return o,
        }
    }
    if let Some(t) = a.opts.tp.as_mut() {
        if t.query.is_empty() {
            return Outcome::fail_error(&Error::new("err.cli.usage").with(
                "message",
                "--tp needs the molecule: name, synonym or formula",
            ));
        }
        match candidates_of(&t.query) {
            Ok(c) => t.candidates = c,
            Err(o) => return o,
        }
    }
    let mut auto = match compile(&facts, &a.opts, &crate::flow::steps()) {
        Ok(x) => x,
        Err(e) => return Outcome::fail_error(&e),
    };
    auto.files += unreadable.len();
    auto.skipped.extend(unreadable);
    mzlab_core::sortc::any_by(&mut auto.skipped, |x, y| x.file.cmp(&y.file));
    if let (Some(dir), false) = (&a.out, a.dry)
        && let Err(o) = write_plans(&auto, dir)
    {
        return o;
    }
    let body = if a.json {
        mzlab_core::flow::auto_json(&auto)
    } else {
        text_of(&auto)
    };
    let mut o = Outcome::ok(body.into_bytes());
    if auto.groups.is_empty() {
        o.code = crate::exit::DATA;
        o.stderr = none_planned(&auto);
    } else if matches!(&auto.tp, Some(p) if !matches!(p, Parent::Found(_) | Parent::Formula(_))) {
        o.code = crate::exit::SELECTOR;
    } else if auto.groups.iter().any(|g| !g.problems.is_empty()) {
        o.code = crate::exit::INTEGRITY;
    }
    o
}

#[cfg(test)]
#[path = "flow_auto_edge_tests.rs"]
mod edge_tests;
#[cfg(test)]
#[path = "flow_auto_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "flow_auto_tp_tests.rs"]
mod tp_tests;
#[cfg(test)]
#[path = "flow_auto_waters_tests.rs"]
mod waters_tests;
