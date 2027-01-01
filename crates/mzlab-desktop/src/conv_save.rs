//! «Save the mzML files…» of the conversion queue: every ready mzML goes into one folder, each under the name the page asks for (or its own); a file that is already
//! there is never replaced, and every choice made on the way is reported.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use mzlab_core::Result;

use crate::conv_queue::{file_of, lock, Phase, Queue};
use crate::rpc::io_error;

/// What a save did: how many files are in the folder now, the names left alone because another file is already there, and the files whose asked name was not
/// a bare `.mzML` file name (saved under their own).
#[derive(Debug, Default, serde::Serialize)]
pub struct Saved {
    pub saved: usize,
    pub kept: Vec<String>,
    pub own: Vec<String>,
}

/// A name the page gives to save a file under: a bare `.mzML` file name, never a path.
fn plain_mzml_name(n: &str) -> bool {
    n.len() > ".mzML".len() && n.ends_with(".mzML") && !n.contains(['/', '\\'])
}

/// The two files hold the same bytes (read side by side, so a large mzML is never held whole).
fn same_bytes(a: &Path, b: &Path) -> bool {
    let (Ok(x), Ok(y)) = (std::fs::File::open(a), std::fs::File::open(b)) else {
        return false;
    };
    if x.metadata().map(|m| m.len()).ok() != y.metadata().map(|m| m.len()).ok() {
        return false;
    }
    let (mut x, mut y) = (std::io::BufReader::new(x), std::io::BufReader::new(y));
    let (mut p, mut q) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let (n, m) = match (x.read(&mut p), y.read(&mut q)) {
            (Ok(n), Ok(m)) => (n, m),
            _ => return false,
        };
        if n != m || p[..n] != q[..m] {
            return false;
        }
        if n == 0 {
            return true;
        }
    }
}

/// `from` copied over `dest`, through a file beside it that takes the place of `dest` only when it is whole. A direct copy empties `dest` first: when the two are
/// one file (the same path, or the hard link `Queue::save` made) nothing is left of it, and a full disk leaves half a file where a good one was.
pub(crate) fn replace_with_copy(from: &Path, dest: &Path) -> std::io::Result<u64> {
    let dest = dest.canonicalize().unwrap_or_else(|_| dest.to_path_buf()); // through a symbolic link: the file it names is replaced, not the link
    if from.canonicalize()? == dest {
        return Ok(std::fs::File::open(from)?.metadata()?.len());
    }
    staged_copy(from, &dest, true).map_err(|e| {
        if matches!(
            e.kind(),
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ResourceBusy
        ) || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)))
        {
            std::io::Error::new(
                e.kind(),
                format!(
                    "Cannot save {}. Close the file or choose a writable location. {e}",
                    dest.display()
                ),
            )
        } else {
            e
        }
    })
}

fn staged_copy(from: &Path, dest: &Path, replace: bool) -> std::io::Result<u64> {
    let input = std::fs::File::open(from)?;
    let size = input.metadata()?.len();
    publish(input, size, dest, replace)
}

// Publish only a complete, synced file. In a batch another save can take the name during the copy.
fn publish(
    mut input: impl Read,
    expected: u64,
    dest: &Path,
    replace: bool,
) -> std::io::Result<u64> {
    let mut make = tempfile::Builder::new();
    make.suffix(".part");
    // what the user saves gets the mode of any new file (the umask), not the 600 of a private temporary file
    #[cfg(unix)]
    make.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let mut part = make.tempfile_in(dest.parent().unwrap_or(Path::new(".")))?;
    let _held = mzlab_core::partial::track(part.path());
    let n = std::io::copy(&mut input, part.as_file_mut())?;
    // A hard link can name the source. Windows may forbid replacing it while it is open.
    drop(input);
    if n != expected || part.as_file().metadata()?.len() != expected {
        return Err(std::io::Error::other("incomplete copy"));
    }
    part.as_file().sync_all()?;
    mzlab_core::partial::settle(|| {
        if replace {
            part.persist(dest)
        } else {
            part.persist_noclobber(dest)
        }
    })
    .map_err(|e| e.error)?;
    Ok(n)
}

fn save_new(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::hard_link(from, to).or_else(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            return Err(e);
        }
        staged_copy(from, to, false).map(|_| ())
    })
}

impl Queue {
    /// Puts every ready mzML in the folder `dest` (a hard link where the system allows, else a copy). `names` maps a page file to the name it is saved under (the
    /// names of `mzlab_core::samples::mzml_names` the page asked for with «Name files by sample name»); a file it does not list keeps its own. A name that
    /// is not a bare `.mzML` file name is not used (the file keeps its own, said in `own`); a file already there with other bytes is left as it is (said in
    /// `kept`), as `mzlab-cli file convert` does: nothing is replaced unless the user removes it.
    pub(crate) fn save(&self, dest: &Path, names: &HashMap<String, String>) -> Result<Saved> {
        std::fs::create_dir_all(dest).map_err(|e| io_error(&e))?;
        let files: Vec<(PathBuf, Option<String>, Option<String>)> = lock(&self.inner)
            .jobs
            .iter()
            .filter(|j| j.phase == Phase::Done)
            .flat_map(|j| {
                j.files.iter().map(|f| {
                    let page = j
                        .names
                        .iter()
                        .find(|(_, id)| file_of(j, *id).as_ref() == Some(f))
                        .and_then(|(n, _)| names.get(n));
                    let by = page.filter(|n| plain_mzml_name(n)).cloned();
                    let refused = page.filter(|n| !plain_mzml_name(n)).cloned();
                    (f.clone(), by, refused)
                })
            })
            .collect();
        let mut out = Saved::default();
        let mut failed = Vec::new();
        for (f, by, refused) in files {
            let Some(own) = f.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            let name = by.unwrap_or_else(|| own.clone());
            if refused.is_some() {
                out.own.push(own);
            }
            let to = dest.join(&name);
            if to.exists() {
                // the same bytes (a second save of the same file) is a file saved; other bytes are never replaced
                if same_bytes(&f, &to) {
                    out.saved += 1;
                } else {
                    out.kept.push(name);
                }
                continue;
            }
            match save_new(&f, &to) {
                Ok(()) => out.saved += 1,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => out.kept.push(name),
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
        if !failed.is_empty() {
            return Err(io_error(&std::io::Error::other(failed.join("; "))));
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "conv_save_tests.rs"]
mod tests;
