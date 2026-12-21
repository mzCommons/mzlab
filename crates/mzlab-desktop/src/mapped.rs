//! Read-only access to a file picked by the user: a memory map, or (Windows, a disk that can go away) a copy or positioned reads.
//! `unsafe` lives here, in `mapped_guard.rs` (the guard of a file that shrinks) and in `mapped_volume.rs` (the drive type).

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use memmap2::Mmap;

/// How a file is read (`mapped_volume::choose` picks it; tests force it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Map,
    Heap,
    Reads,
}

enum Back {
    Empty,
    Map(Mmap),
    /// The whole file read into memory at open.
    Heap(Vec<u8>),
    /// Positioned reads; no slice of the file exists.
    Reads {
        file: File,
        len: u64,
    },
}

/// The error of a copy that lost its disk while it was read; `rpc::io_error` turns it into `err.file.gone`.
#[derive(Debug)]
pub struct Gone(pub String);

impl std::fmt::Display for Gone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the file {} changed or its disk went away", self.0)
    }
}

impl std::error::Error for Gone {}

pub struct Mapped {
    // declared before `back`: the guard is released first, then the pages are unmapped
    #[cfg(unix)]
    guard: Option<crate::mapped_guard::Guard>,
    back: Back,
    /// A positioned read failed: the file is refused from then on.
    gone: AtomicBool,
    name: String,
}

impl Mapped {
    /// The file as one slice (`bytes`): mapped, or copied into memory when it lives on a disk that can go away (Windows).
    pub fn open(path: &Path) -> std::io::Result<Mapped> {
        Mapped::open_as(path, None, true)
    }

    /// The file for `read_at` only: `bytes` is empty. A disk that can go away (Windows) is read by position, so no map is under it.
    pub fn open_reads(path: &Path) -> std::io::Result<Mapped> {
        Mapped::open_as(path, None, false)
    }

    /// As `open` or `open_reads` with the way forced (tests).
    pub fn open_way(path: &Path, way: Way) -> std::io::Result<Mapped> {
        Mapped::open_as(path, Some(way), true)
    }

    fn open_as(path: &Path, forced: Option<Way>, slice: bool) -> std::io::Result<Mapped> {
        let mut file = File::open(path)?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let size = file.metadata()?.len();
        // An empty file has no map (mapping zero bytes fails on some systems).
        let way = if size == 0 {
            None
        } else {
            Some(forced.unwrap_or_else(|| {
                use crate::mapped_volume::{choose, volume_of, Volume};
                let v = volume_of(path);
                // a quarter of the engine's memory budget, so a copy leaves room for what is computed from it
                let heap_max = if v == Volume::Away {
                    (mzlab_core::budget::MemBudget::mb(crate::ram::native_budget_mb()).cap() / 4)
                        as u64
                } else {
                    0
                };
                choose(v, size, heap_max, slice)
            }))
        };
        let back = match way {
            None => Back::Empty,
            // SAFETY: the map is read-only and lives as long as the parse of one file. If another program truncates the file meanwhile, or its
            // disk goes away, the read faults: on Unix `mapped_guard` turns the fault into zero bytes and `check` into an error. On Windows a
            // file on a disk that can go away is not mapped (`mapped_volume.rs`).
            Some(Way::Map) => Back::Map(unsafe { Mmap::map(&file)? }),
            Some(Way::Heap) => {
                let mut v = Vec::with_capacity(size as usize);
                let got = file.read_to_end(&mut v);
                if got.is_err() || v.len() as u64 != size {
                    return Err(std::io::Error::other(Gone(name)));
                }
                Back::Heap(v)
            }
            Some(Way::Reads) => Back::Reads { file, len: size },
        };
        Ok(Mapped {
            #[cfg(unix)]
            guard: match &back {
                Back::Map(m) => crate::mapped_guard::watch(m.as_ptr(), m.len()),
                _ => None,
            },
            back,
            gone: AtomicBool::new(false),
            name,
        })
    }

    /// The bytes of the file; empty for a file opened with `open_reads` (use `read_at`).
    pub fn bytes(&self) -> &[u8] {
        match &self.back {
            Back::Map(m) => m,
            Back::Heap(v) => v,
            Back::Empty | Back::Reads { .. } => &[],
        }
    }

    /// The size of the file when it was opened.
    pub fn len(&self) -> u64 {
        match &self.back {
            Back::Reads { len, .. } => *len,
            _ => self.bytes().len() as u64,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Fills `buf` from `off`: an out-of-range read is a read error, a file that shrank or lost its disk is `err.file.gone`.
    pub fn read_at(&self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        let end = off
            .checked_add(buf.len() as u64)
            .filter(|e| *e <= self.len());
        let Some(end) = end else {
            return Err(mzlab_core::idxread::read_error(off, buf.len()));
        };
        match &self.back {
            Back::Reads { file, .. } => {
                if self.gone.load(Relaxed) || read_exact_at(file, buf, off).is_err() {
                    self.gone.store(true, Relaxed);
                }
            }
            _ => buf.copy_from_slice(&self.bytes()[off as usize..end as usize]),
        }
        self.check() // after the copy: a file that shrank under the map is an error, not zeros
    }

    /// `err.file.gone` once a read of this file found it shorter than when it was opened, or its disk gone: bytes read from it since
    /// may be zeros, so every result computed from them is refused. Call it AFTER the bytes were used.
    #[inline]
    pub fn check(&self) -> mzlab_core::Result<()> {
        #[cfg(unix)]
        let lost = self.guard.as_ref().is_some_and(|g| g.gone());
        #[cfg(not(unix))]
        let lost = false;
        if lost || self.gone.load(Relaxed) {
            return Err(mzlab_core::Error::new("err.file.gone").with("name", &self.name));
        }
        Ok(())
    }
}

#[cfg(unix)]
fn read_exact_at(file: &File, buf: &mut [u8], off: u64) -> std::io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, buf, off)
}

#[cfg(windows)]
fn read_exact_at(file: &File, buf: &mut [u8], off: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    let mut at = 0;
    while at < buf.len() {
        match file.seek_read(&mut buf[at..], off + at as u64)? {
            0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            n => at += n,
        }
    }
    Ok(())
}

/// A reader of a maker's file (`Lettore`) kept between two requests of the page. The engine is behind one `Mutex`: the reader is only ever used by the
/// thread that holds it.
pub struct Held(pub Box<dyn mzlab_core::readers::Reader>);

// SAFETY: a `Lettore` is not `Send` only because the trait does not say so (the site's readers read through JavaScript). Here every member is a
// `MapAt` (an `Arc<Mapped>`, which is `Send + Sync`), the reader is created in this crate and never cloned or shared, and it is used only under the
// engine's `Mutex`: moving the whole value to another thread leaves no other handle to anything inside it.
unsafe impl Send for Held {}

#[cfg(test)]
#[path = "mapped_tests.rs"]
mod tests;
