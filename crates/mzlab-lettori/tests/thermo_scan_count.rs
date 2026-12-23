#![cfg(feature = "thermo")]
//! A Thermo run header whose scan count is not the one of its scan index (built files, `common/thermo.rs`, invented numbers): a sound index gives the count,
//! one that is damaged too is read as far as it goes or refused.
mod common;

use common::thermo::Raw;
use opentfraw::{Error, RawFileReader, Warning};
use std::io::Cursor;

/// The reader, or the error as a value the tests can print (`RawFileReader` has no `Debug`).
fn open(b: &[u8]) -> Result<RawFileReader, Error> {
    RawFileReader::open(Cursor::new(b.to_vec()))
}

fn refused(b: &[u8]) -> Error {
    match open(b) {
        Err(e) => e,
        Ok(r) => panic!("opened with {} scans, {:?}", r.num_scans, r.warnings),
    }
}

/// The file with the m/z range of the sixth index entry out of order: an index that cannot say how many scans the run has (#6372).
fn unsound_index(b: &[u8]) -> Vec<u8> {
    let at = open(b).unwrap().run_header.scan_index_addr as usize;
    let mut b = b.to_vec();
    // entries of 72 bytes in version 63, the low end of the m/z range at 56
    let low = at + 5 * 72 + 56;
    b[low..low + 8].copy_from_slice(&9e9f64.to_le_bytes());
    b
}

/// A run header that declares far more scans than the file holds (a corrupt count, or an index that stops early) must not allocate for the count nor read the
/// bytes after the index as scans. A sound index gives the count (#6372); one that is damaged too is read as far as its times rise.
#[test]
fn a_scan_count_the_file_cannot_hold_keeps_only_the_scans_in_order() {
    let raw = Raw::tsq(63, 400);
    let (whole, rh) = (raw.bytes(), raw.run_header_at());
    for (mut b, sound) in [(whole.clone(), true), (unsound_index(&whole), false)] {
        // last_scan_number is the fourth u32 of the run header
        b[rh + 12..rh + 16].copy_from_slice(&u32::MAX.to_le_bytes());
        let r = open(&b).unwrap();
        assert_eq!(r.num_scans, 400, "{:?}", r.warnings);
        // the changed count is also a changed head: the checksum says so, and that is its own warning
        let warned: Vec<_> = r
            .warnings
            .iter()
            .filter(|w| !matches!(w, Warning::HeaderChecksum { .. }))
            .collect();
        let named = match &warned[..] {
            [Warning::RunHeaderRebuilt { scans: 400, .. }] => sound,
            [Warning::Truncated {
                scans_readable: 400,
                ..
            }] => !sound,
            _ => false,
        };
        assert!(named, "sound index {sound}: {warned:?}");
        assert!(r
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::HeaderChecksum { .. })));
    }
}

/// A run header that declares no scan (`last < first`; REAL-BENCH, a v66 triple quad whose data area holds megabytes): the reader gave an empty run with no
/// error, so `convert` wrote an mzML without spectra and `channels` said «empty». A sound index under such a header gives its scans back (#6372).
#[test]
fn a_run_header_with_no_scan_has_no_finished_run() {
    let raw = Raw::tsq(63, 20);
    let (whole, rh) = (raw.bytes(), raw.run_header_at());
    let no_scan = |mut b: Vec<u8>| {
        b[rh + 12..rh + 16].copy_from_slice(&0u32.to_le_bytes());
        b
    };
    let r = open(&no_scan(whole.clone())).unwrap();
    assert!(r.warnings.iter().any(|w| matches!(
        w,
        Warning::RunHeaderRebuilt {
            declared: 0,
            scans: 20
        }
    )));
    let b = no_scan(unsound_index(&whole));
    assert!(
        matches!(
            refused(&b),
            Error::NoRun {
                reason: "the run header declares no scan",
                ..
            }
        ),
        "{}",
        refused(&b)
    );
    let e = mzlab_core::raw::thermo_error(&refused(&b));
    assert_eq!(e.key, "err.file.rawUnfinished");
    let p: Vec<&str> = e.params.iter().map(|(k, _)| *k).collect();
    assert_eq!(p, ["detail", "size"]);
}
