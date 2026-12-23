//! `mzlab-cli flow save` and `flow open`: a run folder as one `flowpkg/1` file and back (docs/agenti/flow-package.md). The format, its checks and the answer
//! and the choice of the members are `mzlab_ops::flowpkg`, the code of the site and the app; here only the files are read and written. A folder made by `flow open` is a run folder
//! again: saved once more it gives the same bytes.

use std::path::{Path, PathBuf};

use mzlab_core::error::{Error, Result};
use mzlab_core::json::{parse, Value};
use mzlab_ops::flowpkg::folder::{self, Files};
use mzlab_ops::flowpkg::{self, Package, Part};

use super::features::samples_of;
use super::Entry;
use crate::emit::write_whole;
use crate::{extract, Outcome};

#[path = "flow_import_cmd.rs"]
mod flow_import_cmd;
pub(super) use flow_import_cmd::IMPORT;

const SAVE_HELP: &str = "mzlab-cli flow save: a finished run as one small file that opens again with its keys and decisions.

usage: mzlab-cli flow save RUNDIR --out FILE.flowpkg [--samples FILE.json] [--dry-run] [--force] [--json]

  RUNDIR       the --out folder of `flow run`, or a folder made by `flow open` (plan.json and prov.json are needed)
  --out FILE   the package; an existing one is never replaced without --force
  --samples F  the samples/1 document of the run (default: samples.json in RUNDIR or beside it, when it is the one of the run)
  --dry-run    list what the package would hold, write nothing
  --json       flowpkg-info/1: every member with its size and SHA-256, the decisions held, the inputs of the run
inside: the plan, the record, the report, the samples, every table and output the record names, and the attribution table (attrib/1) of the final
table and of each table with decisions (TABLE.attrib.json, written by `table attrib`) or identities (TABLE.identities.json), the tags
of the rows (TABLE.tags.json, written by `table tag`) and the results of SIRIUS and GNPS2 (TABLE.hits.json, written by `table attrib --return`).
Raw files, their indexes and the peaks of each file are not inside: the package keeps the name and SHA-256 of the raw files. The same folder gives the same bytes.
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

fn missing(path: &Path) -> Error {
    Error::new("err.cli.file").with("path", path.display())
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| crate::error_text::file_error(path.display(), &e))
}

fn field<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::str).unwrap_or("")
}

struct Folder<'a>(&'a Path);

impl Files for Folder<'_> {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let at = self.0.join(name);
        at.is_file().then(|| read(&at)).transpose()
    }

    fn show(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

/// The members of a run folder, with the table engine of this program; samples nobody gives are proposed from the table.
pub(super) fn gather(dir: &Path, given: Option<&Path>) -> Result<(Vec<Part>, Vec<String>)> {
    let given = given.map(read).transpose()?;
    folder::gather(&Folder(dir), given, &mut |table, samples, request| {
        let samples = match samples {
            Some(s) => s.to_string(),
            None => samples_of(None, table)?.0,
        };
        let size = table.len() as u64;
        mzlab_ops::run::table::core::attrib_json(&mut table.to_vec(), size, &samples, request)
    })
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
        let files = folder::unfold(&got)?;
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
