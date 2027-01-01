//! `mzlab-cli flow auto FILES [--preset P] [--lib FILE]... [--suspects FILE]... [--lists FILE]... [--set I.N=V]... [--out FOLDER] [--dry-run] [--json]`: the plan of the Flow button.
//! Reads what each file is (`file info`), splits the files into groups that may be processed together, and writes one `mzflow/2` plan and one `samples/1`
//! list per group (`mzlab_core::flow::auto`, presets in `crates/mzlab-core/data/flow-presets-1.json`). It reads no spectra beyond `file info`, uses no network
//! and starts nothing: the user starts a plan with `flow run`.

use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::flow::auto::{compile, Auto, Options};
use mzlab_core::flow::auto_tp::{parent_json, Parent};

use super::flow_facts::{self as facts, library_of, read_all};
use super::flow_tp_args as tp_args;
use crate::Outcome;

pub(crate) fn selector_error(parent: Option<&Parent>, opts: &Options) -> Option<String> {
    let reason = match parent? {
        Parent::Ambiguous(_) => "matches multiple molecules. Choose a specific record",
        Parent::Impossible(_) => "is not a valid molecular formula. Check the formula",
        Parent::Unknown => "is not a recognized molecule. Check the name, formula or SMILES",
        Parent::Found(_) | Parent::Formula(_) | Parent::Polymer(_) => return None,
    };
    let query = &opts.tp.as_ref()?.query;
    Some(format!("--tp '{query}' {reason}."))
}

#[test]
fn unresolved_tp_preserves_batch_and_sweep_reports() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/groups/Air_t0_r1.mzML");
    for command in ["batch", "sweep"] {
        let mut args = vec![
            "flow",
            command,
            file.to_str().unwrap(),
            "--out",
            "unused",
            "--tp",
            "x",
            "--dry-run",
            "--json",
        ];
        if command == "sweep" {
            args.extend(["--vary", "gap.rt_tol=0.1,0.3"]);
        }
        let result = crate::execute(&args.into_iter().map(String::from).collect::<Vec<_>>());
        assert_eq!(result.code, crate::exit::SELECTOR);
        let body = String::from_utf8(result.stdout).unwrap();
        assert!(body.contains("err.run.selector"));
        assert!(body.contains("\"message\":\"--tp 'x' is not a recognized molecule"));
        assert!(body.contains(&format!("\"report\":{{\"schema\":\"flow{command}/1\"")));
    }
}

#[test]
fn unresolved_tp_names_the_selector_in_text_and_json() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../mzlab/web/esempi/HRMS-0min.mzML");
    let args = vec![
        file.to_string_lossy().into_owned(),
        "--tp".into(),
        "x".into(),
        "--dry-run".into(),
    ];
    let text = run(args.clone());
    assert_eq!(text.code, crate::exit::SELECTOR);
    assert!(text
        .stderr
        .contains("--tp 'x' is not a recognized molecule"));
    let mut json = vec!["flow".into(), "auto".into()];
    json.extend(args);
    json.push("--json".into());
    let result = crate::execute(&json);
    assert_eq!(result.code, crate::exit::SELECTOR);
    let body = String::from_utf8(result.stdout).unwrap();
    assert!(body.contains("err.run.selector"));
    assert!(body.contains("\"message\":\"--tp 'x' is not a recognized molecule"));
}

#[cfg(test)]
#[path = "flow_auto_apart_tests.rs"]
mod apart_tests;

const HELP: &str = "mzlab-cli flow auto: the plan of the Flow button, from the selected files (flowauto/1).

usage: mzlab-cli flow auto FILE... [--sample LIST] [--preset P] [--polarity P] [--file-role FILE=ROLE]... [--file-time FILE=MIN]... [--lib FILE]...
                           [--suspects FILE]... [--lists FILE]... [--set INSTANCE.NAME=VALUE]... [--tp MOLECULE [--tp-adduct A] [--tp-max N] [--tp-profile P] [--tp-phase PH] [--tp-column TEXT] [--tp-gradient T:B;...] [--tp-confirmed] [--tp-n N [--tp-unit FORMULA] [--tp-ends PAIRS] [--tp-loss M]]] [--out FOLDER] [--dry-run] [--json]

  --sample LIST  of a file with several samples (.wiff), only these ids (1,3,5 or 2-4); default all, each one an input NAME@ID and a column of the table
  --preset P     auto (default), q1, mrm, hrms or dia: a preset of flow-presets/1; auto picks one per group of files
  --polarity P   pos or neg: your answer for the files that declare no polarity (left out as unknown_polarity without it); the others keep theirs
  --file-role FILE=ROLE  the role of a file (repeatable), it wins over its name: sample, t0, blank, dark, qc, pool, std, calibration or infusion; FILE@ID for one
                 sample of a .wiff, FILE for all of them
  --file-time FILE=MIN  the sampling time of a sample in minutes (repeatable), it wins over its name; 0 is the time zero, none takes the time away
  --lib F    a spectral library to match the MS2 spectra with (repeatable); without one the match is left out and the group says so
  --suspects F   a suspect list (.mzsus or CSV) to search by mass in the HR groups (repeatable); a CSV row with smiles *CC* and n 3-12 is a polymer
  --lists F      the regulatory lists (normative.mzsus, then the lists you imported) to look up the compounds --lib names, by InChIKey (repeatable)
  --set I.N=V    your value for a parameter of the plan; it wins over the preset and the estimates
  --tp MOLECULE  also search the transformation products of one molecule (name, synonym, formula or SMILES; the local catalog only, no network): HR groups get tp.generate,
                 tp.link, tp.filter and the search of the missing ones, unit-resolution groups the weak tp.dig_lr apart, MRM groups none; one generation, at most 200 formulas
  --tp-adduct A  [M+H]+, [M+Na]+, [M+NH4]+, [M-H]- or [M+Cl]- (default: by the polarity of the group)
  --tp-max N     formulas kept per generation (default 200)
  --tp-profile P  the set of reactions of the rule file: photocatalysis (default), metabolism_I_II, nitrate_photolysis, chlorination or ozonation; join sets with + (photocatalysis+chlorination); written in parent.json
  --tp-phase PH   how the column separates, to read the RT shift of a product as more or less polar: auto (default: the column text, else the gradient, else unknown), reversed (later = less polar), hilic (later = more polar), other or unknown (the RT judges no product)
  --tp-column TEXT  the column as the method names it (BEH C18, ZIC-HILIC): with phase auto it names the phase
  --tp-gradient G  the %B of the organic channel as T:B pairs, minutes ascending (0:5;10:95): checks the phase, changes no result
  --tp-confirmed  the roles and times of the files are confirmed: only then the kinetics step is planned
  --tp-n N       the molecule is a polymer: the chain lengths (5 or 3-8). MOLECULE is its repeat unit as SMILES with two open ends (*CC(Cl)*), or a name with --tp-unit; high resolution only
  --tp-unit F    the repeat unit as a formula (C2H3Cl), when MOLECULE is a name
  --tp-ends P    the two ends of a chain, as H/OH;H/acid (each end a formula, or alkene, carbonyl, acid); empty: the pairs of H, OH, alkene, carbonyl and acid
  --tp-loss M    a molecule a chain may lose: HCl (up to 3 times) or HCl:5; every chain and its products are searched, and no signal of the polymer itself is asked for (it is a solid): no tp.link, no decay
  --out FOLDER   write FOLDER/GROUP/mzflow.json and samples.json per group (run one: flow run FOLDER/g1/mzflow.json --in FOLDER/g1)
  --dry-run      write nothing (the default without --out); the answer is the same
  --json         the flowauto/1 document on stdout; without it, one line per group and per file left out

Files are split by LC method, polarity, resolution and acquisition; incompatible files are never aligned together. A role comes from --file-role, else from the file name.
No network. Nothing is started.
exit codes: 0 done, 2 usage, 3 a plan fails the step check, 4 a file is unreadable, 5 the molecule of --tp is ambiguous, unknown or impossible (plans are still made, without TP), 6 cannot write, 1 no file could be planned";

struct Args {
    files: Vec<PathBuf>,
    sample: Option<Vec<u32>>,
    polarity: Option<i8>,
    roles: Vec<(String, String)>,
    times: Vec<(String, Option<f64>)>,
    libs: Vec<PathBuf>,
    suspects: Vec<PathBuf>,
    lists: Vec<PathBuf>,
    opts: Options,
    out: Option<PathBuf>,
    json: bool,
    dry: bool,
}

fn args_of(args: Vec<String>) -> Result<Args, Outcome> {
    let usage = |m: String| Outcome::fail_error(&Error::new("err.cli.usage").with("message", m));
    let mut a = Args {
        files: vec![],
        sample: None,
        polarity: None,
        roles: vec![],
        times: vec![],
        libs: vec![],
        suspects: vec![],
        lists: vec![],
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
        let word = |it: &mut std::vec::IntoIter<String>| {
            it.next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("{x} needs a value"))
        };
        let value = |it: &mut std::vec::IntoIter<String>| word(it).map_err(usage);
        match x.as_str() {
            "--json" => a.json = true,
            "--dry-run" => a.dry = true,
            "--sample" => {
                let ids = crate::sample_select::parse(&value(&mut it)?);
                a.sample = Some(ids.map_err(|e| crate::sample_select::fail(&e))?);
            }
            "--preset" => a.opts.preset = value(&mut it)?,
            "--polarity" => {
                a.polarity = Some(facts::polarity_word(&value(&mut it)?).map_err(usage)?);
            }
            "--file-time" => a
                .times
                .push(facts::time_word(&value(&mut it)?).map_err(usage)?),
            "--file-role" => a
                .roles
                .push(facts::role_word(&value(&mut it)?).map_err(usage)?),
            "--lib" => a.libs.push(PathBuf::from(value(&mut it)?)),
            "--suspects" => a.suspects.push(PathBuf::from(value(&mut it)?)),
            "--lists" => a.lists.push(PathBuf::from(value(&mut it)?)),
            "--set" => a.opts.sets.push(value(&mut it)?),
            "--out" => a.out = Some(PathBuf::from(value(&mut it)?)),
            f if f.starts_with("--tp") => match tp_args::flag(&mut a.opts, f, || word(&mut it)) {
                Some(r) => r.map_err(usage)?,
                None => return Err(usage(format!("unknown option {f}"))),
            },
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
        for n in &g.notes {
            t += &format!("  note: {n}\n");
        }
    }
    if let Some(p) = &a.tp {
        t += &format!("tp  {}\n", p.key());
    }
    for s in &a.skipped {
        t += &format!("left out  {}  {} {}\n", s.file, s.reason, s.detail);
    }
    t
}

/// What to say when every file was left out: how many, each file with its first reason, and what the user can do.
pub(super) fn none_planned(a: &Auto) -> String {
    let mut t = format!(
        "no plan: {} of {} files left out\n",
        a.skipped.len(),
        a.files
    );
    let mut last = "";
    for s in &a.skipped {
        // sorted by file: a second reason of the same file stays in `skipped`
        if s.file == last {
            continue;
        }
        last = &s.file;
        let comma = if s.detail.is_empty() { "" } else { ", " };
        t += &format!("  {}: {}{comma}{}\n", s.file, s.reason, s.detail);
    }
    t + "Look at a file with `file items FILE`, or choose a preset with --preset\n"
}

fn write_plans(a: &Auto, dir: &Path) -> Result<(), Outcome> {
    let io = |e| Outcome::fail_error(&crate::emit::output_error(dir, e));
    std::fs::create_dir_all(dir).map_err(io)?;
    for g in &a.groups {
        // one folder per group: the plan asks for the input `samples.json`, so `flow run DIR/gN/mzflow.json --in DIR/gN` finds it
        let sub = dir.join(&g.id);
        std::fs::create_dir_all(&sub).map_err(io)?;
        let put = |name: &str, text: &str| {
            let to = sub.join(name);
            crate::emit::save(&to, text.as_bytes()).map_err(|e| Outcome::fail_error(&e))
        };
        put("mzflow.json", &mzlab_core::flow::plan_json(&g.plan))?;
        put("samples.json", &g.samples_json)?;
        // the plans of the TP option read `parent.json` as an input: it sits next to them, so `--in DIR/gN` finds it
        let adduct = g.tp.as_ref().map_or("", |t| t.adduct.as_str());
        if let Some(t) =
            a.tp.as_ref()
                .and_then(|p| parent_json(p, adduct, &a.tp_profile))
        {
            put("parent.json", &t)?;
        }
    }
    Ok(())
}

pub(crate) fn run(args: Vec<String>) -> Outcome {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome::ok(format!("{HELP}\n").into_bytes());
    }
    let mut a = match args_of(args) {
        Ok(a) => a,
        Err(o) => return o,
    };
    let (mut facts, unreadable) = match read_all(&a.files, a.sample.as_deref()) {
        Ok(x) => x,
        Err(o) => return o,
    };
    facts::answer(&mut facts, a.polarity);
    let given = facts::give_roles(&mut facts, &a.roles);
    if let Err(o) = given.and_then(|()| facts::give_times(&mut facts, &a.times)) {
        return o;
    }
    let facts: Vec<_> = facts.into_iter().map(|(_, f)| f).collect();
    for (from, to) in [
        (&a.libs, &mut a.opts.libraries),
        (&a.suspects, &mut a.opts.suspects),
        (&a.lists, &mut a.opts.lists),
    ] {
        for l in from {
            match library_of(l) {
                Ok(x) => to.push(x),
                Err(o) => return o,
            }
        }
    }
    if let Err(o) = tp_args::prepare(&mut a.opts, &a.files) {
        return o;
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
    } else if let Some(message) = selector_error(auto.tp.as_ref(), &a.opts) {
        o.code = crate::exit::SELECTOR;
        o.stderr = message;
    } else if auto.groups.iter().any(|g| !g.problems.is_empty()) {
        o = crate::flow_json::refused(o, auto.groups.iter(), &crate::flow::steps());
    }
    o
}

#[cfg(test)]
#[path = "flow_auto_edge_tests.rs"]
mod edge_tests;
#[cfg(test)]
#[path = "flow_auto_polymer_tests.rs"]
mod polymer_tests;
#[cfg(test)]
#[path = "flow_auto_rep_tests.rs"]
mod rep_tests;
#[cfg(test)]
#[path = "flow_auto_roles_tests.rs"]
mod roles_tests;
#[cfg(test)]
#[path = "flow_auto_rows_tests.rs"]
mod rows_tests;
#[cfg(test)]
#[path = "flow_auto_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "flow_auto_tp_tests.rs"]
mod tp_tests;
