//! The samples of a maker's file (`.raw`, `.wiff` + `.wiff.scan`, a `.D` folder) read as they are, no mzML written: the native twin of
//! `mzlab-wasm/src/natives.rs`. A dataset is a `FileSet` of memory-mapped members opened with the readers of the registry (`readers::open`); a slot is
//! sample `c` of a dataset, and the routes that read the file besides its index read the `guscio` of the sample (the mzML without its spectra) and the
//! reader. The registered file of such a sample is an entry of the store with `nat` (`store.rs`).

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use mzlab_core::idxread::ReadAt;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::{Error, Result};

use crate::shape::Shape;

use crate::mapped::{Held, Mapped, Way};
use crate::rpc::MapAt;

#[path = "natives_warm.rs"]
pub(crate) mod warm;

/// Readers kept open at once (a `.wiff` holds its container in memory).
pub(super) const OPEN: usize = 4;
/// Bytes of `guscio` kept at once.
pub(super) const SHELLS: usize = 32 << 20;

/// The SHA-1 of the members an index build of this run hashed (`build_nat` takes every fingerprint on its second thread), by path, size and time
/// of change: a reader opened later for the same file does not read the whole of it again for the header of its mzML (`guscio`, at `lr_entry`).
static SHA1: Mutex<Option<HashMap<Stamp, String>>> = Mutex::new(None);
type Stamp = (PathBuf, u64, Option<std::time::SystemTime>);

fn stamp(path: &std::path::Path, dim: u64) -> Stamp {
    let changed = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    (path.to_path_buf(), dim, changed)
}

/// Keeps the SHA-1 of `members` from the fingerprints `prints` taken of them, in their order.
pub(crate) fn remember_sha1(members: &[(String, PathBuf)], prints: &[(u64, String)]) {
    if prints.len() != members.len() {
        return;
    }
    let mut g = SHA1.lock().unwrap_or_else(|e| e.into_inner());
    let known = g.get_or_insert_with(HashMap::new);
    for ((_, path), (dim, sha1)) in members.iter().zip(prints) {
        if !sha1.is_empty() {
            known.insert(stamp(path, *dim), sha1.clone());
        }
    }
}

fn known_sha1(path: &std::path::Path, dim: u64) -> Option<String> {
    let g = SHA1.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()?.get(&stamp(path, dim)).cloned()
}

/// The members of a dataset mapped from the disk.
pub(crate) fn fileset(members: &[(String, PathBuf)]) -> Result<FileSet> {
    Ok(fileset_maps(members, None)?.0)
}

/// `fileset` and the maps its members read from.
fn fileset_maps(
    members: &[(String, PathBuf)],
    way: Option<Way>,
) -> Result<(FileSet, Vec<Arc<Mapped>>)> {
    if members.len() > 64 {
        mzlab_lettori::folder::allow_open_files();
    }
    let (mut out, mut maps) = (Vec::new(), Vec::new());
    for (name, path) in members {
        let map = match way {
            Some(w) => Mapped::open_way(path, w),
            None => Mapped::open_reads(path),
        };
        let map = Arc::new(map.map_err(|e| crate::rpc::io_error(&e))?);
        let dim = map.len();
        maps.push(map.clone());
        out.push(Member {
            name: name.clone(),
            dim,
            data: Box::new(MapAt(map)),
            sha1: known_sha1(path, dim),
        });
    }
    Ok((FileSet { members: out }, maps))
}

/// A reader kept open between two requests, with the maps of its members.
pub(super) struct Open {
    pub(super) l: Held,
    maps: Vec<Arc<Mapped>>,
}

impl Open {
    /// The members mapped, or read as `way` says.
    pub(super) fn new(
        members: &[(String, PathBuf)],
        shape: Shape,
        way: Option<Way>,
    ) -> Result<Open> {
        let (set, maps) = fileset_maps(members, way)?;
        let l = Held(shape.of(mzlab_lettori::open(set, &Limits::desktop())?));
        Ok(Open { l, maps })
    }

    /// `err.file.gone` when the disk of a member went away under this reader: it answers nothing any more, also when the disk is back.
    pub(super) fn lost(&self) -> Option<Error> {
        self.maps.iter().find_map(|m| m.check().err())
    }
}

/// The reader of a dataset, its scans read as `shape` says.
pub(crate) fn open(members: &[(String, PathBuf)], shape: Shape) -> Result<Box<dyn Reader>> {
    let l = mzlab_lettori::open(fileset(members)?, &Limits::desktop())?;
    Ok(shape.of(l))
}

/// `open` for the one sample `id` of a dataset: a `.wiff` decodes the scan blocks of that injection alone.
pub(crate) fn open_one(
    members: &[(String, PathBuf)],
    shape: Shape,
    id: u32,
) -> Result<Box<dyn Reader>> {
    let l = mzlab_lettori::open_sample(fileset(members)?, &Limits::desktop(), Some(id))?;
    Ok(shape.of(l))
}

/// `open_one` for an export of the scans: a profile stays one whatever its size.
pub(crate) fn open_whole(
    members: &[(String, PathBuf)],
    shape: Shape,
    id: u32,
) -> Result<Box<dyn Reader>> {
    let l = mzlab_lettori::open_sample(fileset(members)?, &Limits::desktop(), Some(id))?;
    Ok(shape.whole(l))
}

/// The samples of a dataset: the JSON `samples_list/1` of `readers::list_samples`, the listing the site gives too; with `listing` a `.wiff` is listed from its
/// container and index alone (the `.wiff.scan` is not read).
pub(crate) fn samples(members: &[(String, PathBuf)], listing: bool) -> Result<String> {
    let mut l = if listing {
        mzlab_lettori::open_listing(fileset(members)?, &Limits::desktop())?
    } else {
        open(members, Shape::default())?
    };
    Ok(mzlab_core::readers::list_samples(&mut *l))
}

pub(super) struct Dataset {
    pub(super) members: Vec<(String, PathBuf)>,
    pub(super) shape: Shape,
    pub(super) l: Option<Open>,
    pub(super) used: u64,
}

/// The datasets of the session and which sample of which dataset each slot is.
#[derive(Default)]
pub struct Nativi {
    pub(super) sets: HashMap<String, Dataset>,
    pub(super) slots: HashMap<u32, (String, usize)>,
    pub(super) shells: HashMap<(String, usize), Arc<Vec<u8>>>,
    pub(super) order: VecDeque<(String, usize)>,
    pub(super) clock: u64,
}

/// What the routes read for a slot: the mzML of a file of the disk, or the `guscio` of a sample with its reader (`ReadAt::lettore`).
pub(crate) enum Src<'a> {
    Map(MapAt),
    Nat {
        g: Arc<Vec<u8>>,
        l: &'a mut dyn Reader,
        c: usize,
    },
}

impl ReadAt for Src<'_> {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> Result<()> {
        match self {
            Src::Map(m) => m.read_at(off, buf),
            Src::Nat { g, .. } => {
                let end = (off as usize).checked_add(buf.len());
                let s = end
                    .and_then(|e| g.get(off as usize..e))
                    .ok_or_else(|| Error::new("error.badIndex"))?;
                buf.copy_from_slice(s);
                Ok(())
            }
        }
    }

    fn reader(&mut self) -> Option<(&mut dyn Reader, usize)> {
        match self {
            Src::Map(_) => None,
            Src::Nat { l, c, .. } => Some((&mut **l, *c)),
        }
    }
}
