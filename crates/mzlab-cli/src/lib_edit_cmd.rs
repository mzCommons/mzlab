//! `mzlab-cli lib edit`: checks, corrects, filters and cleans an MSP library, takes the duplicates out and writes it again (`msp-edit/1`).
//! The options are a plan (JSON) for the engine of the editor of the site and the app (`mzlab_lib::mspedit`), so the bytes agree.

use mzlab_core::error::Error;
use mzlab_lib::error::to_core;
use mzlab_lib::mspedit::MspDoc;
use serde_json::{json, Map, Value};

use crate::extract::{self, Parsed};
use crate::Outcome;

pub const HELP: &str = "mzlab-cli lib edit: check an MSP library, correct it, filter it, take the duplicates out and write it again. The answer (msp-edit/1) is on the standard output:
`records`, `kept`, `changed`, `removed` (by reason), `issues` (what is still wrong, by kind) and `rows`, one per record with `status`, `issues` and every `change` with its reason.
Without --out nothing is written: that is the check. FILE is never changed. A record that nothing touches keeps its lines, with the fields mzLab does not know.

usage: mzlab-cli lib edit FILE.msp [--out PATH] [--fix] [--duplicates [--similarity N]] [--edit RECORD:FIELD=VALUE...] [--drop N,N] [--polarity positive|negative]
         [--name TEXT] [--adduct A...] [--mz LO,HI] [--need FIELD,FIELD] [--min-peaks N] [--min-rel PCT] [--max-peaks N] [--plan PLAN.json|-] [--rows KIND] [--limit N]

  --out PATH        the corrected library (.msp), never FILE itself
  --fix             the corrections that leave no doubt: peak order and count, decimal commas, a missing polarity (from the adduct), a missing precursor (from formula and adduct)
  --duplicates      leave out a record that repeats a better one: same compound (InChIKey, else name), adduct, polarity, collision energy and precursor, and a like spectrum
  --similarity N    the least entropy similarity of two duplicates, 0 to 1 (default 0.95)
  --edit R:F=V      set a field of record R (its number in `rows`); an empty V removes it. Fields: name, precursor, adduct, polarity, ce, rt, formula, inchikey, smiles, instrument, comment
  --drop N,N        leave these records out
  --polarity P      keep only the records of this polarity
  --name TEXT       keep only the records with this text in the name
  --adduct A        keep only the records with this adduct; repeat it for more
  --mz LO,HI        keep only the records with a precursor in this range
  --need F,F        keep only the records that have a value in all these fields
  --min-peaks N     keep only the records with at least N peaks
  --min-rel PCT     leave out the peaks below PCT % of the strongest
  --max-peaks N     keep the N strongest peaks
  --plan FILE       the same as JSON (`mzlab-cli schema show msp-edit-1.json`); the options given beside it win
  --rows KIND       the rows to list: all (default), issues, changed, removed, none
  --limit N         list N rows at most (default all)
exit codes: 0 done (also when records are left out or still have issues), 2 usage, 4 FILE is missing or not an MSP library, 6 --out not writable";

const VALUES: &[&str] = &[
    "--out",
    "--similarity",
    "--edit",
    "--drop",
    "--polarity",
    "--name",
    "--adduct",
    "--mz",
    "--need",
    "--min-peaks",
    "--min-rel",
    "--max-peaks",
    "--plan",
    "--rows",
    "--limit",
];
const FLAGS: &[&str] = &["--fix", "--duplicates"];

pub fn run(args: Vec<String>) -> Outcome {
    let p = match extract::parse(args, VALUES, FLAGS) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [file] = p.pos.as_slice() else {
        return Outcome::fail("lib edit takes one FILE.msp");
    };
    let plan = match plan_of(&p) {
        Ok(v) => v,
        Err(e) => return Outcome::fail(&e),
    };
    let out = p.out();
    let same = |o: &std::path::Path| match (o.canonicalize(), std::fs::canonicalize(file)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if out.as_deref().is_some_and(same) {
        return Outcome::fail(
            "--out is FILE itself: give another name, the library is never written over",
        );
    }
    let Ok(data) = std::fs::read(file) else {
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", file));
    };
    let done = MspDoc::read(file, &data).and_then(|d| d.run(&plan.to_string()));
    let done = match done {
        Ok(d) => d,
        Err(e) => return Outcome::fail_error(&to_core(e)),
    };
    if let Some(o) = &out
        && let Err(e) = crate::emit::save(o, done.msp.as_bytes())
    {
        return Outcome::fail_error(&e);
    }
    Outcome::ok(format!("{}\n", done.json).into_bytes())
}

/// The plan of `--plan` with the options written over it.
fn plan_of(p: &Parsed) -> Result<Value, String> {
    let mut plan = match p.get("--plan") {
        None => Map::new(),
        Some(f) => {
            let text = crate::emit::text_in(f)?;
            match serde_json::from_str(&text) {
                Ok(Value::Object(o)) => o,
                _ => return Err(format!("--plan {f} is not a JSON object")),
            }
        }
    };
    if p.flag("--fix") {
        plan.insert("fix".into(), true.into());
    }
    if p.flag("--duplicates") || p.get("--similarity").is_some() {
        plan.insert(
            "duplicates".into(),
            json!(p.num("--similarity")?.unwrap_or(0.95)),
        );
    }
    let edits = p.all("--edit");
    if !edits.is_empty() {
        let list = edits.iter().map(|e| edit(e)).collect::<Result<_, _>>()?;
        plan.insert("set".into(), Value::Array(list));
    }
    if let Some(v) = p.get("--drop") {
        plan.insert("drop".into(), numbers::<u64>(v, "--drop")?);
    }
    let mut filter = Vec::new();
    for (o, k) in [("--polarity", "polarity"), ("--name", "text")] {
        filter.extend(p.get(o).map(|v| (k, json!(v))));
    }
    if !p.all("--adduct").is_empty() {
        filter.push(("adducts", json!(p.all("--adduct"))));
    }
    if let Some(v) = p.get("--mz") {
        filter.push(("mz", numbers::<f64>(v, "--mz")?));
    }
    if let Some(v) = p.get("--need") {
        filter.push(("need", v.split(',').map(str::trim).collect()));
    }
    filter.extend(whole(p, "--min-peaks")?.map(|v| ("min_peaks", v)));
    put(&mut plan, "filter", filter)?;
    let mut peaks = Vec::new();
    peaks.extend(p.num("--min-rel")?.map(|v| ("min_rel", json!(v))));
    peaks.extend(whole(p, "--max-peaks")?.map(|v| ("max", v)));
    put(&mut plan, "peaks", peaks)?;
    let mut rows = Vec::new();
    rows.extend(p.get("--rows").map(|v| ("show", json!(v))));
    rows.extend(whole(p, "--limit")?.map(|v| ("n", v)));
    put(&mut plan, "rows", rows)?;
    Ok(Value::Object(plan))
}

/// Writes members into the object `part` of the plan.
fn put(plan: &mut Map<String, Value>, part: &str, with: Vec<(&str, Value)>) -> Result<(), String> {
    if with.is_empty() {
        return Ok(());
    }
    let o = plan
        .entry(part)
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(format!("`{part}` of the plan is not an object"))?;
    o.extend(with.into_iter().map(|(k, v)| (k.to_string(), v)));
    Ok(())
}

fn whole(p: &Parsed, option: &str) -> Result<Option<Value>, String> {
    p.get(option)
        .map(|v| {
            v.parse::<u32>()
                .map(Value::from)
                .map_err(|_| format!("{option} needs a whole number"))
        })
        .transpose()
}

fn numbers<T: std::str::FromStr + Into<Value>>(v: &str, option: &str) -> Result<Value, String> {
    v.split(',')
        .map(|x| x.trim().parse::<T>().map(Into::into))
        .collect::<Result<Vec<Value>, _>>()
        .map(Value::Array)
        .map_err(|_| format!("{option} needs numbers with a comma between them"))
}

/// `RECORD:FIELD=VALUE`.
fn edit(text: &str) -> Result<Value, String> {
    text.split_once(':')
        .and_then(|(r, rest)| {
            let (field, value) = rest.split_once('=')?;
            let record: u64 = r.trim().parse().ok()?;
            Some(json!({"record": record, "field": field.trim(), "value": value.trim()}))
        })
        .ok_or(format!("--edit {text}: write it as RECORD:FIELD=VALUE"))
}

#[cfg(test)]
#[path = "lib_edit_cmd_tests.rs"]
mod tests;
