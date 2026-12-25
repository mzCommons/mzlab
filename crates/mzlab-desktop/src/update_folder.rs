//! The folder of the web part on the disk: copy, write, list, hashes of `check.json`, removal of what the site dropped, swap (`update_apply.rs`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{replaced_by_native, sha256_hex, Entry, Manifest, UpdateError, CHECK, MANIFEST};

pub(super) fn copy_tree(from: &Path, to: &Path) -> Result<(), UpdateError> {
    fs::create_dir_all(to).map_err(UpdateError::io)?;
    for e in fs::read_dir(from).map_err(UpdateError::io)? {
        let e = e.map_err(UpdateError::io)?;
        let dst = to.join(e.file_name());
        if e.file_type().map_err(UpdateError::io)?.is_dir() {
            copy_tree(&e.path(), &dst)?;
        } else {
            fs::copy(e.path(), &dst).map_err(UpdateError::io)?;
        }
    }
    Ok(())
}

pub(super) fn write_file(root: &Path, rel: &str, bytes: &[u8]) -> Result<(), UpdateError> {
    let p = root.join(rel);
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(UpdateError::io)?;
    }
    fs::write(p, bytes).map_err(UpdateError::io)
}

pub(super) fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            walk(root, &e.path(), out)?;
        } else if let Ok(r) = e.path().strip_prefix(root) {
            out.push(r.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Hashes of the files as they are on the disk (what `validate_web` checks).
pub(super) fn write_check(root: &Path) -> Result<(), UpdateError> {
    let mut names = Vec::new();
    walk(root, root, &mut names).map_err(UpdateError::io)?;
    let mut map = BTreeMap::new();
    for n in names.into_iter().filter(|n| n != CHECK) {
        let b = fs::read(root.join(&n)).map_err(UpdateError::io)?;
        map.insert(
            n,
            Entry {
                sha256: sha256_hex(&b),
                size: b.len() as u64,
            },
        );
    }
    let json = serde_json::to_vec(&map).map_err(UpdateError::io)?;
    write_file(root, CHECK, &json)
}

/// Deletes every file of `root` that `remote` does not list (except `check.json` and the manifest), then the folders left empty:
/// a file removed from the site must not stay reachable through `serve_override`.
pub(super) fn prune(root: &Path, remote: &Manifest) -> Result<(), UpdateError> {
    let mut names = Vec::new();
    walk(root, root, &mut names).map_err(UpdateError::io)?;
    for n in names {
        if n != CHECK && n != MANIFEST && (!remote.files.contains_key(&n) || replaced_by_native(&n))
        {
            fs::remove_file(root.join(&n)).map_err(UpdateError::io)?;
        }
    }
    remove_empty_dirs(root).map_err(UpdateError::io)
}

fn remove_empty_dirs(dir: &Path) -> std::io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            remove_empty_dirs(&e.path())?;
            if fs::read_dir(e.path())?.next().is_none() {
                fs::remove_dir(e.path())?;
            }
        }
    }
    Ok(())
}

/// Replaces `web` with `next`; if the last rename fails the old folder comes back. On success the old folder stays as `old`
/// (`trial::keep_previous` keeps it for a return to the previous version).
pub(super) fn swap_dirs(web: &Path, next: &Path, old: &Path) -> Result<(), UpdateError> {
    let _ = fs::remove_dir_all(old);
    if web.is_dir() {
        fs::rename(web, old).map_err(UpdateError::io)?;
    }
    if let Err(e) = fs::rename(next, web) {
        let _ = fs::rename(old, web);
        return Err(UpdateError::io(e));
    }
    Ok(())
}
