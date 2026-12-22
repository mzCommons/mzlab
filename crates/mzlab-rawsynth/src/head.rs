//! The file header and the file information block (sequence row, autosampler info, raw file info with the controller addresses) of versions 64 and 66.
use crate::bytes::{put_u16, put_u32, put_u64, utf16};

/// Bytes of the file header.
pub const HEADER_LEN: usize = 1356;

/// The file header: magic, "Finnigan", the version at byte 36, two audit tags (the checksum is the last field of the first, byte 148), `tag` as the free text.
pub fn header(version: u32, tag: &str) -> Vec<u8> {
    let mut b = 0xa101u16.to_le_bytes().to_vec();
    b.extend(utf16("Finnigan", 18));
    b.extend([0u8; 16]);
    put_u32(&mut b, version);
    b.extend(vec![0u8; 112 * 2 + 4 + 60]);
    b.extend(utf16(tag, 1028));
    debug_assert_eq!(b.len(), HEADER_LEN);
    b
}

/// Bytes of the controller region of the raw file info.
fn region_len(version: u32) -> usize {
    if version >= 66 {
        1048
    } else {
        1032
    }
}

/// Sequence row, autosampler info and raw file info: the strings are empty, `data_addr` is the start of the first MS data, `controllers` the run-header addresses
/// in the order the file lists them, `devices` the device word of those that are not 0. A device word and the number of its controller come before each address.
pub(crate) fn file_info(
    version: u32,
    data_addr: u64,
    controllers: &[u64],
    devices: &[(u64, u32)],
) -> Vec<u8> {
    assert!(
        version == 64 || version == 66,
        "file version {version}: only 64 and 66 are written"
    );
    let mut b = Vec::new();
    for x in [0, 1, 0] {
        put_u32(&mut b, x);
    }
    b.extend(utf16("1", 12));
    b.extend([0u8; 40]);
    b.extend(vec![0u8; (2 + 2 + 5 + 5 + 2 + 15) * 4 + 4]);
    b.extend([0u8; 24 + 4]);
    put_u32(&mut b, 0);
    for x in [2026u16, 1, 3, 1, 10, 0, 0, 0] {
        put_u16(&mut b, x);
    }
    for x in [0, 0, controllers.len() as u32, 0, 0, 0, 0] {
        put_u32(&mut b, x);
    }
    b.extend(vec![0u8; 760]);
    let mut region = Vec::new();
    put_u64(&mut region, data_addr);
    for (k, &a) in controllers.iter().enumerate() {
        let device = devices.iter().find(|d| d.0 == a);
        put_u32(&mut region, device.map_or(0, |d| d.1));
        put_u32(&mut region, device.map_or(0, |_| k as u32));
        put_u64(&mut region, a);
    }
    region.extend([0u8; 8]);
    assert!(region.len() <= region_len(version), "too many controllers");
    region.resize(region_len(version), 0);
    b.extend(region);
    b.extend(vec![0u8; 6 * 4]);
    b
}
