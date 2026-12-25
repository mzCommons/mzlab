//! The points of a TOF block: runs of empty bins and counts, one token after another.

use super::bad;
use super::dad::{u16_at, u32_at, u8_at};
use crate::error::Result;

/// Decodes a `.wiff.scan` TOF `0xffffffff` TDC block (`size` bytes starting at `block`), returning `(tick, count)` pairs for the non-empty bins.
/// Verifies the `0xffffffff` marker. A bin is `step` TDC ticks wide (`tof_bin_step`); the point `k` of the block (empty bins counted) sits at
/// `first_bin + step * k` ticks, the time ProteoWizard converts to m/z with `TofSampleData::bin_to_mz`.
pub fn decode_tof_block(block: &[u8], step: u32) -> Result<Vec<(u32, u32)>> {
    let first = first_bin(block)?;
    // about one byte in two is a point on real files
    let mut pts = Vec::with_capacity(block.len() / 2);
    marked_tokens(block, |k, count| {
        pts.push((first.wrapping_add(step.wrapping_mul(k)), count));
    })?;
    Ok(pts)
}

/// A TOF block of a file with long headers (`Ole::long_heads`): the same tokens from the first byte, with no marker and no first bin, so the bins are counted
/// from the pulse. Zeros fill the block up to a multiple of four bytes.
pub fn decode_old_tof_block(block: &[u8], step: u32) -> Result<Vec<(u32, u32)>> {
    let mut pts = Vec::with_capacity(block.len() / 2);
    tof_tokens(block, 0, 0, |k, count| {
        pts.push((step.wrapping_mul(k), count));
    })?;
    Ok(pts)
}

/// How many points `decode_tof_block` gives (`decode_old_tof_block` when `old`), with the same checks and no vector.
pub(super) fn count_tof_block(block: &[u8], old: bool) -> Result<usize> {
    let mut n = 0;
    if old {
        tof_tokens(block, 0, 0, |_, _| n += 1)?;
    } else {
        first_bin(block)?;
        marked_tokens(block, |_, _| n += 1)?;
    }
    Ok(n)
}

/// The first bin of a block with the `0xffffffff` marker.
fn first_bin(block: &[u8]) -> Result<u32> {
    if block.len() < 9 || block.get(..4) != Some(&[0xff; 4][..]) {
        return Err(bad("not a TOF 0xffffffff block"));
    }
    Ok(u32_at(block, 4).unwrap_or(0))
}

/// The tokens of a block with a marker start right after its first bin, at byte 8. A TripleTOF or a ZenoTOF writes a 0 there, the bin with no count that
/// opens every scan; a QSTAR writes its first run of empty bins, and read from byte 9 the rest of that run was taken for counts and for other runs.
fn marked_tokens(block: &[u8], mut point: impl FnMut(u32, u32)) -> Result<()> {
    match u8_at(block, 8) {
        Some(0) => tof_tokens(block, 9, 0xff, |k, count| point(k.wrapping_add(1), count)),
        _ => tof_tokens(block, 8, 0xff, point),
    }
}

/// Gives `point` the bin and the count of every token of `block` from byte `from` up to the token `end` (what follows a 0 is filling, all zeros).
fn tof_tokens(block: &[u8], from: usize, end: u8, mut point: impl FnMut(u32, u32)) -> Result<()> {
    let mut k = 0u32;
    let mut pos = from;
    while let Some(b) = u8_at(block, pos) {
        let cut = || bad("truncated TOF token");
        let (skip, count, len) = match b {
            b if b == end => break,
            0x81..=0xfb => (u32::from(b - 0x80), None, 1),
            0xfc => (u32::from(u8_at(block, pos + 1).ok_or_else(cut)?), None, 2),
            0xfd => (u32::from(u16_at(block, pos + 1).ok_or_else(cut)?), None, 3),
            0xfe => (u32_at(block, pos + 1).ok_or_else(cut)?, None, 5),
            0x01..=0x7b => (0, Some(u32::from(b)), 1),
            0x7c => (
                0,
                Some(u32::from(u8_at(block, pos + 1).ok_or_else(cut)?)),
                2,
            ),
            0x7d => (
                0,
                Some(u32::from(u16_at(block, pos + 1).ok_or_else(cut)?)),
                3,
            ),
            0x7e => (0, Some(u32_at(block, pos + 1).ok_or_else(cut)?), 5),
            _ => return Err(bad("invalid TOF TDC token")),
        };
        k = k.wrapping_add(skip);
        if let Some(c) = count {
            point(k, c);
            k = k.wrapping_add(1);
        }
        pos += len;
    }
    if end == 0 && block.iter().skip(pos).any(|b| *b != 0) {
        return Err(bad("bytes after the end of a TOF block"));
    }
    Ok(())
}
