//! A copy of the right length whose end was never written: the disk gave the place and the bytes stayed zero. Such a file is read as the copy cut at its last
//! byte that is not zero, so every check for a cut (`robust`) says what is missing. A whole file can end with zeros too (the last fields of a trailer
//! record, some filling after it), so zeros count only where one of the structures an instrument always writes is blank from its first byte.
use std::io::{Read, Seek};

use super::*;

/// Whether the last of `n` trailer records of `size` bytes from `at` is blank. A quadrupole without trailer values writes one zero byte for each scan: no record.
pub(super) fn blank_record<R: Read + Seek>(
    r: &mut BinaryReader<R>,
    at: u64,
    n: u32,
    size: usize,
) -> Result<bool> {
    let (size, back) = (size as u64, r.position());
    let last = at.saturating_add(size.saturating_mul(u64::from(n.saturating_sub(1))));
    let end = zeros_from(r)?;
    r.seek_to(back)?;
    Ok(size >= FEWEST && end.is_some_and(|end| end <= last))
}

/// Fewer zeros than the smallest entry of a scan index blank no structure.
const FEWEST: u64 = 72;

/// First byte of the zeros at the end of the file; `None` when they are fewer than `FEWEST`.
pub(super) fn zeros_from<R: Read + Seek>(r: &mut BinaryReader<R>) -> Result<Option<u64>> {
    let len = r.length()?;
    let (mut end, mut size) = (len, FEWEST);
    while end > 0 {
        let n = size.min(end);
        r.seek_to(end - n)?;
        let b = r.read_bytes(n as usize)?;
        if let Some(last) = b.iter().rposition(|&x| x != 0) {
            end = end - n + last as u64 + 1;
            break;
        }
        end -= n;
        size = 1 << 16;
    }
    Ok((len - end >= FEWEST).then_some(end))
}

/// Where the file stops, when the zeros at its end cover a run header, a row of a scan index or a scan event of a controller at `addrs`.
/// The reader is left anywhere.
pub(super) fn end_of_copy<R: Read + Seek>(
    r: &mut BinaryReader<R>,
    version: u32,
    addrs: &[u64],
) -> Result<Option<u64>> {
    let len = r.length()?;
    let Some(end) = zeros_from(r)? else {
        return Ok(None);
    };
    let row = ScanIndexEntry::min_size_for_version(version);
    let event = ScanEventPreamble::size_for_version(version) as u64;
    for &addr in addrs.iter().filter(|&&a| a != 0 && a < len) {
        r.seek_to(addr)?;
        let header = RunHeader::read(r, version);
        // a structure past the end of the file is a plain cut, which the other checks already say
        let Ok(h) = header else { continue };
        // the last bytes of a header can be 0: its own address, near its end, never is
        if end < r.position() && h.own_addr == 0 {
            return Ok(Some(end));
        }
        let scans = u64::from(compute_num_scans(
            h.sample_info.first_scan_number,
            h.sample_info.last_scan_number,
        ));
        // a detector writes its data and its index before its run header
        if scans == 0 || h.nsegs == 0 || h.scan_index_addr <= addr {
            continue;
        }
        let rows = h.scan_index_addr.saturating_add(scans.saturating_mul(row));
        let (events, trailer) = (h.scan_trailer_addr, h.scan_params_addr);
        let blank_event = events > addr
            && (events + event + 1..=len).contains(&trailer)
            && end <= trailer - event;
        if (rows <= len && end <= rows - row) || blank_event {
            return Ok(Some(end));
        }
    }
    Ok(None)
}
