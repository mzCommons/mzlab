//! A Thermo `.raw` is read whole, in order, before its scans are decoded: its decoders jump from scan to scan, and on a USB disk small scattered reads
//! are several times slower than one pass. One file reads at a time, and the next starts only once the one before has its decoders, so at most one
//! file waits ahead in the system's cache. The bytes are thrown away: the index is the same.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};

use mzlab_core::readers::FileSet;
use mzlab_core::Error;

/// Bytes of one read of the pass.
const PIECE: usize = 8 << 20;

static TURN: Mutex<()> = Mutex::new(());

/// Reads a Thermo `.raw` of at most `most` bytes once, after waiting for the turn of the disk; the turn lasts as long as what is returned.
/// Other data are left alone (not measured), and so is a file the cache would not hold.
pub(crate) fn ahead(
    mut files: FileSet,
    most: u64,
    stop: &AtomicBool,
) -> Result<Option<MutexGuard<'static, ()>>, Error> {
    let [m] = &mut files.members[..] else {
        return Ok(None);
    };
    if !m.name.to_ascii_lowercase().ends_with(".raw") || m.dim > most {
        return Ok(None);
    }
    let turn = turn(stop)?;
    let mut buf = vec![0; PIECE];
    let mut at = 0;
    while at < m.dim {
        if stop.load(Ordering::Relaxed) {
            return Err(crate::idxbuild::cancelled());
        }
        let n = (m.dim - at).min(PIECE as u64) as usize;
        m.data.read_at(at, &mut buf[..n])?;
        at += n as u64;
    }
    Ok(Some(turn))
}

fn turn(stop: &AtomicBool) -> Result<MutexGuard<'static, ()>, Error> {
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(crate::idxbuild::cancelled());
        }
        match TURN.try_lock() {
            Ok(t) => return Ok(t),
            Err(TryLockError::Poisoned(e)) => return Ok(e.into_inner()),
            Err(TryLockError::WouldBlock) => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
        }
    }
}
