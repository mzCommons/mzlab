//! Which way a file is read: a memory map, a copy in memory, or positioned reads. A map of a file whose disk goes away ends the process on
//! Windows (the read raises `EXCEPTION_IN_PAGE_ERROR`, and pages cannot be swapped under a view as `mapped_guard.rs` does on Unix), so there a
//! file on a removable disk, a disc, a network share or an unknown volume is not mapped. Unix and local fixed disks keep the map.

use std::path::Path;

use crate::mapped::Way;

/// Where a file lives, as far as losing it is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Volume {
    /// A fixed or RAM disk: it does not go away under a running program.
    Local,
    /// Removable, optical, remote or unknown: the disk can go away while the file is read.
    Away,
}

/// `GetDriveTypeW` result to a volume: 3 fixed and 6 RAM disk are local; 0 unknown, 1 no root, 2 removable, 4 remote and 5 optical are away.
#[cfg_attr(not(windows), allow(dead_code))] // Windows asks the system; the table is tested everywhere
pub(crate) fn classify_drive(kind: u32) -> Volume {
    match kind {
        3 | 6 => Volume::Local,
        _ => Volume::Away,
    }
}

/// The way to read a file of `size` bytes. A copy needs `size <= heap_max`; `slice` says the caller needs the whole file as one slice
/// (a parser), otherwise it reads by position (`ReadAt`) and never needs the copy.
pub(crate) fn choose(volume: Volume, size: u64, heap_max: u64, slice: bool) -> Way {
    match (volume, slice) {
        (Volume::Local, _) => Way::Map,
        (Volume::Away, false) => Way::Reads,
        (Volume::Away, true) if size <= heap_max => Way::Heap,
        // too big to copy within the budget: the map as before; a lost disk is then not covered, and the caller says so in the docs
        (Volume::Away, true) => Way::Map,
    }
}

#[cfg(not(windows))]
pub(crate) fn volume_of(_path: &Path) -> Volume {
    Volume::Local // the SIGBUS guard covers the map (`mapped_guard.rs`)
}

#[cfg(windows)]
pub(crate) fn volume_of(path: &Path) -> Volume {
    use std::path::{Component, Prefix};
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let root: Vec<u16> = match abs.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => format!("{}:\\", d as char)
                .encode_utf16()
                .chain([0])
                .collect(),
            // a share (`\\server\share`) or a device path: not a disk we know is fixed
            _ => return Volume::Away,
        },
        _ => return Volume::Away,
    };
    // SAFETY: `root` is a NUL-terminated UTF-16 string that lives through the call; the function only reads it.
    classify_drive(unsafe { GetDriveTypeW(root.as_ptr()) })
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDriveTypeW(root: *const u16) -> u32;
}

#[cfg(test)]
#[path = "mapped_volume_tests.rs"]
mod tests;
