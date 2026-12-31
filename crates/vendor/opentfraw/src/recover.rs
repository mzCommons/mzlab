//! The scan packets of a `.raw` whose end is lost. The index, the run header and the events are written after the data, but the head names where the
//! data starts and each packet states its own length, so the packets are walked one after the other. Only the packet layout can be walked (not the flat
//! and fixed-point ones), and a packet holds its points alone: no time, level, precursor or calibration.

use std::io::{Read, Seek, SeekFrom};

use crate::header::FileHeader;
use crate::raw_file_info::RawFileInfo;
use crate::reader::BinaryReader;
use crate::scan_data::ScanDataPacket;
use crate::seq_row::SeqRow;
use crate::{Error, Result};

/// The most windows a scan has, and the highest m/z a packet states.
const WINDOWS: u32 = 64;
const HIGHEST_MZ: f32 = 1e6;
/// A run of zeros this long at the end of a file was never written: a copy that set the size first.
const BLANK: u64 = 64;

/// The position in the file of each whole packet from the data address on; empty when the head is lost too or what follows is no packet.
pub fn packets<R: Read + Seek>(source: &mut R) -> Result<Vec<u64>> {
    let len = written(source)?;
    source.seek(SeekFrom::Start(0))?;
    let data = {
        let mut r = BinaryReader::new(&mut *source);
        let header = FileHeader::read(&mut r)?;
        if header.found_version == crate::reader::FIRST_VERSION {
            return Ok(Vec::new());
        }
        SeqRow::read(&mut r, header.version)?;
        r.read_bytes(24)?;
        r.read_pascal_string()?;
        RawFileInfo::read(&mut r, header.version)?
            .preamble
            .data_addr
    };
    let mut found = Vec::new();
    let mut at = data;
    while at != 0 {
        let Some(size) = packet_size(source, at, len)? else {
            break;
        };
        found.push(at);
        at += size;
    }
    Ok(found)
}

/// The length of the file without the zeros that were never written over.
fn written<R: Read + Seek>(source: &mut R) -> Result<u64> {
    let size = source.seek(SeekFrom::End(0))?;
    let mut end = size;
    let mut chunk = vec![0u8; 1 << 16];
    while end > 0 {
        let from = end.saturating_sub(chunk.len() as u64);
        let part = &mut chunk[..(end - from) as usize];
        source.seek(SeekFrom::Start(from))?;
        source.read_exact(part)?;
        if let Some(last) = part.iter().rposition(|&b| b != 0) {
            end = from + last as u64 + 1;
            break;
        }
        end = from;
    }
    Ok(if size - end >= BLANK { end } else { size })
}

/// The bytes of the packet at `at`, when a whole one is there.
fn packet_size<R: Read + Seek>(source: &mut R, at: u64, len: u64) -> Result<Option<u64>> {
    let mut head = [0u8; 40];
    if at.saturating_add(40) > len {
        return Ok(None);
    }
    source.seek(SeekFrom::Start(at))?;
    source.read_exact(&mut head)?;
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let (windows, profile, peaks) = (word(0), word(4), word(8));
    let (low, high) = (f32::from_bits(word(32)), f32::from_bits(word(36)));
    if !(1..=WINDOWS).contains(&windows) || !(low > 0.0 && high > low && high < HIGHEST_MZ) {
        return Ok(None);
    }
    let extra = 8 * u64::from(windows - 1);
    let words = [profile, peaks, word(16), word(20), word(24)];
    let size = 40 + extra + 4 * words.iter().map(|&w| u64::from(w)).sum::<u64>();
    if at.saturating_add(size) > len {
        return Ok(None);
    }
    // the centroid list of one window starts with its count: two words a peak, or three with `f64` masses
    if peaks > 0 && windows == 1 {
        source.seek(SeekFrom::Start(at + 40 + extra + 4 * u64::from(profile)))?;
        let mut count = [0u8; 4];
        source.read_exact(&mut count)?;
        let count = u64::from(u32::from_le_bytes(count));
        if u64::from(peaks) != 1 + 2 * count && u64::from(peaks) != 1 + 3 * count {
            return Ok(None);
        }
    }
    Ok(Some(size))
}

/// The packet at `at`, a position [`packets`] gave.
pub fn packet<R: Read + Seek>(source: &mut R, at: u64) -> Result<ScanDataPacket> {
    source.seek(SeekFrom::Start(at)).map_err(Error::Io)?;
    ScanDataPacket::read(&mut BinaryReader::new(source))
}
