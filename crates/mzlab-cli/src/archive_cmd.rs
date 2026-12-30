//! `mzlab-cli flow archive RUNDIR --out FILE.zip`: one ZIP per finished run that a person can read without mzLab (docs/agenti/archive.md). The
//! ZIP stream is `mzlab_core::pack` (stored entries, fixed date, ZIP64), the mzML come from the one converter or get an index (`mzmlwrite::reindex`),
//! the tables from the page's export; this file orders the members, hashes them and writes the archive under a temporary name.

use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use mzlab_core::budget::{sha256_hex, sha256_hex_read};
use mzlab_core::error::Error;
use mzlab_core::pack::{self, Options, PartSink};

#[path = "archive_gather.rs"]
pub(crate) mod gather;
#[path = "archive_text.rs"]
mod text;
#[path = "archive_vendor.rs"]
mod vendor;

use crate::pack_cmd::{out_err, with_log};
use crate::Outcome;
use gather::{partial, Body, Gather, Member};

pub const HELP: &str = "mzlab-cli flow archive: one ZIP of a finished run that can be read without mzLab.

usage: mzlab-cli flow archive RUNDIR --out FILE.zip [--in FILE|FOLDER...] [--vendor] [--dry-run] [--force] [--json]

  RUNDIR       the --out folder of `flow run` (plan.json and prov.json are needed)
  --out FILE   the archive; an existing one is never replaced without --force
  --in PATH    where the plan's inputs are, as for `flow run`; default the folder that holds RUNDIR
  --vendor     also keep each converted input's original files (.wiff + .wiff.scan, .d, .raw, ...) as they are, under inputs/vendor/
  --dry-run    list what the archive would hold and what it would leave out, write nothing (no conversion, no hash)
inside: README.txt (what each file is, its standard, how to check it), MANIFEST.sha256 (`sha256sum -c`), inputs/ (mass spectra as
indexed mzML: converted by `file convert`, or an mzML given an index, its <mzML> element unchanged), tables/ (each .mzfeat as CSV and mzTab-M),
run/ (the run folder's files; its subfolders are left out) and schemas/ (every JSON schema). The same run folder gives the same bytes.
exit: 0 done; 1 written, but an input or table is left out (left_out says why); 2 usage; 3 plan.json or prov.json is not JSON;
4 RUNDIR, plan.json or prov.json missing; 6 the archive exists (no --force) or cannot be written; 8 a file changed while it was archived

example: mzlab-cli flow archive run --in data --out thesis-run.zip --json";

/// The archive file, written whole under a temporary name.
struct One(BufWriter<File>);

impl PartSink for One {
    fn put(&mut self, _: usize, bytes: &[u8]) -> Result<(), Error> {
        self.0.write_all(bytes).map_err(out_err)
    }
}

fn need_json(dir: &Path, name: &str) -> Result<mzlab_core::json::Value, Error> {
    let p = dir.join(name);
    let b = fs::read(&p).map_err(|_| Error::new("err.cli.file").with("path", p.display()))?;
    mzlab_core::json::parse(&b).map_err(|_| Error::new("err.flow.json"))
}

fn hash_of(m: &Member) -> Result<String, Error> {
    match &m.body {
        Body::Mem(b) => Ok(sha256_hex(b)),
        Body::File(p) => File::open(p)
            .and_then(sha256_hex_read)
            .map_err(|_| Error::new("err.cli.file").with("path", p.display())),
    }
}

fn mem(path: &str, b: Vec<u8>) -> Member {
    Member {
        path: path.into(),
        kind: "text",
        size: Some(b.len() as u64),
        body: Body::Mem(b),
        from: None,
        note: None,
    }
}

/// Only clean up a directory we created exclusively. A previous run's files may still be in use.
struct Workspace(PathBuf);

impl Workspace {
    fn create(at: &Path, name: &str) -> std::io::Result<Self> {
        fs::create_dir_all(at)?;
        let base = format!(".{name}.mzarchive-work");
        let mut path = at.join(&base);
        for n in 1..=100 {
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    path = at.join(format!("{base}.{n}"));
                }
                Err(e) => return Err(e),
            }
        }
        Err(std::io::ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `flow archive`.
pub fn run(args: Vec<String>) -> Outcome {
    let json = args.iter().any(|a| a == "--json");
    let p = match crate::extract::parse(
        args,
        &["--out", "--in"],
        &["--dry-run", "--force", "--vendor"],
    ) {
        Ok(Some(p)) => p,
        Ok(None) => return Outcome::ok(format!("{HELP}\n").into_bytes()),
        Err(e) => return Outcome::fail(&e),
    };
    let [dir] = &p.pos[..] else {
        return Outcome::fail("flow archive needs one run folder");
    };
    let Some(out) = p.get("--out").map(PathBuf::from) else {
        return Outcome::fail("flow archive needs --out FILE.zip");
    };
    let name = match out.file_name().and_then(|n| n.to_str()) {
        Some(n) if pack::safe_path(n) => n.to_string(),
        _ => return Outcome::fail("--out must name a file"),
    };
    let (dry, force) = (p.flag("--dry-run"), p.flag("--force"));
    let dir = Path::new(dir);
    if !dir.is_dir() {
        return Outcome::fail_error(&Error::new("err.cli.file").with("path", dir.display()));
    }
    let (plan, _prov) =
        match need_json(dir, "plan.json").and_then(|a| Ok((a, need_json(dir, "prov.json")?))) {
            Ok(v) => v,
            Err(e) => return Outcome::fail_error(&e),
        };
    if out.exists() && !force && !dry {
        let e = Error::new("err.pack.exists")
            .with("path", out.display())
            .with("count", 1);
        return Outcome::fail_error(&e);
    }
    let at = out
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = if dry {
        None
    } else {
        match Workspace::create(at, &name) {
            Ok(dir) => Some(dir),
            Err(e) => return Outcome::fail_error(&crate::emit::output_error(&out, e)),
        }
    };
    let mut g = Gather {
        dir,
        ins: p.all("--in").into_iter().map(PathBuf::from).collect(),
        work: work.as_ref().map(|w| w.0.clone()).unwrap_or_default(),
        skip: out.canonicalize().ok(),
        dry,
        vendor: p.flag("--vendor"),
        members: Vec::new(),
        left: Vec::new(),
        log: String::new(),
    };
    let o = archive(&mut g, &plan, (&out, &name), json);
    with_log(o, std::mem::take(&mut g.log))
}

fn archive(
    g: &mut Gather,
    plan: &mzlab_core::json::Value,
    (out, name): (&Path, &str),
    json: bool,
) -> Outcome {
    let run = match g.run_files() {
        Ok(r) => r,
        Err(e) => return Outcome::fail(&e),
    };
    let samples = g.inputs(plan);
    g.tables(&run, samples.as_deref());
    g.schemas();
    let mut members = std::mem::take(&mut g.members);
    members.sort_by(|a, b| a.path.cmp(&b.path));
    let readme = text::readme(&members, &g.left, &crate::citation::text());
    let code = if g.left.iter().any(partial) { 1 } else { 0 };
    let body = if g.dry {
        Ok(planned(g, readme, members, name, json))
    } else {
        written(g, readme, members, (out, name), json)
    };
    match body {
        Ok(b) => Outcome {
            code,
            ..Outcome::ok(b.into_bytes())
        },
        Err(e) => Outcome::fail_error(&e),
    }
}

/// The answer of a dry run: the members with the sizes known now, no hash.
fn planned(
    g: &mut Gather,
    readme: Vec<u8>,
    members: Vec<Member>,
    name: &str,
    json: bool,
) -> String {
    // the manifest's size is known from the paths: one line of 64 + 2 + path + 1 bytes each
    let lines: usize =
        members.iter().map(|m| m.path.len() + 67).sum::<usize>() + "README.txt".len() + 67;
    let mut all = vec![
        mem("README.txt", readme),
        mem("MANIFEST.sha256", Vec::new()),
    ];
    all[1].size = Some(lines as u64);
    all.extend(members);
    let hashes = vec![None; all.len()];
    g.log += &format!("dry run: {} files planned, nothing written\n", all.len());
    if json {
        text::doc(true, name, None, &all, &hashes, &g.left)
    } else {
        format!("would archive {} files into {name}\n", all.len())
    }
}

/// Hashes every member, writes the manifest and the archive; the answer of a real run.
fn written(
    g: &mut Gather,
    readme: Vec<u8>,
    members: Vec<Member>,
    (out, name): (&Path, &str),
    json: bool,
) -> Result<String, Error> {
    let mut rows = vec![("README.txt".to_string(), sha256_hex(&readme))];
    for m in &members {
        rows.push((m.path.clone(), hash_of(m)?));
    }
    let manifest = text::manifest(&rows);
    let mut hashes = vec![Some(rows[0].1.clone()), Some(sha256_hex(&manifest))];
    hashes.extend(rows.iter().skip(1).map(|r| Some(r.1.clone())));
    let mut all = vec![mem("README.txt", readme), mem("MANIFEST.sha256", manifest)];
    all.extend(members);
    let (bytes, sha) = write(&all, &hashes, out, name, &g.work)?;
    g.log += &format!(
        "wrote {} ({} files, {bytes} bytes)\n",
        out.display(),
        all.len()
    );
    Ok(if json {
        text::doc(false, name, Some((bytes, &sha)), &all, &hashes, &g.left)
    } else {
        format!(
            "archived {} files into {name}: {bytes} bytes, SHA-256 {sha}\n",
            all.len()
        )
    })
}

/// The ZIP of `all` at `out` (temporary name, moved into place when whole); each member's bytes must hash as listed. Answers size and SHA-256.
fn write(
    all: &[Member],
    hashes: &[Option<String>],
    out: &Path,
    name: &str,
    work: &Path,
) -> Result<(u64, String), Error> {
    let list: Vec<(String, u64)> = all
        .iter()
        .map(|m| (m.path.clone(), m.size.unwrap_or(0)))
        .collect();
    let o = Options {
        name: name.to_string(),
        part_size: u64::MAX,
        zip64_at: mzlab_core::zipstream::ZIP64_AT,
    };
    pack::check_files(&list, &o)?;
    let tmp = work.join("archive.zip");
    let f = File::create_new(&tmp).map_err(|e| crate::emit::output_error(out, e))?;
    let mut sink = One(BufWriter::with_capacity(1 << 20, f));
    let mut open = |i: usize| -> Result<Box<dyn Read>, Error> {
        match &all[i].body {
            Body::Mem(b) => Ok(Box::new(std::io::Cursor::new(b.clone()))),
            Body::File(p) => File::open(p)
                .map(|f| Box::new(f) as Box<dyn Read>)
                .map_err(|_| Error::new("err.cli.file").with("path", p.display())),
        }
    };
    let done = pack::pack(&list, &mut open, &mut sink, &o).and_then(|m| {
        sink.0.flush().map_err(out_err)?;
        sink.0.get_ref().sync_all().map_err(out_err)?;
        // a file rewritten between its hash and its copy has the same size but other bytes: refused like one that grew
        match m
            .files
            .iter()
            .zip(hashes)
            .find(|(f, h)| h.as_deref() != Some(f.sha256.as_str()))
        {
            Some((f, _)) => Err(Error::new("err.pack.growing").with("path", &f.path)),
            None => Ok(()),
        }
    });
    drop(sink);
    let moved = done.and_then(|()| {
        // it replaces an older archive, on Windows too: that one is never removed first
        rename_retry(&tmp, out).map_err(out_err)
    });
    if let Err(e) = moved {
        if e.key != "err.run.output" {
            return Err(e);
        }
        let detail = e.params.into_iter().next().map_or(String::new(), |p| p.1);
        return Err(Error::new("err.cli.out")
            .with("path", out.display())
            .with("detail", detail));
    }
    let size = fs::metadata(out).map_err(out_err)?.len();
    let sha = File::open(out).and_then(sha256_hex_read).map_err(out_err)?;
    Ok((size, sha))
}

#[cfg(test)]
#[path = "archive_cmd_tests.rs"]
mod tests;

/// `fs::rename`, tried again for up to 2 s on Windows: a virus scanner or the search indexer holds a file just written for a moment, and the rename then fails with
/// "used by another process" (os error 32); anywhere else the first error is final.
fn rename_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::rename(from, to) {
            Err(e) if cfg!(windows) && e.raw_os_error() == Some(32) && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            r => return r,
        }
    }
}
