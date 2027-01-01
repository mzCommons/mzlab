#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)] // a test builds a file by offsets

use super::tests::{entry, file, NONE};
use super::*;

/// The mini stream is in the sectors `chain`, of the file sectors 3, 4 and 5; streams `a` (300 bytes of 1) and `b` (300 bytes of 2) lie in its first and second
/// sector. The mini FAT is sector 2, sector 4 is of nobody.
fn with_mini(chain: [u32; 2]) -> Vec<u8> {
    let sized = |name: &str, typ, left, right, child, start: u32, size: u32| {
        let mut e = entry(name, typ, left, right, child);
        e[0x74..0x78].copy_from_slice(&start.to_le_bytes());
        e[0x78..0x7C].copy_from_slice(&size.to_le_bytes());
        e
    };
    let mut f = file(
        9,
        &[
            sized("Root Entry", 5, NONE, NONE, 1, chain[0], 512 + 320),
            sized("a", 2, NONE, 2, NONE, 0, 300),
            sized("b", 2, NONE, NONE, NONE, 8, 300),
        ],
    );
    let fat = |f: &mut Vec<u8>, sid: u32, next: u32| {
        let at = 512 + 4 * sid as usize;
        f[at..at + 4].copy_from_slice(&next.to_le_bytes());
    };
    fat(&mut f, 2, END);
    fat(&mut f, chain[0], chain[1]);
    fat(&mut f, chain[1], END);
    f[0x3C..0x40].copy_from_slice(&2u32.to_le_bytes());
    f.resize(512 * 7, 0);
    for first in [0u32, 8] {
        for k in 0..5 {
            let at = 512 * 3 + 4 * (first + k) as usize;
            let next = if k < 4 { first + k + 1 } else { END };
            f[at..at + 4].copy_from_slice(&next.to_le_bytes());
        }
    }
    for (sid, v) in [(chain[0], 1u8), (chain[1], 2)] {
        let at = 512 * (sid as usize + 1);
        f[at..at + 320].fill(v);
    }
    f
}

fn opened(f: &[u8]) -> Ole {
    Ole::open(f.to_vec(), "x", &Limits::held()).unwrap()
}

/// The mini stream of real files often starts in the last sectors: a copy that lacks them keeps the streams of the sectors it has.
#[test]
fn a_cut_in_the_first_sector_of_the_mini_stream_costs_that_sector_only() {
    let f = with_mini([5, 3]);
    let whole = opened(&f);
    assert_eq!(whole.read("a").unwrap(), [1u8; 300]);
    assert_eq!(whole.read("b").unwrap(), [2u8; 300]);
    assert_eq!((whole.cut_short(), whole.lost_streams()), (None, 0));
    for (missing, left, lost) in [(1, 300, 0), (192, 300, 0), (300, 212, 1), (512, 0, 1)] {
        let o = opened(&f[..f.len() - missing]);
        assert_eq!(o.read("a").unwrap(), vec![1u8; left], "{missing} missing");
        assert_eq!(o.read("b").unwrap(), [2u8; 300], "{missing} missing");
        assert_eq!(o.lost_streams(), lost, "{missing} missing");
        assert_eq!(o.cut_short(), Some(f.len() as u64), "{missing} missing");
    }
}

/// A writer may leave out the padding of the last sector: nothing is missing.
#[test]
fn a_last_sector_without_its_padding_is_not_a_cut() {
    let f = with_mini([3, 5]);
    let o = opened(&f[..f.len() - 192]);
    assert_eq!(o.read("b").unwrap(), [2u8; 300]);
    assert_eq!((o.cut_short(), o.lost_streams()), (None, 0));
    let o = opened(&f[..f.len() - 193]);
    assert_eq!(o.cut_short(), Some(f.len() as u64));
}

/// A file of the right length that ends in 4096 zeros or more: the mini stream in the sectors 3 to 16 with `a` (300 bytes of 1) and then `b` (4,000 bytes,
/// the first `written` of them 2 and the rest zeros).
fn with_zero_end(written: usize) -> Vec<u8> {
    let sized = |name: &str, typ, left, right, child, start: u32, size: u32| {
        let mut e = entry(name, typ, left, right, child);
        e[0x74..0x78].copy_from_slice(&start.to_le_bytes());
        e[0x78..0x7C].copy_from_slice(&size.to_le_bytes());
        e
    };
    let mut f = file(
        9,
        &[
            sized("Root Entry", 5, NONE, NONE, 1, 3, 14 * 512),
            sized("a", 2, NONE, 2, NONE, 0, 300),
            sized("b", 2, NONE, NONE, NONE, 5, 4000),
        ],
    );
    let word = |f: &mut Vec<u8>, at: usize, v: u32| f[at..at + 4].copy_from_slice(&v.to_le_bytes());
    word(&mut f, 512 + 8, END);
    for sid in 3..17 {
        let next = if sid < 16 { sid as u32 + 1 } else { END };
        word(&mut f, 512 + 4 * sid, next);
    }
    word(&mut f, 0x3C, 2);
    f.resize(512 * 18, 0);
    for (first, n) in [(0u32, 5), (5, 63)] {
        for k in 0..n {
            let next = if k + 1 < n { first + k + 1 } else { END };
            word(&mut f, 512 * 3 + 4 * (first + k) as usize, next);
        }
    }
    let mini = 512 * 4;
    f[mini..mini + 300].fill(1);
    f[mini + 320..mini + 320 + written].fill(2);
    f
}

/// A Shimadzu status stream is mostly zeros and can end the file: the zeros are its own. Written bytes up to the zeros are a copy not written to its end.
#[test]
fn zeros_of_a_small_stream_at_the_end_are_not_a_cut() {
    let f = with_zero_end(200);
    let o = Ole::open_cut(f, "x", &Limits::held()).unwrap();
    assert_eq!((o.cut_short(), o.lost_streams()), (None, 0));
    assert_eq!(o.read("b").unwrap().len(), 4000);
    let f = with_zero_end(1728);
    let o = Ole::open_cut(f, "x", &Limits::held()).unwrap();
    assert!(o.cut_short().is_some() && o.lost_streams() == 1);
}

/// A file of 12,288 bytes whose table `b` (6,696 bytes in the sectors 2 to 15) ends 40 bytes past byte 8,192: its first `written` bytes are 2, the rest
/// zeros, and free sectors follow.
fn with_zero_table(written: usize) -> Vec<u8> {
    let mut b = entry("b", 2, NONE, NONE, NONE);
    b[0x74..0x78].copy_from_slice(&2u32.to_le_bytes());
    b[0x78..0x7C].copy_from_slice(&6696u32.to_le_bytes());
    let mut f = file(9, &[entry("Root Entry", 5, NONE, NONE, 1), b]);
    for sid in 2..16u32 {
        let next = if sid < 15 { sid + 1 } else { END };
        let at = 512 + 4 * sid as usize;
        f[at..at + 4].copy_from_slice(&next.to_le_bytes());
    }
    f.resize(12_288, 0);
    f[1536..1536 + written].fill(2);
    f
}

/// A table that ends in zeros just before and after the last boundary is whole; zeros that start well before it are a copy not written to its end.
#[test]
fn zeros_of_a_large_stream_at_the_end_are_not_a_cut() {
    let o = Ole::open_cut(with_zero_table(6648), "x", &Limits::held()).unwrap();
    assert_eq!((o.cut_short(), o.lost_streams()), (None, 0));
    assert_eq!(o.read("b").unwrap().len(), 6696);
    let o = Ole::open_cut(with_zero_table(6464), "x", &Limits::held()).unwrap();
    assert!(o.cut_short().is_some() && o.lost_streams() == 1);
}
