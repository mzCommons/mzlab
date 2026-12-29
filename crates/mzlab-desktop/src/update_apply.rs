//! An update of the web part: the changed files are downloaded and checked beside the current folder, which they replace at the next start.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;

use super::folder::{copy_tree, prune, swap_dirs, write_check, write_file};
use super::*;

/// Download threads: the time of an update is the latency of hundreds of small requests, not their bytes.
const THREADS: usize = 12;

/// Fetches one changed file, checks size and SHA-256 and writes it into `next` (`index.html` is patched first).
/// A size or hash mismatch is retried once with `?v=<manifest version>` (a stale cached copy); a second one is `update.error.hash` with what was got and wanted.
fn fetch_one(
    next: &Path,
    rel: &str,
    want: &Entry,
    version: &str,
    src: &dyn Source,
) -> Result<u64, UpdateError> {
    let ok = |b: &[u8]| b.len() as u64 == want.size && sha256_hex(b) == want.sha256;
    // one byte past the declared size is enough to see an oversized response
    let max = want.size.saturating_add(1);
    let mut body = src.get_capped(rel, None, max)?;
    if !ok(&body) {
        let retry = src.retry_differs(version);
        if retry {
            body = src.get_capped(rel, Some(version), max)?;
        }
        if !ok(&body) {
            let (h, w) = (sha256_hex(&body), &want.sha256);
            let tries = if retry {
                "tries 2"
            } else {
                "tries 1, no cache-buster for this version"
            };
            return Err(UpdateError::new(
                "update.error.hash",
                format!(
                    "{rel}: got {}/{}, want {}/{}, {tries}",
                    body.len(),
                    h.get(..8).unwrap_or(&h),
                    want.size,
                    w.get(..8).unwrap_or(w)
                ),
            ));
        }
    }
    if rel == "index.html" {
        body = patch_index(&String::from_utf8_lossy(&body))?.into_bytes();
    }
    write_file(next, rel, &body)?;
    Ok(want.size)
}

/// Downloads `files` with up to `THREADS` workers; `on` is called from this thread after each file.
/// At the first error no new file is started, the requests already in flight finish and the error is returned.
fn download_all(
    next: &Path,
    files: &[String],
    remote: &Manifest,
    src: &dyn Source,
    on: &mut impl FnMut(Progress),
) -> Result<(), UpdateError> {
    let total_bytes: u64 = files.iter().map(|f| remote.files[f].size).sum();
    let (cursor, abort) = (AtomicUsize::new(0), AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<Result<u64, UpdateError>>();
    let (mut done, mut bytes, mut first_err) = (0usize, 0u64, None);
    std::thread::scope(|scope| {
        for _ in 0..THREADS.min(files.len()) {
            let tx = tx.clone();
            let (cursor, abort) = (&cursor, &abort);
            scope.spawn(move || loop {
                let i = cursor.fetch_add(1, Ordering::Relaxed);
                if i >= files.len() || abort.load(Ordering::Relaxed) {
                    break;
                }
                let r = fetch_one(
                    next,
                    &files[i],
                    &remote.files[&files[i]],
                    &remote.version,
                    src,
                );
                if r.is_err() {
                    abort.store(true, Ordering::Relaxed);
                }
                if tx.send(r).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        for r in rx {
            match r {
                Ok(size) => {
                    done += 1;
                    bytes += size;
                    on(Progress {
                        done,
                        total: files.len(),
                        bytes,
                        total_bytes,
                    });
                }
                Err(e) => {
                    first_err.get_or_insert(e);
                }
            }
        }
    });
    first_err.map_or(Ok(()), Err)
}

/// Fills `next` with the new files, drops the ones `remote` no longer lists, writes the new manifest and the hashes of the whole folder.
fn build_next(
    next: &Path,
    files: &[String],
    remote: &Manifest,
    src: &dyn Source,
    on: &mut impl FnMut(Progress),
) -> Result<(), UpdateError> {
    download_all(next, files, remote, src, on)?;
    prune(next, remote)?;
    let json = serde_json::to_vec(remote).map_err(UpdateError::io)?;
    write_file(next, MANIFEST, &json)?;
    write_check(next)
}

/// Downloads the changed files into `<data>/web.next`, the complete new folder, and verifies them. Returns the number of files downloaded.
fn fetch_next(
    data: &Path,
    local: &Manifest,
    remote: &Manifest,
    native: &str,
    src: &dyn Source,
    mut on: impl FnMut(Progress),
) -> Result<usize, UpdateError> {
    if older(local, remote) {
        return Err(UpdateError::new(
            "update.error.manifest",
            format!("{} is older than {}", remote.version, local.version),
        ));
    }
    if !native_ok(native, &remote.desktop_min) {
        return Err(UpdateError::new(
            "update.error.newapp",
            remote.desktop_min.clone(),
        ));
    }
    let files = diff(local, remote);
    let (web, next) = (data.join("web"), data.join("web.next"));
    let _ = fs::remove_dir_all(&next);
    fs::create_dir_all(data).map_err(UpdateError::io)?;
    // the current folder is the base only if it is the one `local` describes (not when `local` fell back to the embedded manifest)
    let base = folder_manifest(&web).is_some_and(|m| m == *local);
    if base {
        copy_tree(&web, &next)?;
    } else {
        fs::create_dir_all(&next).map_err(UpdateError::io)?;
    }
    if let Err(e) = build_next(&next, &files, remote, src, &mut on) {
        let _ = fs::remove_dir_all(&next);
        return Err(e);
    }
    Ok(files.len())
}

/// `fetch_next`, then `<data>/web` is swapped for the new folder.
/// Nothing visible changes until the last rename: on any error the current folder stays as it was.
pub fn apply(
    data: &Path,
    local: &Manifest,
    remote: &Manifest,
    native: &str,
    src: &dyn Source,
    on: impl FnMut(Progress),
) -> Result<usize, UpdateError> {
    let files = fetch_next(data, local, remote, native, src, on)?;
    show(
        data,
        &data.join("web.next"),
        &local.version,
        &remote.version,
    )?;
    Ok(files)
}

/// Puts the complete folder `new` in the place of `<data>/web` and opens its trial.
pub(super) fn show(data: &Path, new: &Path, from: &str, to: &str) -> Result<(), UpdateError> {
    swap_dirs(&data.join("web"), new, &data.join("web.old"))?;
    trial::keep_previous(data, from, to);
    Ok(())
}

/// `fetch_next`, then the new folder waits as `<data>/web.ready` for the next start (`ready::promote`): the page in use keeps its own files.
/// The same version already waiting is not downloaded again.
pub fn stage(
    data: &Path,
    local: &Manifest,
    remote: &Manifest,
    native: &str,
    src: &dyn Source,
    on: impl FnMut(Progress),
) -> Result<usize, UpdateError> {
    let ready = data.join(ready::DIR);
    if folder_manifest(&ready).is_some_and(|m| m == *remote) {
        return Ok(0);
    }
    let files = fetch_next(data, local, remote, native, src, on)?;
    if ready.exists() {
        fs::remove_dir_all(&ready).map_err(UpdateError::io)?;
    }
    fs::rename(data.join("web.next"), &ready).map_err(UpdateError::io)?;
    Ok(files)
}

/// `stage`, and on `update.error.hash` the manifest is fetched once more: if the site was republished meanwhile, the diff is redone once against the new one.
pub fn stage_refetch(
    data: &Path,
    local: &Manifest,
    remote: &Manifest,
    native: &str,
    src: &dyn Source,
    mut on: impl FnMut(Progress),
) -> Result<usize, UpdateError> {
    match stage(data, local, remote, native, src, &mut on) {
        Err(e) if e.key == "update.error.hash" => {
            let fresh = sign::fetch(src)?;
            if fresh == *remote {
                Err(e)
            } else {
                stage(data, local, &fresh, native, src, on)
            }
        }
        r => r,
    }
}
