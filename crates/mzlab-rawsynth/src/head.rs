//! The file header and the file information block (sequence row, autosampler info, raw file info with the controller addresses) of versions 47 to 66 (`first` writes those of 17).
use crate::bytes::{put_u16, put_u32, put_u64, utf16};

/// Bytes of the file header.
pub const HEADER_LEN: usize = 1356;

/// What byte 34 says of a `.raw` (methods, sequences and tune files carry other numbers).
const RAW_FILE_TYPE: u16 = 8;
/// 1 January 2026, 10:00 as a Windows FILETIME: when the invented file was made.
const FILETIME: u64 = 134_117_352_000_000_000;

/// The file header: magic, "Finnigan", the file type, the version at byte 36, two audit tags (the checksum is the last field of the first, byte 148),
/// `tag` as the free text.
pub fn header(version: u32, tag: &str) -> Vec<u8> {
    let mut b = 0xa101u16.to_le_bytes().to_vec();
    b.extend(utf16("Finnigan", 18));
    b.extend([0u8; 14]);
    put_u16(&mut b, RAW_FILE_TYPE);
    put_u32(&mut b, version);
    for last in [0, 1] {
        put_u64(&mut b, FILETIME);
        b.extend(utf16("synthetic", 50));
        b.extend(utf16("synthetic", 50));
        put_u32(&mut b, last);
    }
    b.extend([0u8; 4 + 60]);
    b.extend(utf16(tag, 1028));
    debug_assert_eq!(b.len(), HEADER_LEN);
    b
}

/// What a controller is, as the file info and its own run header say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Ms = 0,
    /// A sampled signal (pressure, temperature): evenly spaced values.
    Analog = 2,
    /// A diode array: a UV spectrum per instant.
    Pda = 3,
    /// A UV or other channel with a time per value.
    Uv = 4,
    /// A pump, an oven, a sampler: logs and no value.
    Other = 5,
}

/// A controller of the file: its kind and the address of its run header. Its index is its place in the file, as in instrument files.
pub(crate) type Controller = (Device, u64);

/// How many controllers the file info has room for.
const SLOTS: usize = 64;

/// Sequence row, autosampler info and raw file info: the strings are empty, no instrument method, `data_addr` is the start of the first MS data,
/// `controllers` in the order the file lists them.
pub(crate) fn file_info(version: u32, data_addr: u64, controllers: &[Controller]) -> Vec<u8> {
    assert!(
        matches!(version, 47 | 50 | 57 | 60 | 62 | 63 | 64 | 66),
        "file version {version} is not written"
    );
    assert!(controllers.len() <= SLOTS, "too many controllers");
    let mut b = Vec::new();
    for x in [0, 1, 0] {
        put_u32(&mut b, x);
    }
    b.extend(utf16("1", 12));
    b.extend([0u8; 40]);
    let strings = 2 + 2 + 5 + 5 + 2 + if version >= 60 { 15 } else { 0 };
    b.extend(vec![0u8; strings * 4 + 4]);
    for x in [u32::MAX, u32::MAX, 0, 0, 0, 0, 0] {
        put_u32(&mut b, x);
    }
    put_u32(&mut b, 0);
    // year, month, day of the week (Thursday), day, hour, minute, second, millisecond
    for x in [2026u16, 1, 4, 1, 10, 0, 0, 0] {
        put_u16(&mut b, x);
    }
    let wide = version >= 64;
    let n = controllers.len() as u32;
    for x in [0, if wide { 0 } else { data_addr as u32 }, n, n] {
        put_u32(&mut b, x);
    }
    // the 32-bit table, empty from version 64 on; there 4 bytes align the 64-bit one
    for i in 0..SLOTS {
        let (kind, at) = match controllers.get(i) {
            Some(&(k, a)) if !wide => ((k as u32, i as u32), a as u32),
            _ => ((0, 0), 0),
        };
        for x in [kind.0, kind.1, at] {
            put_u32(&mut b, x);
        }
    }
    if wide {
        put_u32(&mut b, 0);
        put_u64(&mut b, data_addr);
        for i in 0..SLOTS {
            let (kind, at) = controllers
                .get(i)
                .map_or(((0, 0), 0), |&(k, a)| ((k as u32, i as u32), a));
            put_u32(&mut b, kind.0);
            put_u32(&mut b, kind.1);
            put_u64(&mut b, at);
        }
    }
    if version >= 66 {
        // no attached block: address -1, size 0
        put_u64(&mut b, u64::MAX);
        put_u64(&mut b, 0);
    }
    b.extend(vec![0u8; 6 * 4]);
    b
}
