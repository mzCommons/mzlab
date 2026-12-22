//! Shared by the standard and extended Agilent readers.
use crate::readers::{FileSet, Limits};
use crate::{Error, Result};

/// Bound each transfer so a host can stop between reads. The index is still
/// checked as one member against the remaining budget before any allocation.
pub(super) fn read_all(
    fs: &mut FileSet,
    i: usize,
    left: &mut u64,
    limits: &Limits,
) -> Result<Vec<u8>> {
    const BLOCK: usize = 1 << 20;
    let m = &mut fs.members[i];
    limits.fits_in(m.dim, *left)?;
    *left -= m.dim;
    let mut b = vec![0u8; m.dim as usize];
    // The browser already read this window to recognise MSScan.bin.
    let first = b.len().min(256 << 10);
    if first > 0 {
        m.data.read_at(0, &mut b[..first])?;
    }
    for (k, part) in b[first..].chunks_mut(BLOCK).enumerate() {
        m.data.read_at((first + k * BLOCK) as u64, part)?;
    }
    Ok(b)
}

/// A cancelled read must also stop the open when the member is optional.
pub(super) fn cancelled(e: &Error) -> bool {
    matches!(e.key, "err.load.cancelled" | "err.flow.cancelled")
}
