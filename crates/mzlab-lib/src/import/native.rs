//! Stage each authorized import beside its destination. A hard link publishes
//! the complete archive in one operation without replacing any existing entry.
use super::{build, Batch, Origin, Report};
use crate::error::{Error, Result};
use crate::io::FileIo;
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
    fs::hard_link(&staged.0, destination).map_err(|_| io_error())?;
    Ok(result)
}

fn io_error() -> Error {
    Error::new("lib.err.io")
}

struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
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
        match options.open(&path) {
            Ok(file) => return Ok((Temporary(path), file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(io_error()),
        }
    }
}
