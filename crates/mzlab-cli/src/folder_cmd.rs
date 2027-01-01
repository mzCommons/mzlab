//! `mzlab-cli file list DIR --json`: what «Open folder» lists in a pointed folder (`folder/1`). ONE scan for the CLI and the desktop app (the site's twin is
//! `CartPP.collect` in `mzlab/web/cartella-puntata.js`, proved equal on a synthetic tree by `tests/test_cartella_puntata.py`): the compatible files, plus the
//! directory-based formats the drop path reads (`CartCarica.load`): Agilent `.D` / Bruker `.d` folders Waters `.raw` folders (with a `_FUNCnnn.DAT`) and Bruker flex samples.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use mzlab_core::json::Out;
use mzlab_core::runfolder::waters_run;

use crate::Outcome;

#[path = "batch_order.rs"]
pub mod batch_order;

pub const MAX_DEPTH: usize = 3;
pub const CAP: usize = 3000;

pub const HELP: &str = "mzlab-cli file list: what \"Open folder\" of the page and the app lists in a folder (folder/1), as JSON.

usage: mzlab-cli file list DIR [--json] [--out PATH]

  --json         the only format (accepted so that the command reads like the others)
  --out PATH     write there instead of the standard output

The answer is {\"schema\":\"folder/1\", \"root\", \"max_depth\", \"cap\", \"truncated\", \"items\": [{path, name, dir, kind, bundle, members, size, mtime}]},
items in path order except that BatchLog.csv orders the .d runs of an Agilent .b folder. kind: data (run files from the reader registry and the folders below), method (.dam .exp .lcm), library (.msp .msl .mgf .mzlib .jsonl .ndjson), table (.csv .tsv),
scan (a .wiff.scan, an .ibd, the .MSScan.bin of a .dx or the .raw of an Axima, listed beside its .wiff, .imzML, .dx or .run). bundle: null for a file; \"d\" for an Agilent .D or Bruker .d folder (any folder called *.d, whole or not: the
loader says what is missing), \"waters-raw\" for a *.raw folder that holds a _FUNCnnn.DAT, \"bruker-flex\" for a MALDI sample (a folder of spots such as 0_B1); members = files inside a bundle (null for a file); size = bytes of
the file or of all the members; mtime in ms since 1970 (latest member). Hidden names are skipped; depth 3, at most 3000 items (truncated tells).
A bundle is one row and is not entered. Exit codes: 0 done; 2 usage; 4 DIR missing or not a folder.";

/// One row of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// path relative to the folder, with `/`
    pub path: String,
    pub name: String,
    /// folder of the item relative to the root, empty or ending with `/`
    pub dir: String,
    pub kind: &'static str,
    /// `Some("d")`, `Some("waters-raw")` or `Some("bruker-flex")` for a directory-based format
    pub bundle: Option<&'static str>,
    pub members: Option<u64>,
    pub size: u64,
    pub mtime: u64,
}

impl Item {
    /// The row as a JSON object (stable key order).
    pub fn to_json(&self) -> String {
        let mut o = Out(String::new());
        o.raw("{\"path\":").str(&self.path);
        o.raw(",\"name\":").str(&self.name);
        o.raw(",\"dir\":").str(&self.dir);
        o.raw(",\"kind\":").str(self.kind);
        o.raw(",\"bundle\":");
        match self.bundle {
            Some(b) => o.str(b),
            None => o.raw("null"),
        };
        o.raw(",\"members\":");
        match self.members {
            Some(n) => o.int(n as i64),
            None => o.raw("null"),
        };
        o.raw(",\"size\":").int(self.size as i64);
        o.raw(",\"mtime\":").int(self.mtime as i64);
        o.raw("}");
        o.0
    }
}

// Use the reader registry mirrored by lettori-famiglie.js. A folder, a method
// and a scan companion are not standalone runs. Wrapped mzML is native only. The
// peak lists of a run stay beside it: they are runs only when named one by one.
fn run_extensions() -> &'static [&'static str] {
    static RUNS: std::sync::OnceLock<Vec<&str>> = std::sync::OnceLock::new();
    RUNS.get_or_init(|| {
        mzlab_lettori::registry()
            .into_iter()
            .filter(|r| !matches!(r.id, "mzml-wrapped" | "peak-text"))
            .flat_map(|r| r.estensioni.iter().copied())
            .filter(|e| !matches!(*e, ".d" | ".meth" | ".wiff.scan" | ".ibd"))
            .collect()
    })
}

pub fn kind_of(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    let ends = |s: &[&str]| s.iter().any(|e| n.ends_with(e));
    if ends(&[".wiff.scan", ".ibd"]) || mzlab_lettori::pair::is_dx_part(name) {
        Some("scan")
    } else if ends(run_extensions()) {
        Some("data")
    } else if ends(&[".dam", ".exp", ".lcm"]) {
        Some("method")
    } else if ends(&[".msp", ".msl", ".mgf", ".mzlib", ".jsonl", ".ndjson"]) {
        Some("library")
    } else if ends(&[".csv", ".tsv"]) {
        Some("table")
    } else {
        None
    }
}

/// Names no command that looks through a folder shows or reads.
pub(crate) fn hidden(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("__MACOSX")
}

fn mtime_ms(m: &fs::Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// The path with a name for an argument that stands in or under a run (`.`, `..`, `AcqData/..`): the readers know a folder of a maker by its name, and the
/// output takes it. `None` for every other argument.
pub(crate) fn named_run(arg: &str) -> Option<String> {
    let p = Path::new(arg);
    if arg.is_empty() || p.file_name().is_some() {
        return None;
    }
    let full = crate::cmd::mcp::everyday(p.canonicalize().ok()?.to_str()?);
    let dir = Path::new(&full);
    bundle_of(dir.file_name()?.to_str()?, dir)?;
    Some(full)
}

/// The directory-based format a folder is, by its name (as `AgilentD.locate` and `WatersRaw.locate` read the drop): `.d` of any case, unless it is a folder of runs
/// (`folder::holds_runs`); `_FUNCnnn.DAT` inside (Waters); any name with the
/// main file of a run inside (`folder::holds_run`); a Bruker flex sample by its spots.
fn bundle_of(name: &str, dir: &Path) -> Option<&'static str> {
    let n = name.to_lowercase();
    if n.ends_with(".d") && n.len() > 2 && !mzlab_lettori::folder::holds_runs(dir) {
        return Some("d");
    }
    let mut files = fs::read_dir(dir).into_iter().flatten().flatten();
    if files.any(|e| waters_run(&e.file_name().to_string_lossy())) {
        return Some("waters-raw");
    }
    if n.ends_with(".raw") {
        return None;
    }
    if mzlab_lettori::folder::holds_run(dir) {
        return Some("d");
    }
    mzlab_lettori::folder::has_spots(dir).then_some("bruker-flex")
}

/// A `.ms` file that is not of ChemStation (its first bytes are 01 32), such as the text SIRIUS reads, or a `.dx` that is neither of OpenLab (a zip) nor a JCAMP-DX text; the
/// same for the endings of Clarity, EZChrom, Isodat and UNICORN that other programs use. A `.dat` is not told here: the runs of one maker have no sign of their own.
fn foreign(name: &str, path: &Path) -> bool {
    use std::io::Read;
    let low = name.to_lowercase();
    let signs: &[[u8; 2]] = match low.rsplit('.').next() {
        Some("ms") => &[[0x01, 0x32]],
        Some("dx") => &[*b"PK", *b"##"],
        Some("prm") => &[[0x5a, 0xa5]],
        Some("asc") => &[*b"Ve"],
        Some("dxf" | "cf" | "did" | "caf" | "scn") => &[[0xff, 0xff]],
        Some("res" | "result") => &[[0x11, 0x47], *b"PK"],
        _ => return false,
    };
    let mut head = [0u8; 2];
    let read = |b: &mut [u8]| fs::File::open(path).and_then(|mut f| f.read_exact(b));
    read(&mut head).is_err() || !signs.contains(&head)
}

/// Number of files, bytes and latest date of everything inside a bundle (hidden names skipped, as the loader does).
fn members(dir: &Path, acc: &mut (u64, u64, u64)) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        if hidden(&e.file_name().to_string_lossy()) {
            continue;
        }
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() {
            members(&e.path(), acc);
        } else {
            *acc = (acc.0 + 1, acc.1 + m.len(), acc.2.max(mtime_ms(&m)));
        }
    }
}

/// A named acquisition selected directly in the folder picker, not a parent of several runs.
pub fn picked_kind(root: &Path) -> Option<&'static str> {
    let name = root.file_name()?.to_str()?;
    let lower = name.to_lowercase();
    if !root.is_dir() || !(lower.ends_with(".d") || lower.ends_with(".raw")) {
        return None;
    }
    bundle_of(name, root)
}

/// The picker can select the run itself. Its relative path never needs to mention the parent.
pub fn picked_item(root: &Path) -> Option<Item> {
    let kind = picked_kind(root)?;
    let mut item = bundle_item(
        root,
        root.file_name()?.to_str()?,
        "",
        &fs::metadata(root).ok()?,
        kind,
    );
    item.path = ".".to_owned();
    Some(item)
}

fn bundle_item(dir: &Path, name: &str, rel: &str, meta: &fs::Metadata, b: &'static str) -> Item {
    let mut acc = (0, 0, mtime_ms(meta));
    members(dir, &mut acc);
    Item {
        path: format!("{rel}{name}"),
        name: name.to_owned(),
        dir: rel.to_string(),
        kind: "data",
        bundle: Some(b),
        members: Some(acc.0),
        size: acc.1,
        mtime: acc.2,
    }
}

fn walk(
    root: &Path,
    rel: &str,
    depth: usize,
    out: &mut Vec<Item>,
    logs: &mut Vec<(String, PathBuf)>,
) {
    let Ok(rd) = fs::read_dir(root.join(rel)) else {
        return;
    };
    let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if out.len() >= CAP {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if hidden(&name) {
            continue;
        }
        let Ok(mut meta) = e.metadata() else { continue };
        if meta.is_file() && name.eq_ignore_ascii_case("BatchLog.csv") {
            logs.push((rel.to_owned(), e.path()));
        }
        if meta.is_symlink() {
            // a linked file or acquisition has the size of what it leads to; a link to another folder is not followed (it may go round)
            match fs::metadata(e.path()) {
                Ok(real) if real.is_file() || bundle_of(&name, &e.path()).is_some() => meta = real,
                _ => continue,
            }
        }
        if meta.is_dir() {
            if let Some(b) = bundle_of(&name, &e.path()) {
                out.push(bundle_item(&e.path(), &name, rel, &meta, b));
            } else if depth < MAX_DEPTH {
                walk(root, &format!("{rel}{name}/"), depth + 1, out, logs);
            }
        } else if let Some(mut kind) = kind_of(&name).filter(|_| !foreign(&name, &e.path())) {
            if mzlab_lettori::pair::is_part_in_dir(&e.path()) {
                kind = "scan";
            }
            out.push(Item {
                path: format!("{rel}{name}"),
                name,
                dir: rel.to_string(),
                kind,
                bundle: None,
                members: None,
                size: meta.len(),
                mtime: mtime_ms(&meta),
            });
        }
    }
}

/// Path order, except for sibling runs ordered by an Agilent batch log. A folder that is itself a run is that one run (`picked_item`),
/// for `file list` and for the app.
pub fn list(root: &Path) -> Vec<Item> {
    if let Some(run) = picked_item(root) {
        return vec![run];
    }
    let mut out = Vec::new();
    let mut logs = Vec::new();
    walk(root, "", 0, &mut out, &mut logs);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    for (dir, log) in logs {
        batch_order::listing(&dir, &log, &mut out);
    }
    out
}

/// A relative path of the list as a real path inside `root`; None for `..`, an absolute path or an empty one.
pub fn resolve(root: &Path, rel: &str) -> Option<PathBuf> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(root.join(p))
}

/// `folder/1`: the answer of the command.
pub fn to_json(root: &Path, items: &[Item]) -> String {
    let name = root.file_name().map_or_else(
        || root.to_string_lossy().into_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let mut o = Out(String::from("{\"schema\":\"folder/1\",\"root\":"));
    o.str(&name);
    o.raw(&format!(
        ",\"max_depth\":{MAX_DEPTH},\"cap\":{CAP},\"truncated\":{},\"items\":[",
        items.len() >= CAP
    ));
    o.raw(
        &items
            .iter()
            .map(Item::to_json)
            .collect::<Vec<_>>()
            .join(","),
    );
    o.raw("]}\n");
    o.0
}

pub fn run(args: Vec<String>) -> Outcome {
    let (mut out, mut dir, mut sub) = (None, None, None);
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--help" | "-h" => return Outcome::ok(format!("{HELP}\n").into_bytes()),
            "--json" => {}
            "--out" => match it.next() {
                Some(p) => out = Some(PathBuf::from(p)),
                None => return Outcome::fail("--out needs a path"),
            },
            o if o.starts_with('-') => return Outcome::fail(&format!("unknown argument {o}")),
            o if sub.is_none() => sub = Some(o.to_string()),
            o if dir.is_none() => dir = Some(PathBuf::from(o)),
            o => return Outcome::fail(&format!("unexpected argument {o}")),
        }
    }
    if sub.as_deref() != Some("list") {
        return Outcome::fail("usage: mzlab-cli file list DIR [--json] [--out PATH]");
    }
    let Some(dir) = dir else {
        return Outcome::fail("file list needs a DIR");
    };
    if !dir.is_dir() {
        let name = dir.display().to_string();
        let e = if dir.exists() {
            mzlab_core::error::Error::new("err.cli.file").with("path", name)
        } else {
            mzlab_core::error::Error::new("err.session.fileNotFound").with("name", name)
        };
        return Outcome::fail_error(&e).with_hint("pass the folder to list");
    }
    // a folder that cannot be read is not an empty one
    if let Err(e) = fs::read_dir(&dir) {
        return Outcome::fail_error(&crate::error_text::file_error(dir.display(), &e));
    }
    crate::emit(to_json(&dir, &list(&dir)), &out)
}

#[cfg(test)]
#[path = "folder_cmd_tests.rs"]
mod tests;
