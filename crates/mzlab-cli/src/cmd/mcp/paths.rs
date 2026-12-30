//! What a tool call may name on the disk: every path stays inside `--root`, whether the usage line calls the argument a path or not, and the
//! server's own files (the log, the review records) are out of reach.

use std::path::{Component, Path, PathBuf};

use mzlab_core::error::Error;

use super::log::LOG_FILE;
use super::tools::bad;

/// `raw` as a path inside `root`: no `..`, no symlink out of the folder, a relative path read from `root`. The nearest existing parent decides.
pub(crate) fn confine(root: &Path, raw: &str) -> Result<PathBuf, Error> {
    let outside = || Error::new("err.mcp.path.outside").with("path", raw);
    if raw.is_empty() || raw.contains('\0') || raw == "-" {
        return Err(outside());
    }
    if raw.split(['/', '\\']).any(|c| c == "..") {
        return Err(outside());
    }
    let p = Path::new(raw);
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    };
    if full.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(outside());
    }
    let mut tail = Vec::new();
    let mut base = full.as_path();
    let real = loop {
        match base.canonicalize() {
            Ok(r) => break r,
            Err(_) => match (base.parent(), base.file_name()) {
                (Some(parent), Some(name)) => {
                    tail.push(name.to_os_string());
                    base = parent;
                }
                _ => return Err(outside()),
            },
        }
    };
    if !real.starts_with(root) {
        return Err(outside());
    }
    Ok(tail.into_iter().rev().fold(real, |a, n| a.join(n)))
}

/// A value the usage line does not call a path. A lone `-` is refused (it would read the stream the client talks on), and so is a value that
/// holds a path out of the root: some commands read a file from `NAME=@FILE`, `A,B` or a word such as SPEC (a SMILES or a file).
pub(super) fn plain(root: &Path, s: &str) -> Result<String, Error> {
    if s == "-" {
        return Err(bad(
            "a lone - (standard input) is not available through MCP",
        ));
    }
    let cuts = |c: char| matches!(c, ',' | ';' | '=' | '@' | ':');
    let rests = s.match_indices(cuts).map(|(i, c)| &s[i + c.len()..]);
    for piece in std::iter::once(s).chain(rests).chain(s.split(cuts)) {
        if reaches_out(root, piece.trim()) {
            // a folder of the root with a link that leaves it: the answer names the link
            if confine(root, piece.trim()).is_ok() {
                inside(root, piece.trim())?;
            }
            return Err(Error::new("err.mcp.path.outside").with("path", s));
        }
    }
    Ok(s.to_string())
}

/// Whether `piece`, read as a path by a command, would leave the root or open the server's own files. A SMILES such as `C/C=C/C` or `/C=C/C`
/// names nothing on the disk and passes.
fn reaches_out(root: &Path, piece: &str) -> bool {
    if matches!(piece, "" | "-") || piece.contains('\0') {
        return false;
    }
    // a network share would be contacted by the lookup itself
    if piece.starts_with("\\\\") || piece.split(['/', '\\']).any(|c| c == "..") {
        return true;
    }
    let p = Path::new(piece);
    let first = p
        .components()
        .find(|c| matches!(c, Component::Normal(_)))
        .map(|c| Path::new("/").join(c));
    let named = match p.components().next() {
        // the top folder decides, so the answer does not tell which files exist below it
        Some(Component::RootDir) => {
            first.is_none_or(|f| f.exists())
                || p.components().count() == 2 && p.extension().is_some()
        }
        Some(Component::Prefix(_)) => p.is_absolute() || p.exists(),
        _ => true,
    };
    named && inside(root, piece).is_err()
}

/// The first link under `p` that leads out of `root`: a command that walks the folder `p` would follow it, and the reader of a `.wiff` opens the
/// `.wiff.scan` beside it. A link to another folder of the root is looked through too, each folder once.
fn link_out(root: &Path, p: &Path) -> Option<PathBuf> {
    let leaves = |l: &Path| l.canonicalize().is_ok_and(|r| !r.starts_with(root));
    if !p.is_dir() {
        let others = mzlab_lettori::pair::others_in_dir(p);
        return others.into_iter().find(|h| leaves(h));
    }
    let (mut todo, mut seen) = (vec![p.to_path_buf()], std::collections::BTreeSet::new());
    while let Some(dir) = todo.pop() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                todo.push(e.path());
            } else if kind.is_symlink() {
                if leaves(&e.path()) {
                    return Some(e.path());
                }
                todo.extend(e.path().canonicalize().ok().filter(|r| r.is_dir()));
            }
        }
    }
    None
}

/// Check one entry, including future outputs. Recursive import checks each child itself.
pub(crate) fn user_path(root: &Path, s: &str) -> Result<PathBuf, Error> {
    let p = confine(root, s)?;
    // the log and the review records are the server's own: no command may read or overwrite them
    if p == root.join(LOG_FILE) || p.starts_with(root.join("reviews")) {
        return Err(Error::new("err.mcp.path.outside").with("path", s));
    }
    Ok(p)
}

pub(super) fn inside(root: &Path, s: &str) -> Result<String, Error> {
    let p = user_path(root, s)?;
    if let Some(l) = link_out(root, &p) {
        let name = l.strip_prefix(root).unwrap_or(&l).display().to_string();
        return Err(Error::new("err.mcp.path.outside").with("path", name));
    }
    Ok(p.to_string_lossy().into_owned())
}

/// `path` in the everyday form. On Windows `canonicalize` gives `\\?\C:\...`, where `/` is no separator: a command that adds `/prov.json` to it finds nothing.
pub(crate) fn everyday(path: &str) -> String {
    match path.strip_prefix(r"\\?\") {
        Some(p) => match p.strip_prefix(r"UNC\") {
            Some(share) => format!(r"\\{share}"),
            None => p.to_string(),
        },
        None => path.to_string(),
    }
}

/// A `--names` file is a plain list of file names: a data file (mzML and other XML, binary vendor files) is refused before the CLI reads it.
pub(super) fn names_list(path: &str) -> Result<(), Error> {
    let kind = || Error::new("err.mcp.names.kind").with("path", path);
    // a FIFO or a device with no writer would block the stdio loop at the open
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return Err(kind());
    }
    let mut f = std::fs::File::open(path).map_err(|_| kind())?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut first = true;
    let mut lead = true; // only white space seen so far: the first other byte decides the XML test
    loop {
        let n = std::io::Read::read(&mut f, &mut buf).map_err(|_| kind())?;
        if n == 0 {
            return Ok(());
        }
        let chunk = &buf[..n];
        if chunk.contains(&0) {
            return Err(kind());
        }
        if lead {
            let body = if first {
                chunk.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(chunk)
            } else {
                chunk
            };
            if let Some(c) = body.iter().find(|c| !c.is_ascii_whitespace()) {
                if *c == b'<' {
                    return Err(kind());
                }
                lead = false;
            }
        }
        first = false;
    }
}

/// A value of a flag the usage line does not declare is a path when it looks like one.
pub(super) fn looks_like_path(s: &str) -> bool {
    s.contains(['/', '\\']) || s.starts_with(['~', '.'])
}
