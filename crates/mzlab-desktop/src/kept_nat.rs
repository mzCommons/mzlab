//! The fingerprint that lets a kept index of a maker's sample (`.raw`, `.wiff` + `.wiff.scan`, `.D`) be taken back (`kept.rs`): the sample (position, id,
//! centroid choice) and every member of the dataset with its name, size, date as `Store::same_nat` compares them, and a probe of its first and last bytes.

use std::io::{Read, Seek, SeekFrom};

use crate::store::{stamp, Nat};

/// Bytes read at each end of a member.
const PROBE: u64 = 64 << 10;

/// SHA-256 (hex) of what makes `nat` the same sample as before; None when a member is gone or unreadable (the build then says why).
pub(crate) fn fingerprint(nat: &Nat) -> Option<String> {
    let mut text = format!("{} {} {}\n", nat.c, nat.id, nat.shape.sign());
    let mut members = nat.members.clone();
    members.sort();
    for (name, path) in &members {
        let (size, mtime) = stamp(path)?;
        let mut f = std::fs::File::open(path).ok()?;
        let mut probe = |at: u64| -> Option<String> {
            let mut b = vec![0u8; PROBE.min(size) as usize];
            f.seek(SeekFrom::Start(at)).ok()?;
            f.read_exact(&mut b).ok()?;
            Some(mzlab_core::budget::sha256_hex(&b))
        };
        let (head, tail) = (probe(0)?, probe(size.saturating_sub(PROBE))?);
        text.push_str(&format!("{name}\t{size}\t{mtime}\t{head}\t{tail}\n"));
    }
    Some(mzlab_core::budget::sha256_hex(text.as_bytes()))
}
