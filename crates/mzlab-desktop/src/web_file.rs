//! The page of the app in one file (`web.pack`, written by `web_file.py`). On a Mac it is beside the program, which is two programs there, one for each
//! processor, and would hold the page twice; on Windows and Linux it is compiled in. Layout: `mzweb/2\n`, length of the index (u64, little endian), index
//! `[[path, start, stored, size, form], ...]`, then the files: as they are (form 0), brotli (1), or an mzML whose arrays were unpacked before brotli
//! (2: the bytes one after the other; 3: by column, the difference of each number from the one before). A file is unpacked when the window asks for it.

use std::collections::HashMap;
use std::io::{Error, ErrorKind, Read, Result};
use std::path::{Path, PathBuf};

use base64::Engine;
use rayon::prelude::*;

const MAGIC: &[u8] = b"mzweb/2\n";
const HEAD: usize = MAGIC.len() + 8;
const HOLE: &[u8] = b"<binary></binary>";
/// The name of the file in `Contents/Resources` (`tauri.macos.conf.json`).
pub const NAME: &str = "web.pack";

struct Part {
    start: usize,
    stored: usize,
    size: usize,
    form: u8,
}

type Bytes = Box<dyn AsRef<[u8]> + Send + Sync>;

pub struct WebFile {
    map: Bytes,
    parts: HashMap<String, Part>,
}

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, format!("{NAME}: {what}"))
}

/// Where the page of a bundle is: `Foo.app/Contents/MacOS/mzlab` -> `Foo.app/Contents/Resources/web.pack`.
pub fn beside(exe: &Path) -> Option<PathBuf> {
    Some(exe.parent()?.parent()?.join("Resources").join(NAME))
}

/// The columns of 8-byte differences back to the numbers; bytes that are not whole numbers were left as they are.
fn numbers(b: &[u8]) -> Vec<u8> {
    let n = b.len() / 8;
    if !b.len().is_multiple_of(8) {
        return b.to_vec();
    }
    let mut v = 0u64;
    (0..n)
        .flat_map(|i| {
            let d: [u8; 8] = std::array::from_fn(|k| b[k * n + i]);
            v = v.wrapping_add(u64::from_le_bytes(d));
            v.to_le_bytes()
        })
        .collect()
}

/// The mzML from its unpacked form: how many arrays (u32, little endian), their lengths (u32), the arrays, the text with an empty `<binary>` for each.
fn mzml(b: &[u8], size: usize, columns: bool) -> Option<Vec<u8>> {
    let word = |i: usize| Some(u32::from_le_bytes(*b.get(4 * i..)?.first_chunk()?) as usize);
    let n = word(0)?;
    let mut at = n.checked_add(1)?.checked_mul(4)?;
    let mut arrays = Vec::with_capacity(n.min(b.len() / 4));
    for i in 1..=n {
        let end = at.checked_add(word(i)?)?;
        arrays.push(b.get(at..end)?);
        at = end;
    }
    let text = b.get(at..)?;
    let streams: Vec<String> = arrays
        .par_iter()
        .map(|a| {
            if a.is_empty() {
                return String::new();
            }
            let z = if columns {
                crate::zlib_six::compress(&numbers(a))
            } else {
                crate::zlib_six::compress(a)
            };
            base64::engine::general_purpose::STANDARD.encode(z)
        })
        .collect();
    let mut out = Vec::with_capacity(size);
    let mut from = 0;
    let mut holes = memchr::memmem::find_iter(text, HOLE);
    for s in &streams {
        let to = holes.next()? + "<binary>".len();
        out.extend_from_slice(&text[from..to]);
        out.extend_from_slice(s.as_bytes());
        from = to;
    }
    out.extend_from_slice(&text[from..]);
    holes.next().is_none().then_some(out)
}

impl WebFile {
    /// The page in a file of its own.
    pub fn open(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path)?;
        // SAFETY: the file is inside the installed bundle; an update puts a new bundle in place and does not write in this one
        Self::read(Box::new(unsafe { memmap2::Mmap::map(&file)? }))
    }

    /// Reads the index; a page cut short or with parts out of place is refused here, before a window opens.
    pub fn read(map: Bytes) -> Result<Self> {
        let all = (*map).as_ref();
        let long = all
            .strip_prefix(MAGIC)
            .and_then(|b| b.first_chunk::<8>())
            .ok_or_else(|| bad("not the page of the app"))?;
        let body = usize::try_from(u64::from_le_bytes(*long))
            .ok()
            .and_then(|n| n.checked_add(HEAD))
            .filter(|n| *n <= all.len())
            .ok_or_else(|| bad("cut short"))?;
        let index: Vec<(String, usize, usize, usize, u8)> =
            serde_json::from_slice(&all[HEAD..body]).map_err(|_| bad("unreadable index"))?;
        let mut parts = HashMap::with_capacity(index.len());
        let mut at = body;
        for (name, start, stored, size, form) in index {
            if body.checked_add(start) != Some(at) || stored > size || form > 3 {
                return Err(bad("unreadable index"));
            }
            parts.insert(
                name,
                Part {
                    start: at,
                    stored,
                    size,
                    form,
                },
            );
            at = at.checked_add(stored).ok_or_else(|| bad("cut short"))?;
        }
        if at != all.len() {
            return Err(bad("cut short"));
        }
        Ok(Self { map, parts })
    }

    /// The bytes of a file of the page (`/static/app.css`); None when the page has no such file or it cannot be read.
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        let p = self.parts.get(name)?;
        let stored = (*self.map).as_ref().get(p.start..p.start + p.stored)?;
        if p.form == 0 {
            return Some(stored.to_vec());
        }
        let mut out = Vec::with_capacity(p.size);
        brotli_decompressor::Decompressor::new(stored, 1 << 16)
            .read_to_end(&mut out)
            .ok()?;
        if p.form > 1 {
            out = mzml(&out, p.size, p.form == 3)?;
        }
        (out.len() == p.size).then_some(out)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }
}

#[cfg(test)]
#[path = "web_file_tests.rs"]
mod tests;
