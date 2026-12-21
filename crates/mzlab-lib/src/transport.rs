//! MZLT v1 uses little-endian u32 fields. Magic MZLT, version, slim size and slim SHA-256
//! precede independent frames. Each starts with packed, recipe and restored lengths,
//! then the restored frame SHA-256 and one Zstandard frame. Instructions contain a tag,
//! length and payload. Copy (0), restore the original ruzstd Fastest block (1), or
//! interleave the 36 table byte planes (36). Verify against the original before publication.
//! Versioned download transport. The caller verifies the downloaded pieces before reading
//! and checks the whole slim hash before indexing or installing the temporary output.
use crate::error::{Error, Result};
use crate::io::{Sink, Source};
use crate::sha256::{hex, sha256};
use crate::util::{le_u32, vec_with_capacity};
use ruzstd::decoding::StreamingDecoder;
use ruzstd::encoding::{compress_to_vec, CompressionLevel};
use std::io::Read;

const FRAME: usize = 8 << 20;
const HEADER: usize = 44;
const LIMIT: u64 = 512 << 20;
const MAGIC: &[u8; 8] = b"MZLT\x01\0\0\0";

fn bad() -> Error {
    Error::corrupt("library transport")
}

fn take(src: &impl Source, off: &mut u64, buf: &mut [u8]) -> Result<()> {
    let end = off
        .checked_add(buf.len() as u64)
        .filter(|v| *v <= src.len())
        .ok_or_else(bad)?;
    src.read_at(*off, buf)?;
    *off = end;
    Ok(())
}

fn unpack(payload: &[u8], size: usize) -> Result<Vec<u8>> {
    let mut decoder =
        StreamingDecoder::new_with_max_window_size(payload, FRAME as u64).map_err(|_| bad())?;
    let mut buf = vec_with_capacity(size)?;
    buf.resize(size, 0);
    decoder.read_exact(&mut buf).map_err(|_| bad())?;
    if decoder.read(&mut [0]).map_err(|_| bad())? != 0 || !decoder.into_inner().is_empty() {
        return Err(bad());
    }
    Ok(buf)
}

fn replay(mut ops: &[u8], expected: usize) -> Result<Vec<u8>> {
    let mut out = vec_with_capacity(expected)?;
    let mut count = 0;
    while !ops.is_empty() {
        count += 1;
        let (prefix, rest) = ops.split_at_checked(5).ok_or_else(bad)?;
        let n = le_u32(prefix, 1) as usize;
        if count > 16384 || !(1..=1 << 20).contains(&n) {
            return Err(bad());
        }
        let (body, next) = rest.split_at_checked(n).ok_or_else(bad)?;
        let room = expected - out.len();
        match prefix[0] {
            0 if n <= room => out.extend_from_slice(body),
            1 if room > 0 => {
                let block = compress_to_vec(body, CompressionLevel::Fastest);
                if block.len() > room || block.len() >= n {
                    return Err(bad());
                }
                out.extend_from_slice(&block);
            }
            36 if n <= room && n.is_multiple_of(36) => {
                let rows = n / 36;
                for row in 0..rows {
                    for col in 0..36 {
                        out.push(body[col * rows + row]);
                    }
                }
            }
            _ => return Err(bad()),
        }
        ops = next;
    }
    if out.len() != expected {
        return Err(bad());
    }
    Ok(out)
}

/// Reconstruct into a fresh temporary sink. Discard it on any error, including cancellation.
pub fn restore(
    src: &impl Source,
    out: &mut impl Sink,
    slim_size: u64,
    slim_sha: &str,
) -> Result<()> {
    let mut off = 0;
    let mut header = [0; HEADER];
    take(src, &mut off, &mut header)?;
    if &header[..8] != MAGIC
        || !(1..=LIMIT).contains(&slim_size)
        || src.len() > LIMIT
        || u64::from(le_u32(&header, 8)) != slim_size
        || hex(&header[12..]) != slim_sha
    {
        return Err(bad());
    }
    let mut written = 0;
    for _ in 0..128 {
        take(src, &mut off, &mut header)?;
        let packed = le_u32(&header, 0) as usize;
        let recipe = le_u32(&header, 4) as usize;
        let restored = le_u32(&header, 8) as usize;
        if !(1..=FRAME + 65536).contains(&packed)
            || !(1..=FRAME).contains(&recipe)
            || !(1..=FRAME).contains(&restored)
            || restored as u64 > slim_size - written
        {
            return Err(bad());
        }
        let mut payload = vec_with_capacity(packed)?;
        payload.resize(packed, 0);
        take(src, &mut off, &mut payload)?;
        let ops = unpack(&payload, recipe)?;
        drop(payload);
        let chunk = replay(&ops, restored)?;
        if sha256(&[&chunk]) != header[12..] {
            return Err(bad());
        }
        out.write_at(written, &chunk)?;
        written += restored as u64;
        if written == slim_size && off == src.len() {
            return Ok(());
        }
    }
    Err(bad())
}
