//! An mzML saved in UTF-16 or in a Latin encoding (`encoding="ISO-8859-1"`, `windows-1252`) as a `Lettore`. The engine reads UTF-8 bytes by offset, so the
//! whole file is transcoded first (app and CLI: to a temp file, `mzml_gz_spill`; the page: into memory, at most `Limits::byte`) and then read by the
//! reader of `mzml_numpress`, which also reads plain arrays. Another label is refused with its name, never misread.

use mzlab_core::error::{Error, Result};
use mzlab_core::readers::{Fiducia, FileSet, Limits, Reader, ReaderEntry, CONTRATTO};

use crate::xml_enc::{sniff, Enc, Utf8Of};

pub const ENTRY: ReaderEntry = ReaderEntry {
    id: "mzml-enc",
    contratto: CONTRATTO,
    estensioni: &[".mzml"],
    riconosci: recognize,
    open,
};

/// The transcoded bytes in a temp file read by offset (app and CLI); the file goes away with the value.
#[cfg(not(target_arch = "wasm32"))]
mod spill {
    use mzlab_core::error::{Error, Result};
    use mzlab_core::idxread::ReadAt;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SERIAL: AtomicU64 = AtomicU64::new(0);

    struct Spill {
        file: File,
        path: PathBuf,
        _held: mzlab_core::partial::Partial,
    }

    impl ReadAt for Spill {
        fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
            self.file.read_at(off, buf)
        }
    }

    impl Drop for Spill {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn disk_full(detail: impl std::fmt::Display) -> Error {
        Error::new("err.file.diskFull").with("detail", detail)
    }

    /// Beside the index cache when `MZLAB_CACHE` names an existing folder, else the system temp folder (as the gzip spill does).
    pub(super) fn from_reader(src: &mut dyn Read, _need: u64) -> Result<(Box<dyn ReadAt>, u64)> {
        let dir = match std::env::var_os("MZLAB_CACHE").map(PathBuf::from) {
            Some(d) if d.is_dir() => d,
            _ => std::env::temp_dir(),
        };
        let path = dir.join(format!(
            "mzlab-enc-{}-{}.tmp",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        let (file, _held) = mzlab_core::partial::create(&path, || {
            OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&path)
        })
        .map_err(disk_full)?;
        // from here the guard removes the file on every exit
        let mut spill = Spill { file, path, _held };
        let mut block = vec![0u8; 1 << 20];
        let mut total = 0u64;
        loop {
            let n = src
                .read(&mut block)
                .map_err(|e| Error::new("err.file.xml").with("detail", e))?;
            if n == 0 {
                break;
            }
            spill.file.write_all(&block[..n]).map_err(disk_full)?;
            total += n as u64;
        }
        Ok((Box::new(spill), total))
    }
}

/// Yes when the file is in a non-UTF-8 encoding and its first bytes, decoded, show an mzML root (or the label is unknown: `open` names it).
fn recognize(fs: &mut FileSet) -> Fiducia {
    let Some(i) = fs.find(".mzml") else {
        return Fiducia::No;
    };
    let head = fs.testa(i, 64 << 10);
    match sniff(&head) {
        Ok(None) => return Fiducia::No,
        // a Latin label over ASCII bytes changes nothing: the plain reader keeps the file's own offsets (msconvert writes this label on every file)
        // and reads a later Latin byte by the label itself (`mzml::mend`)
        Ok(Some(Enc::Latin)) if head.is_ascii() => return Fiducia::No,
        _ => {}
    }
    // the root tag is ASCII in every encoding here: dropping the zero bytes of UTF-16 leaves it readable
    let ascii: Vec<u8> = head.iter().copied().filter(|b| *b != 0).collect();
    let text = String::from_utf8_lossy(&ascii);
    if text.contains("<mzML") || text.contains("<indexedmzML") {
        Fiducia::Si
    } else {
        Fiducia::No
    }
}

#[cfg(target_arch = "wasm32")]
fn transcode_mem(
    m: mzlab_core::readers::Member,
    enc: Enc,
    limits: &Limits,
) -> Result<(Box<dyn mzlab_core::idxread::ReadAt>, u64)> {
    use std::io::Read;
    let mut out = Vec::new();
    Utf8Of::new(
        std::io::BufReader::with_capacity(1 << 16, super::mzml_gz::Stream::new(m)),
        enc,
    )
    .take(limits.byte + 1)
    .read_to_end(&mut out)
    .map_err(|e| Error::new("err.file.xml").with("detail", e))?;
    if out.len() as u64 > limits.byte {
        return Err(Error::fixed_limit("mzML file transcoded", limits.byte));
    }
    let dim = out.len() as u64;
    Ok((Box::new(out), dim))
}

#[cfg(test)]
#[path = "mzml_enc_tests.rs"]
mod tests;

fn open(mut fs: FileSet, limits: &Limits) -> Result<Box<dyn Reader>> {
    let i = fs.find(".mzml").ok_or_else(|| fs.not_accepted())?;
    let head = fs.testa(i, 64 << 10);
    let enc = match sniff(&head) {
        Ok(Some(e)) => e,
        Ok(None) => return Err(fs.not_accepted()),
        Err(label) => {
            return Err(
                Error::new("err.file.xml").with("detail", format!("unsupported encoding {label}"))
            )
        }
    };
    let m = fs.members.swap_remove(i);
    let name = m.name.clone();
    #[cfg(not(target_arch = "wasm32"))]
    let (data, dim) = transcode(m, enc, limits)?;
    #[cfg(target_arch = "wasm32")]
    let (data, dim) = transcode_mem(m, enc, limits)?;
    let set = FileSet {
        members: vec![mzlab_core::readers::Member {
            name,
            dim,
            data,
            sha1: None,
        }],
    };
    super::mzml_numpress::open(set, limits)
}

#[cfg(not(target_arch = "wasm32"))]
fn transcode(
    m: mzlab_core::readers::Member,
    enc: Enc,
    limits: &Limits,
) -> Result<(Box<dyn mzlab_core::idxread::ReadAt>, u64)> {
    let _ = limits;
    let need = m.dim;
    let mut src = Utf8Of::new(
        std::io::BufReader::with_capacity(1 << 16, super::mzml_gz::Stream::new(m)),
        enc,
    );
    spill::from_reader(&mut src, need)
}
