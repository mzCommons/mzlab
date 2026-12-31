//! Stage each authorized import beside its destination. A hard link publishes
//! the complete archive in one operation without replacing any existing entry.
use super::{build, Batch, Origin, Report};
use crate::error::{Error, Result};
use crate::io::FileIo;
use mzlab_core::partial;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

impl Batch {
    /// The caller authorizes the input and the destination in a trusted, writable
    /// directory. Duplicate inputs create no files. Filesystems without hard links
    /// return an I/O error rather than exposing an incomplete library.
    pub fn publish(&mut self, name: &str, input: &[u8], destination: &Path) -> Result<Report> {
        self.process(input, |digest| stage(name, input, digest, destination))
    }
}

fn stage(name: &str, input: &[u8], digest: &str, destination: &Path) -> Result<(Origin, u32)> {
    let dir = destination.parent().ok_or_else(io_error)?;
    let target = destination.file_name().ok_or_else(io_error)?;
    let (_scratch_path, scratch) = temporary(dir, target)?;
    let (staged, output) = temporary(dir, target)?;
    let mut sink = FileIo::new(output.try_clone().map_err(|_| io_error())?);
    let result = build(name, input, digest, FileIo::new(scratch), &mut sink)?;
    output.sync_all().map_err(|_| io_error())?;
    partial::settle(|| fs::hard_link(&staged.path, destination)).map_err(|_| io_error())?;
    Ok(result)
}

fn io_error() -> Error {
    Error::new("lib.err.io")
}

struct Temporary {
    path: PathBuf,
    _held: partial::Partial,
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn temporary(dir: &Path, target: &std::ffi::OsStr) -> Result<(Temporary, File)> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let mut options = File::options();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    loop {
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(format!(".mzlab-import-{}-{serial}.tmp", std::process::id()));
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(target))
        {
            continue;
        }
        match partial::create(&path, || options.open(&path)) {
            Ok((file, held)) => return Ok((Temporary { path, _held: held }, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(io_error()),
        }
    }
}

/// Source is the zero-based input argument. Duplicate positions index the full
/// returned list, including skipped files. Only a new archive has a destination.
#[derive(Debug)]
pub struct PathReport {
    pub source: usize,
    /// Authorized local path for diagnostics. Clients decide which name to display.
    pub input: PathBuf,
    pub destination: Option<PathBuf>,
    pub result: Result<Report>,
}

/// Expand folders in name order, preserving argument order. Authorize the full
/// list before publishing anything. The caller must supply stable input trees,
/// a trusted existing output directory and a policy covering canonical paths.
/// This routine never follows a discovered symlink and reads one file at a time.
pub fn publish_paths(
    inputs: &[PathBuf],
    output: &Path,
    allowed: impl Fn(&Path) -> bool,
) -> Result<Vec<PathReport>> {
    if !allowed(output) || !output.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(io_error());
    }
    let mut pending: Vec<_> = inputs.iter().cloned().enumerate().rev().collect();
    let mut files = Vec::new();
    while let Some((source, path)) = pending.pop() {
        if !allowed(&path) {
            return Err(io_error());
        }
        let meta = path.symlink_metadata();
        if meta.as_ref().is_ok_and(|m| m.is_dir())
            && let Ok(children) = children(&path)
        {
            pending.extend(children.into_iter().rev().map(|p| (source, p)));
            continue;
        }
        let dest = output.join(format!("library-{:06}.mzlib", files.len() + 1));
        if !allowed(&dest) {
            return Err(io_error());
        }
        files.push((source, path, dest, meta.is_ok_and(|m| m.is_file())));
    }
    let mut batch = Batch::default();
    let mut reports = Vec::with_capacity(files.len());
    for (source, path, dest, regular) in files {
        let bytes = if regular { fs::read(&path).ok() } else { None };
        let result = match (path.file_name().and_then(|n| n.to_str()), bytes) {
            (Some(name), Some(data)) => batch.publish(name, &data, &dest),
            _ => {
                batch.next += 1;
                Err(io_error())
            }
        };
        reports.push(PathReport {
            source,
            input: path,
            destination: matches!(result, Ok(Report::Imported { .. })).then_some(dest),
            result,
        });
    }
    Ok(reports)
}

fn children(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    use mzlab_picchi::sortc::SortC;
    let mut paths = fs::read_dir(dir)?
        .map(|item| item.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.sortc_by(|a, b| a.cmp(b));
    Ok(paths)
}
