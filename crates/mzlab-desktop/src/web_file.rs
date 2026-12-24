//! The page of the app in one file (`web.pack`, written by `web_file.py`), for the Mac: the program there is two programs, one for each processor,
//! and a page compiled into it is in both. Layout: `mzweb/1\n`, length of the index (u64, little endian), index `[[path, start, stored, size], ...]`,
//! then the files, zstd each (as they are when stored == size). The file is mapped: a page part is read when the window asks for it.

use std::collections::HashMap;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};

const MAGIC: &[u8] = b"mzweb/1\n";
const HEAD: usize = MAGIC.len() + 8;
/// The name of the file in `Contents/Resources` (`tauri.macos.conf.json`).
pub const NAME: &str = "web.pack";

struct Part {
    start: usize,
    stored: usize,
    size: usize,
}

pub struct WebFile {
    map: memmap2::Mmap,
    parts: HashMap<String, Part>,
}

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, format!("{NAME}: {what}"))
}

/// Where the page of a bundle is: `Foo.app/Contents/MacOS/mzlab` -> `Foo.app/Contents/Resources/web.pack`.
pub fn beside(exe: &Path) -> Option<PathBuf> {
    Some(exe.parent()?.parent()?.join("Resources").join(NAME))
}

impl WebFile {
    /// Reads the index; a file cut short or with parts out of place is refused here, before a window opens.
    pub fn open(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path)?;
        // SAFETY: the file is inside the installed bundle; an update puts a new bundle in place and does not write in this one
        let map = unsafe { memmap2::Mmap::map(&file)? };
        let long = map
            .strip_prefix(MAGIC)
            .and_then(|b| b.first_chunk::<8>())
            .ok_or_else(|| bad("not the page of the app"))?;
        let body = usize::try_from(u64::from_le_bytes(*long))
            .ok()
            .and_then(|n| n.checked_add(HEAD))
            .filter(|n| *n <= map.len())
            .ok_or_else(|| bad("cut short"))?;
        let index: Vec<(String, usize, usize, usize)> =
            serde_json::from_slice(&map[HEAD..body]).map_err(|_| bad("unreadable index"))?;
        let mut parts = HashMap::with_capacity(index.len());
        let mut at = body;
        for (name, start, stored, size) in index {
            if body.checked_add(start) != Some(at) || stored > size {
                return Err(bad("unreadable index"));
            }
            parts.insert(
                name,
                Part {
                    start: at,
                    stored,
                    size,
                },
            );
            at = at.checked_add(stored).ok_or_else(|| bad("cut short"))?;
        }
        if at != map.len() {
            return Err(bad("cut short"));
        }
        Ok(Self { map, parts })
    }

    /// The bytes of a file of the page (`/static/app.css`); None when the page has no such file or it cannot be read.
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        let p = self.parts.get(name)?;
        let stored = self.map.get(p.start..p.start + p.stored)?;
        if p.stored == p.size {
            return Some(stored.to_vec());
        }
        let mut out = Vec::with_capacity(p.size);
        ruzstd::decoding::StreamingDecoder::new(stored)
            .ok()?
            .read_to_end(&mut out)
            .ok()?;
        (out.len() == p.size).then_some(out)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }
}

#[cfg(test)]
#[path = "web_file_tests.rs"]
mod tests;
