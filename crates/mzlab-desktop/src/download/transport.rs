//! Optional wire representation. The old slim manifest stays valid for older clients and ZIPs.
use super::{check_cancel, DlError, Package, Piece};
use mzlab_lib::io::{FileIo, Sink};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Transport {
    pub format: String,
    pub size: u64,
    pub sha256: String,
    pub pieces: Vec<Piece>,
}

fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub(super) fn selected(p: &Package) -> Result<Option<&Transport>, DlError> {
    let Some(t) = p.transport.as_ref().filter(|t| t.format == "mzlt/1") else {
        return Ok(None);
    };
    if p.index.as_deref() != Some("rebuild")
        || p.full.is_none()
        || p.size > 512 << 20
        || t.size == 0
        || t.size >= p.size
        || !digest(&p.sha256)
        || !digest(&t.sha256)
        || t.pieces.len() > 999
        || t.pieces.iter().enumerate().any(|(i, b)| {
            b.file != format!("{}/zstd/{i:03}.bin", p.id)
                || !digest(&b.sha256)
                || !(1..=4 << 20).contains(&b.size)
        })
        || t.pieces.iter().map(|b| b.size).sum::<u64>() != t.size
    {
        return Err(DlError::new(
            "lib.dl.err.catalog",
            format!("transport of {}", p.id),
        ));
    }
    Ok(Some(t))
}

struct Target<'a> {
    file: File,
    cancel: &'a AtomicBool,
    hash: Sha256,
    head: Vec<u8>,
    io: Option<std::io::Error>,
}

impl Sink for Target<'_> {
    fn write_at(&mut self, _: u64, data: &[u8]) -> mzlab_lib::Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(mzlab_lib::Error::new("lib.dl.err.cancelled"));
        }
        if let Err(e) = self.file.write_all(data) {
            let error = mzlab_lib::Error::new("lib.dl.err.io").with("detail", &e);
            self.io = Some(e);
            return Err(error);
        }
        self.hash.update(data);
        self.head.extend(data.iter().take(36 - self.head.len()));
        Ok(())
    }
}

/// Keep pieces for a retry. The installed library is not touched until after index verification.
pub(super) fn restore(path: &Path, p: &Package, cancel: &AtomicBool) -> Result<Vec<u8>, DlError> {
    check_cancel(cancel)?;
    let tmp = path.with_extension("restore.part");
    if tmp.exists() {
        fs::remove_file(&tmp).map_err(DlError::io)?;
    }
    let input = FileIo::new(File::open(path).map_err(DlError::io)?);
    let file = File::options()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(DlError::io)?;
    let result = (|| {
        let mut out = Target {
            file,
            cancel,
            hash: Sha256::new(),
            head: Vec::new(),
            io: None,
        };
        let restored = mzlab_lib::transport::restore(&input, &mut out, p.size, &p.sha256);
        drop(input);
        drop(out.file);
        check_cancel(cancel)?;
        if let Some(e) = out.io {
            return Err(DlError::io(e));
        }
        if restored.is_err()
            || out
                .hash
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                != p.sha256
        {
            return Err(DlError::new("lib.dl.err.hash", format!("slim of {}", p.id)));
        }
        fs::remove_file(path).map_err(DlError::io)?;
        fs::rename(&tmp, path).map_err(DlError::io)?;
        Ok(out.head)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

/// True if the file of the folder is already the piece (size and SHA-256).
fn piece_ok(folder: &super::Folder, rel: &str, p: &Piece) -> bool {
    match folder.stat(rel) {
        Ok(e) if e.size == p.size => folder
            .read(rel, 0, p.size)
            .is_ok_and(|b| super::sha256_hex(&b) == p.sha256),
        _ => false,
    }
}

pub(super) fn fetch(
    folder: &super::Folder,
    src: &dyn super::Source,
    rel: &str,
    p: &Piece,
    cancel: &AtomicBool,
) -> Result<(), DlError> {
    use super::{sha256_hex, LIBS_DIR};
    if !piece_ok(folder, rel, p) {
        let mut tries = 0;
        loop {
            let data = src.get(&format!("{LIBS_DIR}{}", p.file)).map_err(|e| {
                DlError::new(
                    if e.key == "update.error.offline" {
                        "lib.dl.err.offline"
                    } else {
                        "lib.dl.err.http"
                    },
                    e.detail,
                )
            })?;
            if data.len() as u64 == p.size && sha256_hex(&data) == p.sha256 {
                folder
                    .put(rel, 0, data.len() as u64, &data)
                    .map_err(|e| DlError::io(e.key))?;
                break;
            }
            tries += 1;
            if tries >= 2 {
                return Err(DlError::new("lib.dl.err.hash", p.file.clone()));
            }
            check_cancel(cancel)?;
        }
    }
    Ok(())
}
