//! A Thermo `.raw` is read whole, in order, before its scans are decoded: its decoders jump from scan to scan, and on a USB disk small scattered reads
//! are several times slower than one pass. The pass uses plain reads, not the map the decoders use: on macOS an exFAT disk gives a map about 200 MB/s
//! and a plain read about 350 MB/s, and the map then finds the bytes in the system's cache. One file reads at a time, and the next starts only once
//! the one before has its decoders, so at most one file waits ahead in that cache. The bytes are thrown away: the index is the same.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};

use mzlab_core::Error;

/// Bytes of one read of the pass.
pub(crate) const PIECE: usize = 8 << 20;

static TURN: Mutex<()> = Mutex::new(());

/// Reads a Thermo `.raw` of at most `most` bytes once, after waiting for the turn of the disk; the turn lasts as long as what is returned.
/// Other data are left alone (not measured), and so is a file the cache would not hold. A file that cannot be read ends the pass: the
/// decoding that follows says why.
pub(crate) fn ahead(
    members: &[(String, PathBuf)],
    most: u64,
    stop: &AtomicBool,
) -> Result<Option<MutexGuard<'static, ()>>, Error> {
    let [(name, path)] = members else {
        return Ok(None);
    };
    if !name.to_ascii_lowercase().ends_with(".raw") {
        return Ok(None);
    }
    let fits = |f: &File| f.metadata().is_ok_and(|m| m.len() <= most);
    let Some(mut file) = File::open(path).ok().filter(fits) else {
        return Ok(None);
    };
    let turn = turn(stop)?;
    pass(&mut file, stop)?;
    Ok(Some(turn))
}

/// Reads `from` to its end, looking at `stop` between two pieces; returns the bytes read.
pub(crate) fn pass(from: &mut impl Read, stop: &AtomicBool) -> Result<u64, Error> {
    let mut buf = vec![0; PIECE];
    let mut got = 0;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err(crate::idxbuild::cancelled());
        }
        match from.read(&mut buf) {
            Ok(0) => return Ok(got),
            Ok(n) => got += n as u64,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return Ok(got),
        }
    }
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
