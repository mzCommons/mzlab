//! `mzlab-cli flow save` and `flow open`: a run folder as one `flowpkg/1` file and back (docs/agenti/flow-package.md). The format, its checks and the answer
//! are `mzlab_ops::flowpkg`, the code of the site and the app; here only the files are gathered and written. A folder made by `flow open` is a run folder
//! again: saved once more it gives the same bytes.

use std::path::{Path, PathBuf};

use mzlab_core::budget::sha256_hex;
use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, write_value, Out, Value};
use mzlab_ops::flowpkg::{self, Package, Part, Role};

use super::features::{decisions_of, samples_of, set_aside};
use super::Entry;
use crate::emit::write_whole;
use crate::{extract, Outcome};

const SAVE_HELP: &str = "mzlab-cli flow save: a finished run as one small file that opens again with its keys and decisions.

usage: mzlab-cli flow save RUNDIR --out FILE.flowpkg [--samples FILE.json] [--dry-run] [--force] [--json]

  RUNDIR       the --out folder of `flow run`, or a folder made by `flow open` (plan.json and prov.json are needed)
  --out FILE   the package; an existing one is never replaced without --force
  --samples F  the samples/1 document of the run (default: samples.json in RUNDIR or beside it, when it is the one of the run)
  --dry-run    list what the package would hold, write nothing
  --json       flowpkg-info/1: every member with its size and SHA-256, the decisions held, the inputs of the run
inside: the plan, the record, the report, the samples, every table and output the record names, and the attribution table (attrib/1) of the final
table and of each table with decisions (TABLE.attrib.json, written by `table attrib`) or identities (TABLE.identities.json), and the tags
of the rows (TABLE.tags.json, written by `table tag`). Raw files, their
indexes and the peaks of each file are not inside: the package keeps the name and SHA-256 of the raw files. The same folder gives the same bytes.
exit: 0 done; 2 usage; 3 a file of the run changed after the run or is not valid; 4 RUNDIR or a needed file is missing; 6 the package exists (no --force) or cannot be written

example: mzlab-cli flow save run --out result.flowpkg --json";

const OPEN_HELP: &str = "mzlab-cli flow open: check a package of `flow save`, tell what it holds, and write it out as a run folder.

usage: mzlab-cli flow open FILE.flowpkg [--out DIR] [--in PATH...] [--force] [--json]

  --out DIR  write the run folder there (created if missing); an existing file is never replaced without --force. Without --out nothing is written
  --in PATH  raw files, or folders that hold them: each input of the run is linked to the file with its SHA-256, whatever its name
  --json     flowpkg-info/1: the members, the decisions held, `linked` of each input and `traces` (all, some, none: the raw files at hand)
Everything opens without the raw files; only the traces need them. `flow tables`, `flow report`, `table attrib` and `flow save` work on DIR.
exit: 0 done; 2 usage; 3 the package is damaged or not valid; 4 FILE or a PATH is missing; 6 a file exists (no --force) or cannot be written

example: mzlab-cli flow open result.flowpkg --out again --in data --json";

pub(super) const SAVE: Entry = Entry::new(
    "flow save",
    "mzlab-cli flow save RUNDIR --out FILE [--samples F] [--dry-run] [--force]   run to one file",
    save,
)
.schema("flowpkg-info/1")
.exits(&[0, 2, 3, 4, 6]);

pub(super) const OPEN: Entry = Entry::new(
    "flow open",
    "mzlab-cli flow open FILE [--out DIR] [--in PATH...] [--force]   saved run",
    open,
)
.schema("flowpkg-info/1")
.exits(&[0, 2, 3, 4, 6]);

/// Scans and what is made again from them: big, and of no use without the raw files.
const NOT_KEPT: [&str; 4] = ["raw", "mzml", "mzidx", "peaks"];

fn missing(path: &Path) -> Error {
    Error::new("err.cli.file").with("path", path.display())
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| crate::error_text::file_error(path.display(), &e))
}

fn optional(path: &Path) -> Result<Option<Vec<u8>>> {
    if path.is_file() {
        read(path).map(Some)
    } else {
        Ok(None)
    }
}

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::str).unwrap_or("")
}

fn part(role: Role, name: &str, bytes: Vec<u8>) -> Part {
    Part {
        role,
        name: name.to_string(),
        bytes,
    }
}

/// The `samples/1` of the run: the given file, else `samples.json` in the folder, else the one beside it if the record has its SHA-256.
fn samples(dir: &Path, given: Option<&Path>, prov: &Value) -> Result<Option<Vec<u8>>> {
    if let Some(p) = given {
        return read(p).map(Some);
    }
    if let Some(b) = optional(&dir.join("samples.json"))? {
        return Ok(Some(b));
    }
    let entities = prov.get("entity").map_or(&[][..], Value::entries);
    for (key, e) in entities {
        let Some(name) = key
            .strip_prefix("file:")
            .filter(|_| field(e, "type") == "samples")
        else {
            continue;
        };
        for at in [dir.join(name), dir.join("..").join(name)] {
            if let Some(b) = optional(&at)?.filter(|b| sha256_hex(b) == field(e, "sha256")) {
                return Ok(Some(b));
            }
        }
    }
    Ok(None)
}

/// The `attrib/1` of a table, built by the engine from the decisions and the identities kept beside it.
fn attribution(
    dir: &Path,
    table: &Part,
    samples: Option<&[u8]>,
    notes: &mut Vec<String>,
) -> Result<Part> {
    let at = dir.join(&table.name);
    let text = |b: Vec<u8>| String::from_utf8(b).map_err(|_| Error::new("err.attrib.read"));
    let decisions = optional(&at.with_extension("attrib.json"))?.map_or(Ok(String::new()), text)?;
    let mut req = Out::default();
    req.raw("{\"op\":\"build\",\"decisions\":").str(&decisions);
    if let Some(b) = optional(&at.with_extension("identities.json"))? {
        let list = parse(&b).map_err(|_| Error::new("err.attrib.read"))?;
        write_value(req.raw(",\"identities\":"), &list);
    }
    req.raw("}");
    let samples = match samples {
        Some(b) => text(b.to_vec())?,
        None => samples_of(None, &table.bytes)?.0,
    };
    let doc = mzlab_ops::run::table::core::attrib_json(
        &mut table.bytes.clone(),
        table.bytes.len() as u64,
        &samples,
        &req.0,
    )?;
    let aside = set_aside(&doc);
    if aside > 0 {
        notes.push(format!(
            "left out: {aside} decision(s) of {}, made on another evidence of their rows",
            table.name
        ));
    }
    let stem = table.name.trim_end_matches(".mzfeat");
    Ok(part(
        Role::Attrib,
        &format!("{stem}.json"),
        doc.into_bytes(),
    ))
}

/// The members of a run folder, and the outputs of the run that stay out with the reason.
fn gather(dir: &Path, given: Option<&Path>) -> Result<(Vec<Part>, Vec<String>)> {
    let need = |name: &str| read(&dir.join(name));
    let (plan, prov) = (need("plan.json")?, need("prov.json")?);
    let json = |b: &[u8]| parse(b).map_err(|_| Error::new("err.flow.json"));
    let (plan_doc, doc) = (json(&plan)?, json(&prov)?);
    let mut notes = Vec::new();
    let mut parts = vec![part(Role::Plan, "", plan), part(Role::Prov, "", prov)];
    if let Some(b) = optional(&dir.join("report.json"))? {
        parts.push(part(Role::Report, "", b));
    }
    let samples = samples(dir, given, &doc)?;
    let mut last = None;
    for (key, e) in doc.get("entity").map_or(&[][..], Value::entries) {
        let (name, kind) = (field(e, "label"), field(e, "type"));
        if key.starts_with("file:") || NOT_KEPT.contains(&kind) {
            continue;
        }
        let at = dir.join(name);
        if !mzlab_core::pack::safe_path(name) || name.contains('/') || !at.is_file() {
            notes.push(format!(
                "left out: {name} ({key}) is not a file of the run folder"
            ));
            continue;
        }
        let bytes = read(&at)?;
        if sha256_hex(&bytes) != field(e, "sha256") {
            return Err(Error::new("err.pack.flowChanged").with("path", at.display()));
        }
        // `tp.filter` calls its JSON marks a table, and the table of `tp.link` has the kind `tp`: what opens as a feature table is told by its extension
        let role = if matches!(kind, "table" | "tp") && name.ends_with(".mzfeat") {
            let marked = key.split('.').next() == plan_doc.get("final_table").and_then(Value::str);
            if marked || !matches!(last, Some((_, true))) {
                last = Some((parts.len(), marked));
            }
            Role::Table
        } else {
            Role::Output
        };
        parts.push(part(role, name, bytes));
    }
    let shown = |i: usize, t: &Part| {
        let at = dir.join(&t.name);
        last.is_some_and(|l| l.0 == i)
            || at.with_extension("attrib.json").is_file()
            || at.with_extension("identities.json").is_file()
    };
    let documents: Result<Vec<Part>> = parts
        .iter()
        .enumerate()
        .filter(|(i, t)| t.role == Role::Table && shown(*i, t))
        .map(|(_, t)| attribution(dir, t, samples.as_deref(), &mut notes))
        .collect();
    let mut beside = documents?;
    for t in parts.iter().filter(|t| t.role == Role::Table) {
        if let Some(b) = optional(&dir.join(&t.name).with_extension("tags.json"))? {
            let stem = t.name.trim_end_matches(".mzfeat");
            beside.push(part(Role::Tags, &format!("{stem}.json"), b));
        }
    }
    parts.extend(beside);
    match samples {
        Some(b) => parts.push(part(Role::Samples, "", b)),
        None => notes.push("no samples/1 of the run found: give it with --samples".into()),
    }
    Ok((parts, notes))
}

/// The answer of both commands: `flowpkg-info/1`, or one line per member.
fn answer(got: &Package, have: &[String], json: bool) -> Result<Vec<u8>> {
    let info = got.info(have);
    if json {
        return Ok(info.into_bytes());
    }
    let v = parse(info.as_bytes())?;
    let mut t = String::new();
    for p in &got.parts {
        t += &format!("{}  {} bytes\n", p.path(), p.bytes.len());
    }
    let n = v.get("decisions").and_then(Value::f64).unwrap_or(0.0);
    t += &format!(
        "decisions: {n}\nraw files at hand: {}\n",
        field(&v, "traces")
    );
    Ok(t.into_bytes())
}

fn exists(path: &Path, count: usize) -> Error {
    Error::new("err.pack.exists")
        .with("path", path.display())
        .with("count", count)
}

fn put(path: &Path, bytes: &[u8]) -> Result<()> {
    write_whole(path, bytes)
        .map_err(|e| Error::new("err.cli.out").with("path", format!("{}: {e}", path.display())))
}

fn finish(done: Result<(Vec<u8>, Vec<String>)>) -> Outcome {
    match done {
        Ok((text, notes)) => {
            let mut o = Outcome::ok(text);
            o.stderr = notes.iter().map(|n| format!("note: {n}\n")).collect();
            o
        }
        Err(e) => Outcome::fail_error(&e),
    }
}

/// `flow save`.
fn save(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match extract::parse(args, &["--out", "--samples"], &["--dry-run", "--force"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{SAVE_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let ([dir], Some(out)) = (&p.pos[..], p.out()) else {
        return Outcome::fail("flow save needs one run folder and --out FILE");
    };
    let (dir, dry) = (Path::new(dir), p.flag("--dry-run"));
    let work = || {
        if !dir.is_dir() {
            return Err(missing(dir));
        }
        if out.exists() && !p.flag("--force") && !dry {
            return Err(exists(&out, 1));
        }
        let (parts, mut notes) = gather(dir, p.get("--samples").map(Path::new))?;
        let bytes = flowpkg::write(parts)?;
        let text = answer(&flowpkg::read(&bytes)?, &[], json)?;
        if dry {
            notes.push(format!("dry run: {} bytes, nothing written", bytes.len()));
        } else {
            put(&out, &bytes)?;
            notes.push(format!("wrote {} ({} bytes)", out.display(), bytes.len()));
        }
        Ok((text, notes))
    };
    finish(work())
}

/// The names and bytes of the run folder of a package. The attribution table is given back as what it was made from: its decisions and its identities.
fn folder(got: &Package) -> Result<Vec<(String, Vec<u8>)>> {
    let mut out = Vec::new();
    for p in &got.parts {
        if p.role == Role::Tags {
            let stem = p.name.trim_end_matches(".json");
            out.push((format!("{stem}.tags.json"), p.bytes.clone()));
            continue;
        }
        if p.role != Role::Attrib {
            let path = p.path();
            let name = path.rsplit('/').next().unwrap_or(&path);
            out.push((name.to_string(), p.bytes.clone()));
            continue;
        }
        let stem = p.name.trim_end_matches(".json");
        let bad = || Error::new("err.attrib.read");
        let text = std::str::from_utf8(&p.bytes).map_err(|_| bad())?;
        let doc = parse(&p.bytes).map_err(|_| bad())?;
        let held = doc.get("decisions").and_then(|d| d.get("decisions"));
        if held.is_some_and(|d| !d.arr().is_empty()) {
            out.push((
                format!("{stem}.attrib.json"),
                decisions_of(text)?.into_bytes(),
            ));
        }
        if let Some(list) = identities(&doc) {
            out.push((format!("{stem}.identities.json"), list.into_bytes()));
        }
    }
    let names = out.iter().map(|f| f.0.as_str());
    mzlab_core::pack::refuse_duplicates(names)?;
    Ok(out)
}

/// The rows somebody identified, as the list `table attrib --identities` reads; `None` when there is none.
fn identities(doc: &Value) -> Option<String> {
    let known = |r: &&Value| {
        let named = !matches!(field(r, "name"), "" | "Unknown");
        let more = r.get("alternatives").is_some_and(|a| !a.arr().is_empty());
        named || more || !field(r, "level").is_empty() || !field(r, "polarity").is_empty()
    };
    let rows = doc.get("rows").map_or(&[][..], Value::arr);
    let mut o = Out::default();
    for (n, r) in rows.iter().filter(known).enumerate() {
        o.raw(if n > 0 { ",{\"id\":" } else { "[{\"id\":" });
        write_value(&mut o, r.get("id")?);
        for key in ["level", "name", "polarity"] {
            let word = field(r, key);
            // the engine writes Unknown for a row without a name
            let word = if word == "Unknown" { "" } else { word };
            o.raw(",").str(key).raw(":").str(word);
        }
        write_value(o.raw(",\"alternatives\":"), r.get("alternatives")?);
        o.raw("}");
    }
    (!o.0.is_empty()).then(|| o.0 + "]\n")
}

/// The SHA-256 of the files given with `--in`; a folder gives the files in it whose name or size is one of the run's inputs.
fn at_hand(paths: &[&str], got: &Package) -> Result<Vec<String>> {
    let mut files: Vec<PathBuf> = Vec::new();
    for p in paths.iter().map(Path::new) {
        if p.is_file() {
            files.push(p.to_path_buf());
            continue;
        }
        let list = std::fs::read_dir(p).map_err(|_| missing(p))?;
        let wanted = |f: &PathBuf| {
            let size = std::fs::metadata(f).map(|m| m.len()).ok();
            got.inputs
                .iter()
                .any(|i| i.bytes.is_none() || i.bytes == size)
        };
        let found = list.flatten().map(|e| e.path());
        files.extend(found.filter(|f| f.is_file()).filter(wanted));
    }
    files
        .iter()
        .map(|f| {
            std::fs::File::open(f)
                .and_then(mzlab_core::budget::sha256_hex_read)
                .map_err(|_| missing(f))
        })
        .collect()
}

/// `flow open`.
fn open(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match extract::parse(args, &["--out", "--in"], &["--force"]) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{OPEN_HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [file] = &p.pos[..] else {
        return Outcome::fail("flow open needs one package");
    };
    let work = || {
        let got = flowpkg::read(&read(Path::new(file))?)?;
        let text = answer(&got, &at_hand(&p.all("--in"), &got)?, json)?;
        let Some(dir) = p.out() else {
            return Ok((text, Vec::new()));
        };
        let files = folder(&got)?;
        let mut old = files.iter().map(|f| dir.join(&f.0)).filter(|f| f.exists());
        if let (Some(first), false) = (old.next(), p.flag("--force")) {
            return Err(exists(&first, 1 + old.count()));
        }
        std::fs::create_dir_all(&dir).map_err(|e| {
            Error::new("err.cli.out").with("path", format!("{}: {e}", dir.display()))
        })?;
        for (name, bytes) in &files {
            put(&dir.join(name), bytes)?;
        }
        let note = format!("wrote {} files into {}", files.len(), dir.display());
        Ok((text, vec![note]))
    };
    finish(work())
}

#[cfg(test)]
#[path = "flow_package_cmd_tests.rs"]
mod tests;
