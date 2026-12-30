//! The datasets of vendor files on disk as `convert.mzml` and `mzlab-cli file convert` take them: a file, a `.wiff` with its `.wiff.scan`, or the files of a
//! `.D`/`.d`/`.raw` folder (the `FileSet` of a reader of the registry), their SHA-256, and the sample a plan input names (`NAME@ID`).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use mzlab_core::budget::sha256_hex;
use mzlab_core::flow::Plan;
use mzlab_core::hashio::hash_read_with;
use mzlab_core::readers::{FileSet, Member};
use mzlab_core::upload::{known_fingerprints, probe, Fingerprint};
use mzlab_core::{error::Error, Result};

use crate::flow::io;

/// Is the folder `p` one dataset of a maker (`.D` of Agilent, `.d` of Bruker, `.raw` of Waters, a sample of the Bruker flex series) and not a folder to look through?
pub(crate) fn is_set_folder(p: &Path) -> bool {
    mzlab_lettori::folder::is_run(p)
}

/// The input `name` at the `--in` path `place`: `place` itself (a file, or the folder of a maker) when it has that name, else what a folder holds under it.
pub(crate) fn given(place: &Path, name: &str) -> Option<PathBuf> {
    let named = place
        .file_name()
        .is_some_and(|n| n.to_string_lossy() == name);
    if named && (place.is_file() || is_set_folder(place)) {
        Some(place.to_path_buf())
    } else if place.is_dir() {
        crate::fence::below(place, name).filter(|p| p.exists())
    } else {
        None
    }
}

/// The input `NAME (FOLDER).EXT` at the `--in` path `place`, a file `flow auto` told apart from another `NAME.EXT` (`members::told_apart`): the file `NAME.EXT` in a
/// folder called FOLDER, given as itself, by its folder or by the folder above.
pub(crate) fn given_apart(place: &Path, name: &str) -> Option<PathBuf> {
    let (stem, ext) = name.rsplit_once(").")?;
    let (stem, folder) = stem.rsplit_once(" (")?;
    let (plain, whole) = (format!("{stem}.{ext}"), std::path::absolute(place).ok()?);
    let is = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy() == folder);
    if whole.parent().is_some_and(is) || is(&whole) {
        given(place, &plain)
    } else {
        given(&crate::fence::below(place, folder)?, &plain)
    }
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(io)?
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        let name = format!(
            "{prefix}/{}",
            p.file_name().unwrap_or_default().to_string_lossy()
        );
        if p.is_dir() {
            walk(&p, &name, out)?;
        } else {
            out.push((name, p));
        }
    }
    Ok(())
}

/// The members of the dataset at `path` that its reader takes, as (logical name, file): the folder name leads the names of a folder (with
/// the `.D` or `.raw` it lost: `lost_suffix`), a `.wiff` brings the `.wiff.scan` beside it, an `.imzML` its `.ibd`, a `.dx` its spectra.
pub(crate) fn members(path: &Path) -> Result<Vec<(String, PathBuf)>> {
    use mzlab_lettori::folder;
    if let Some(runs) = folder::runs_of(path) {
        let name = |p: &Path| {
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        return Err(Error::new("err.file.folderOfRuns")
            .with("name", name(path))
            .with("first", name(&runs[0]))
            .with("second", name(&runs[1])));
    }
    let mut out = originals(path)?;
    if path.is_dir() {
        out.retain(|(n, _)| !mzlab_core::readers::is_mac_companion(n));
    }
    if folder::is_flex(path) {
        folder::allow_open_files();
        out.retain(|(n, _)| folder::flex_takes(n));
    }
    if let Some(end) = folder::lost_suffix(path) {
        for (n, _) in &mut out {
            if let Some(i) = n.find('/') {
                n.insert_str(i, end);
            }
        }
    }
    Ok(out)
}

/// Every file of the dataset at `path`, also those no reader takes.
pub(crate) fn originals(path: &Path) -> Result<Vec<(String, PathBuf)>> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut out = Vec::new();
    if path.is_dir() {
        walk(path, &name, &mut out)?;
    } else {
        // a `.wiff` or a `.wiff.scan` brings the other half of its pair by the rule of the engine (`mzlab_lettori::pair`, any case); the `.wiff` leads; an `.imzML` and its `.ibd` too
        let found =
            mzlab_lettori::pair::companion_in_dir(path).and_then(|c| c.found.map(|f| (c.half, f)));
        match found {
            Some((mzlab_lettori::pair::Half::Scan, w)) => {
                let wn = w
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                out.push((format!("{wn}.scan"), path.to_path_buf()));
                out.insert(0, (wn, w));
            }
            Some((mzlab_lettori::pair::Half::Wiff, scan)) => {
                out.push((name.clone(), path.to_path_buf()));
                out.push((format!("{name}.scan"), scan));
            }
            // an `.imzML` and its `.ibd` keep their names, the `.imzML` leads
            Some((half, other)) => {
                let on = other
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                out.push((name.clone(), path.to_path_buf()));
                out.insert(usize::from(half.leads()), (on, other));
            }
            None => {
                out.push((name.clone(), path.to_path_buf()));
                for p in mzlab_lettori::pair::others_in_dir(path) {
                    let part = p.file_name().unwrap_or_default().to_string_lossy();
                    out.push((part.into_owned(), p.clone()));
                }
            }
        }
    }
    Ok(out)
}

/// A member modified less than `RECENT_S` seconds ago (`mzlab_core::wiff`) may be a file an instrument is still writing: its size is read twice before the pair is opened.
use mzlab_core::wiff::RECENT_S;
/// How long the two readings are apart (ms); `MZLAB_GROW_PROBE_MS` changes it, 0 turns the check off.
const PROBE_MS: u64 = 400;

/// Refuses a `.wiff` pair that is still being written (`err.file.wiffGrowing`, exit 8): a member modified in the last `RECENT_S` seconds has its size
/// read, then again after `PROBE_MS`; a size that changed means the pair is not whole yet. A pair nobody touched lately costs one `stat`.
fn refuse_growing(list: &[(String, PathBuf)]) -> Result<()> {
    let wiff = |n: &str| {
        let n = n.to_lowercase();
        n.ends_with(".wiff") || n.ends_with(".wiff.scan")
    };
    let sizes = |l: &[(String, PathBuf)]| -> Vec<(String, u64)> {
        l.iter()
            .filter(|(n, _)| wiff(n))
            .map(|(n, p)| (n.clone(), std::fs::metadata(p).map_or(0, |m| m.len())))
            .collect()
    };
    let recent = list.iter().filter(|(n, _)| wiff(n)).any(|(_, p)| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() < RECENT_S)
    });
    let ms = std::env::var("MZLAB_GROW_PROBE_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(PROBE_MS);
    if !recent || ms == 0 {
        return Ok(());
    }
    let before = sizes(list);
    std::thread::sleep(std::time::Duration::from_millis(ms));
    mzlab_core::wiff::check_stable(&before, &sizes(list), ms)
}

/// Seconds since the newest `.wiff` / `.wiff.scan` member of the dataset at `path` was modified (0 for a time in the future; `None` when the system does not say).
pub(crate) fn wiff_age_s(path: &Path) -> Option<u64> {
    let found = members(path).ok()?;
    found
        .iter()
        .filter(|(n, _)| {
            let n = n.to_lowercase();
            n.ends_with(".wiff") || n.ends_with(".wiff.scan")
        })
        .filter_map(|(_, p)| {
            let when = std::fs::metadata(p).ok()?.modified().ok()?;
            // a time in the future (a clock set back, a file written by a machine ahead of this one) most plausibly means a file being written now: age 0
            Some(when.elapsed().map_or(0, |a| a.as_secs()))
        })
        .min()
}

/// The `.wiff.scan` member of the dataset at `path`, opened to read.
pub(crate) fn scan_file(path: &Path) -> Option<File> {
    let (_, p) = members(path)
        .ok()?
        .into_iter()
        .find(|(n, _)| n.to_lowercase().ends_with(".wiff.scan"))?;
    File::open(p).ok()
}

/// A file that is not there or cannot be looked at, named (`err.cli.file`): the engine's i/o error says only the system's reason.
pub(crate) fn present(path: &Path) -> Result<()> {
    std::fs::metadata(path)
        .map(|_| ())
        .map_err(|_| Error::new("err.cli.file").with("path", path.display()))
}

/// The `FileSet` of the dataset at `path`, its members opened on the disk.
pub(crate) fn file_set(path: &Path) -> Result<FileSet> {
    let mut list = Vec::new();
    present(path)?;
    let found = members(path)?;
    refuse_growing(&found)?;
    for (name, p) in found {
        let f = File::open(&p).map_err(io)?;
        list.push(Member {
            name,
            dim: f.metadata().map_err(io)?.len(),
            data: Box::new(f),
            sha1: known_sha1(&p),
        });
    }
    Ok(FileSet { members: list })
}

/// Size and SHA-256 of the file `p`; with `sha1` its SHA-1 comes with them in the same read. Both are kept for `file_set` and `known_prints`, so
/// neither the reader that writes the header of an mzML nor the index of the dataset reads the file again for them.
fn hash_file(p: &Path, sha1: bool) -> Result<(u64, String)> {
    #[cfg(test)]
    READS.lock().unwrap().push(p.to_path_buf());
    let before = stamp(p);
    let (bytes, sha256, sha1) = hash_read_with(
        &mut crate::idx_wait::checked(File::open(p).map_err(io)?, p),
        sha1,
    )
    .map_err(io)?;
    if let (Some((len, time)), Ok(mut seen)) = (before.filter(|s| s.0 == bytes), BOTH.lock()) {
        // a SHA-1 taken by an earlier read of the same file stays
        let same = |e: &Hashed<Pair>| e.len == len && e.time == time && e.sha.0 == sha256;
        let sha1 = sha1.or_else(|| {
            seen.iter()
                .find(|e| e.path == p)
                .filter(|e| same(e))
                .and_then(|e| e.sha.1.clone())
        });
        seen.retain(|e| e.path != p);
        seen.push(Hashed {
            path: p.to_path_buf(),
            len,
            time,
            sha: (sha256.clone(), sha1),
        });
    }
    Ok((bytes, sha256))
}

/// The fingerprints of the members of the dataset at `path` (`upload::impronte`) when `hash_file` has read every one of them and they are still the
/// same files: only the 128 KB of each `probe` are read. `None` sends the caller to read the members again. A member hashed without its SHA-1 gives an
/// empty one, as `without_sha1` does: the index never uses it.
pub(crate) fn known_prints(path: &Path) -> Result<Option<Vec<Fingerprint>>> {
    Snapshot::open(path)?.prints()
}

#[path = "flow_set_snapshot.rs"]
mod snapshot;
pub(crate) use snapshot::Snapshot;

/// SHA-256 of the lone files `digest` has hashed, by path, size and modification time: the `.mzidx` build takes its source's hash from here instead of reading the file again.
static HASHED: Mutex<Vec<Hashed>> = Mutex::new(Vec::new());

/// Every file `hash_file` read whole, in order: the tests count the reads of a member.
#[cfg(test)]
pub(crate) static READS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// SHA-256 and SHA-1 (when it was taken) of the files `hash_file` has read, in the same way.
static BOTH: Mutex<Vec<Hashed<Pair>>> = Mutex::new(Vec::new());

/// SHA-256 and, when it was taken, SHA-1 of one file.
type Pair = (String, Option<String>);

struct Hashed<T = String> {
    path: PathBuf,
    len: u64,
    time: Option<SystemTime>,
    sha: T,
}

fn stamp(p: &Path) -> Option<(u64, Option<SystemTime>)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().ok()))
}

/// Notes the SHA-256 of the lone file `path` of `bytes` bytes, which a caller has just hashed (or hashed while it wrote the file), for `known_sha`.
pub(crate) fn remember_sha(path: &Path, bytes: u64, sha: &str) {
    remember(path, stamp(path), bytes, sha);
}

/// `remember_sha` with the stamp of the file taken before it was hashed: a file that changed meanwhile is not noted.
fn remember(path: &Path, before: Option<(u64, Option<SystemTime>)>, bytes: u64, sha: &str) {
    if let (Some((len, time)), Ok(mut seen)) = (before.filter(|s| s.0 == bytes), HASHED.lock()) {
        seen.retain(|e| e.path != path);
        seen.push(Hashed {
            path: path.to_path_buf(),
            len,
            time,
            sha: sha.to_string(),
        });
    }
}

/// The SHA-256 and SHA-1 `hash_file` took of `path`, if it is still the same file.
fn known_pair(path: &Path) -> Option<Pair> {
    let (len, time) = stamp(path)?;
    let seen = BOTH.lock().ok()?;
    seen.iter()
        .find(|e| e.path == path && e.len == len && e.time == time)
        .map(|e| e.sha.clone())
}

/// The SHA-1 `hash_file` took of `path`, if it took one and it is still the same file.
pub(crate) fn known_sha1(path: &Path) -> Option<String> {
    known_pair(path).and_then(|p| p.1)
}

/// Size and SHA-256 of `path`; the hash is not recomputed when the writer already took `known`.
pub(crate) fn digest_known(path: &Path, known: Option<String>) -> Result<(u64, String)> {
    match known {
        Some(sha) => Ok((std::fs::metadata(path).map_err(io)?.len(), sha)),
        None => digest(path),
    }
}

/// The SHA-256 `digest` took of the lone file `path`, if it is still the same file (size and modification time).
pub(crate) fn known_sha(path: &Path) -> Option<String> {
    let (len, time) = stamp(path)?;
    let seen = HASHED.lock().ok()?;
    seen.iter()
        .find(|e| e.path == path && e.len == len && e.time == time)
        .map(|e| e.sha.clone())
}

/// Bytes and SHA-256 of the dataset at `path`, its SHA-1 taken too (`digest_for`).
pub(crate) fn digest(path: &Path) -> Result<(u64, String)> {
    digest_for(path, true)
}

/// Does a step of `plan` write an mzML through a reader, whose header carries the SHA-1 of the file? Only then is the SHA-1 worth its read: the
/// whole plan is asked, as `import.raw` hands its input on unchanged and a comparison expands the steps later.
pub(crate) fn wants_sha1(plan: &Plan) -> bool {
    plan.steps
        .iter()
        .any(|s| matches!(s.step.as_str(), "convert.mzml" | "spectra.msn_graph"))
}

/// Bytes and SHA-256 of the dataset at `path`: a lone file hashes as its own bytes, a dataset of several members as the list of their names and hashes.
/// With `sha1` each member's SHA-1 is taken in the same read; without it a reader that needs it reads the file again (the same bytes, later).
/// A library package as it is downloaded, without its index, answers for the complete file: the site and the app keep that one, so their plans name it.
pub(crate) fn digest_for(path: &Path, sha1: bool) -> Result<(u64, String)> {
    if let Some(full) = complete_library(path) {
        return Ok(full);
    }
    let list = members(path)?;
    if !path.is_dir() && list.len() == 1 {
        let before = stamp(path);
        let (bytes, hex) = hash_file(path, sha1)?;
        remember(path, before, bytes, &hex);
        return Ok((bytes, hex));
    }
    let (mut bytes, mut text) = (0, String::new());
    for (name, p) in &list {
        let (n, hex) = hash_file(p, sha1)?;
        bytes += n;
        text += &format!("{name}\0{hex}\n");
    }
    Ok((bytes, sha256_hex(text.as_bytes())))
}

/// Bytes and SHA-256 of the complete file of a slim `.mzlib`; None for every other file, and for a package that cannot be completed (the step says why).
fn complete_library(path: &Path) -> Option<(u64, String)> {
    use mzlab_lib::format::{MAGIC, SLIM_VERSION};
    if !path.extension()?.eq_ignore_ascii_case("mzlib") {
        return None;
    }
    let mut head = [0; 6];
    File::open(path).ok()?.read_exact(&mut head).ok()?;
    if head[..4] != MAGIC || head[4..] != SLIM_VERSION.to_le_bytes() {
        return None;
    }
    let full = mzlab_lib::build::complete_bytes(std::fs::read(path).ok()?).ok()?;
    Some((full.len() as u64, sha256_hex(&full)))
}

/// The SHA-256 the run keeps for the input `label` of a plan, that is `path` and that the plan names by `named`; `None` when it is another file. `sha` is
/// what `digest_for` answered. A plan made before 1.3 names a slim library by its own bytes. The site names a dataset of several files by its identity
/// (`file info`): that name stays, as the samples and the annotations saved with the plan lean on it.
pub(crate) fn kept_sha(path: &Path, label: &str, named: &str, sha: &str) -> Option<String> {
    let slim = || {
        complete_library(path).is_some()
            && hash_file(path, false).is_ok_and(|(_, own)| own == named)
    };
    if named.is_empty() || named == sha || slim() {
        return Some(sha.to_string());
    }
    is_identity(path, label, named).then(|| named.to_string())
}

/// Is `named` the identity of the sample `label` names in the dataset of several files at `path`? The members are not read again when `hash_file` has
/// just read them.
fn is_identity(path: &Path, label: &str, named: &str) -> bool {
    let several = path.is_dir() || members(path).is_ok_and(|m| m.len() > 1);
    let sample = || match split_sample(label).1 {
        Some(id) => Some(id),
        None => crate::sample_select::named(path).ok()?.first().map(|s| s.0),
    };
    several && sample().is_some_and(|id| identity(path, id).is_ok_and(|own| own == named))
}

/// The SHA-256 that names sample `sample` of the dataset at `path` in its index, in `file info` and in the site, from the fingerprints already taken or
/// else one read of every member.
pub(crate) fn identity(path: &Path, sample: u32) -> Result<String> {
    let prints = match known_prints(path)? {
        Some(p) => p,
        None => mzlab_core::upload::impronte(&mut file_set(path)?)?,
    };
    Ok(mzlab_core::upload::set_sha256(&prints, sample))
}

/// The sample a plan input names: `NAME@ID` is the sample `ID` of the dataset `NAME`, a name without that ending is the first sample.
pub(crate) fn split_sample(label: &str) -> (&str, Option<u32>) {
    label
        .rsplit_once('@')
        .and_then(|(n, id)| id.parse().ok().map(|id| (n, Some(id))))
        .unwrap_or((label, None))
}

/// The dataset a plan input names: `NAME@ID` is the sample `ID` of `NAME`, anything else is its own name.
pub(crate) fn dataset_name(label: &str) -> &str {
    split_sample(label).0
}

/// Index of the sample the label `label` names among the `ids` of the reader.
pub(crate) fn sample_index(label: &str, ids: &[u32]) -> Result<usize> {
    match split_sample(label).1 {
        None => Ok(0),
        Some(id) => {
            // the one check of every selector: names the ids the file has (exit 5)
            mzlab_core::readers::selection::resolve(ids, &[id])?;
            Ok(ids.iter().position(|&s| s == id).unwrap_or(0))
        }
    }
}

#[cfg(test)]
#[path = "flow_set_tests.rs"]
mod tests;
