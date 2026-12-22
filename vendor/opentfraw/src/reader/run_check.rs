//! The run header against the streams around it. Nothing in the file guards its scan numbers and stream addresses, so junk over them reads as a smaller
//! file; the scan index lies whole between its own address and the next stream, and that is what says how many scans the run has.
use std::io::{Read, Seek};

use crate::error::{Error, Result};
use crate::reader::BinaryReader;
use crate::run_header::RunHeader;
use crate::scan_event::ScanEventPreamble;
use crate::scan_index::ScanIndexEntry;

/// First version whose scan-event table has its number of events only in the run header.
const EVENTS_IN_HEADER: u32 = 64;

/// Checks a run header whose index (`index`, every entry it declares) was read whole: the index must end where the next stream starts and the event count
/// must not be zero over a table that holds an event per scan. `controllers` are the run-header addresses of the file.
pub(super) fn check<R: Read + Seek>(
    r: &mut BinaryReader<R>,
    rh: &RunHeader,
    version: u32,
    index: &[ScanIndexEntry],
    controllers: &[u64],
) -> Result<()> {
    let size = ScanIndexEntry::min_size_for_version(version);
    let scans = index.len() as u64;
    let end = rh.scan_index_addr.saturating_add(scans * size);
    let file_len = r.length()?;
    let next = next_stream(rh, controllers).unwrap_or(file_len);
    if end > next {
        return Err(misfit(format!(
            "{scans} scans declared, but the scan index holds {}",
            (next - rh.scan_index_addr) / size
        )));
    }
    if next.min(file_len).saturating_sub(end) >= size {
        r.seek_to(end)?;
        let after = ScanIndexEntry::read(r, version)?;
        if index.last().is_some_and(|last| goes_on(last, &after)) {
            return Err(misfit(format!(
                "{scans} scans declared, but the scan index goes on after them"
            )));
        }
    }
    let table = rh
        .scan_params_addr
        .min(file_len)
        .saturating_sub(rh.scan_trailer_addr);
    let event = ScanEventPreamble::size_for_version(version) as u64;
    if version >= EVENTS_IN_HEADER && rh.ntrailer == 0 && table >= scans * event {
        return Err(misfit(format!(
            "no scan event declared, but their table holds {table} bytes"
        )));
    }
    Ok(())
}

/// Whether the schema of the scan trailer, which lies between the error log and the scan events, can be there.
pub(super) fn trailer_schema_fits(rh: &RunHeader) -> bool {
    rh.error_log_addr <= rh.scan_trailer_addr
}

/// The first address after the start of the scan index that another structure of the file has.
fn next_stream(rh: &RunHeader, controllers: &[u64]) -> Option<u64> {
    [
        rh.data_addr,
        rh.inst_log_addr,
        rh.error_log_addr,
        rh.unk_addr,
        rh.scan_trailer_addr,
        rh.scan_params_addr,
    ]
    .iter()
    .chain(controllers)
    .copied()
    .filter(|&a| a > rh.scan_index_addr)
    .min()
}

/// Whether the bytes after the last declared entry are the entry of one more scan: a later time and an ordered m/z range.
fn goes_on(last: &ScanIndexEntry, after: &ScanIndexEntry) -> bool {
    after.start_time.is_finite()
        && after.start_time > last.start_time
        // a run in minutes: bytes of another structure read as a number are mostly far from it
        && after.start_time - last.start_time < 1e4
        && after.low_mz.is_finite()
        && after.high_mz.is_finite()
        && after.low_mz >= 0.0
        && after.low_mz <= after.high_mz
}

fn misfit(check: String) -> Error {
    Error::RunHeaderMisfit { check }
}
