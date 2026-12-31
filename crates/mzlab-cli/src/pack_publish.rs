//! Stage the parts and manifest next to their destinations. Keep any replaced
//! files until the last rename succeeds, so a failed repack can be undone.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use mzlab_core::error::Error;
use mzlab_core::pack::{self, PartSink};
use mzlab_core::partial;

pub(crate) fn out_err(e: impl ToString) -> Error {
    Error::new("err.run.output").with("detail", e)
}

struct Output {
    tmp: PathBuf,
    to: PathBuf,
    backup: Option<PathBuf>,
    published: bool,
    _held: partial::Partial,
}

impl Output {
    fn install(&mut self, force: bool, backup: PathBuf) -> io::Result<()> {
        match self.to.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
            Ok(m) if force && m.is_file() => {
                fs::rename(&self.to, &backup)?;
                self.backup = Some(backup);
            }
            Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
        }
        fs::rename(&self.tmp, &self.to)?;
        self.published = true;
        Ok(())
    }

    fn undo(&self) -> io::Result<()> {
        // A failed install can already have moved the previous file aside.
        match &self.backup {
            Some(path) => fs::rename(path, &self.to),
            None if self.published => fs::remove_file(&self.to),
            None => Ok(()),
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if !self.published {
            let _ = fs::remove_file(&self.tmp);
        }
    }
}

pub(super) struct DirSink {
    dir: PathBuf,
    name: String,
    cur: Option<(usize, BufWriter<File>)>,
    made: Vec<Output>,
}

impl DirSink {
    pub(super) fn new(dir: PathBuf, name: String) -> Self {
        Self {
            dir,
            name,
            cur: None,
            made: Vec::new(),
        }
    }

    pub(super) fn count(&self) -> usize {
        self.made.len()
    }

    pub(super) fn contains(&self, path: &Path) -> bool {
        self.made.iter().any(|o| o.to == path)
    }

    fn stage(&mut self, tmp: PathBuf, to: PathBuf) -> Result<File, Error> {
        let (f, held) = partial::create(&tmp, || File::create_new(&tmp))
            .map_err(|e| out_err(format!("{}: {e}", tmp.display())))?;
        self.made.push(Output {
            tmp,
            to,
            backup: None,
            published: false,
            _held: held,
        });
        Ok(f)
    }

    pub(super) fn finish(&mut self) -> Result<(), Error> {
        if let Some((_, mut w)) = self.cur.take() {
            w.flush().map_err(out_err)?;
        }
        Ok(())
    }

    /// Keep the backups on the same filesystem and never reuse an existing folder.
    pub(super) fn commit(
        &mut self,
        manifest: &Path,
        text: &str,
        force: bool,
        log: &mut String,
    ) -> Result<(), Error> {
        let tmp = self.dir.join(format!(".{}.pack.json.tmp", self.name));
        self.stage(tmp, manifest.to_owned())?
            .write_all(text.as_bytes())
            .map_err(out_err)?;
        let saved = self.dir.join(format!(".{}.mzpack-backup", self.name));
        // noted as a folder: it goes only while it is empty, a backup in it stays
        let ((), _held) = partial::create(&saved, || fs::create_dir(&saved))
            .map_err(|e| out_err(format!("{}: {e}", saved.display())))?;
        let result = partial::settle(|| self.install_all(&saved, force));
        if result.is_ok() {
            for path in self.made.iter().filter_map(|o| o.backup.as_ref()) {
                if let Err(e) = fs::remove_file(path) {
                    log.push_str(&format!(
                        "could not remove backup {}: {e}\n",
                        path.display()
                    ));
                }
            }
        }
        if let Err(e) = fs::remove_dir(&saved) {
            log.push_str(&format!("kept backup folder {}: {e}\n", saved.display()));
        }
        result
    }

    fn install_all(&mut self, saved: &Path, force: bool) -> Result<(), Error> {
        for i in 0..self.made.len() {
            let output = &mut self.made[i];
            if let Err(e) = output.install(force, saved.join(i.to_string())) {
                let mut detail = format!("{}: {e}", output.to.display());
                for file in self.made[..=i].iter().rev() {
                    if let Err(e) = file.undo() {
                        detail
                            .push_str(&format!("; rollback failed for {}: {e}", file.to.display()));
                        if let Some(path) = &file.backup {
                            detail.push_str(&format!(" (backup: {})", path.display()));
                        }
                    }
                }
                return Err(out_err(detail));
            }
        }
        Ok(())
    }
}

impl PartSink for DirSink {
    fn put(&mut self, part: usize, bytes: &[u8]) -> Result<(), Error> {
        if self.cur.as_ref().is_none_or(|(i, _)| *i != part) {
            self.finish()?;
            let name = pack::part_name(&self.name, part);
            let f = self.stage(
                self.dir.join(format!(".{name}.mzpack-tmp")),
                self.dir.join(name),
            )?;
            self.cur = Some((part, BufWriter::with_capacity(1 << 20, f)));
        }
        match self.cur.as_mut() {
            Some((_, w)) => w.write_all(bytes).map_err(out_err),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "pack_publish_tests.rs"]
mod tests;
