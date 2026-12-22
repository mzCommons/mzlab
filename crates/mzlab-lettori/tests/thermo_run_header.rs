#![cfg(feature = "thermo")]
//! A Thermo `.raw` with junk over its run header (the scan numbers, the event count, the stream addresses) never reads as a smaller whole file (#6149): it is
//! refused with `err.file.rawDamaged`, or read with its loss counted. Built files only (`common_thermo_hr`, invented numbers).
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod common_thermo_hr;

use mzlab_core::readers::{FileSet, Limits, Member};

const SCANS: usize = 12;
/// Fields of a run header of version 66, in bytes from its start.
const FIRST_SCAN: usize = 8;
const LAST_SCAN: usize = 12;
const EVENTS: usize = 7376;
const ERROR_LOG: usize = 7432;

/// A whole file and where its run header starts.
fn whole(tag: &str) -> (Vec<u8>, usize) {
    let d = common_thermo_hr::folder(tag);
    let f = d.join("hr.raw");
    let scans = SCANS.to_string();
    common_thermo_hr::generate(&f, &["--scans", &scans, "--ms2", "2", "--trailer", "8"]);
    let b = std::fs::read(&f).unwrap();
    let _ = std::fs::remove_dir_all(&d);
    let raw = opentfraw::RawFileReader::open(std::io::Cursor::new(&b[..])).unwrap();
    assert!(raw.warnings.is_empty(), "{:?}", raw.warnings);
    let at = raw.run_header.own_addr as usize;
    assert_eq!(
        b[at + EVENTS..at + EVENTS + 4],
        (SCANS as u32).to_le_bytes()
    );
    (b, at)
}

fn put(b: &[u8], at: usize, bytes: &[u8]) -> Vec<u8> {
    let mut b = b.to_vec();
    b[at..at + bytes.len()].copy_from_slice(bytes);
    b
}

/// The key and the detail a file is refused with.
fn refusal(b: Vec<u8>) -> (String, String) {
    let set = FileSet {
        members: vec![Member {
            name: "hr.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    match mzlab_lettori::open(set, &Limits::sito()) {
        Ok(_) => panic!("opened"),
        Err(e) => (e.key.to_string(), format!("{:?}", e.params)),
    }
}

#[test]
fn junk_over_the_run_header_is_refused_as_damage() {
    let (b, at) = whole("run_header_junk");
    // the numbers of the first and the last scan become the same: one scan declared, twelve in the index
    for junk in [0xabu8, 0x00] {
        let (key, detail) = refusal(put(&b, at, &[junk; 4096]));
        assert_eq!(key, "err.file.rawDamaged", "{junk:#x}: {detail}");
        assert!(detail.contains("the scan index goes on"), "{detail}");
    }
}

#[test]
fn a_scan_count_the_index_does_not_hold_is_refused() {
    let (b, at) = whole("run_header_count");
    for (field, value) in [
        (LAST_SCAN, SCANS as u32 - 1),
        (LAST_SCAN, SCANS as u32 + 1),
        (FIRST_SCAN, 0),
        (FIRST_SCAN, 2),
    ] {
        let (key, detail) = refusal(put(&b, at + field, &value.to_le_bytes()));
        assert_eq!(key, "err.file.rawDamaged", "{field}={value}: {detail}");
        assert!(detail.contains("scans declared"), "{detail}");
    }
}

#[test]
fn no_event_declared_over_a_table_of_events_is_refused() {
    let (b, at) = whole("run_header_events");
    let (key, detail) = refusal(put(&b, at + EVENTS, &0u32.to_le_bytes()));
    assert_eq!(key, "err.file.rawDamaged", "{detail}");
    assert!(detail.contains("no scan event declared"), "{detail}");
}

#[test]
fn an_error_log_past_the_events_counts_every_header_as_damaged() {
    let (b, at) = whole("run_header_trailer");
    let mut good = common_thermo_hr::reader_of(b.clone());
    assert_eq!(good.losses(0).unwrap().headers, 0);
    let mut l = common_thermo_hr::reader_of(put(&b, at + ERROR_LOG, &[0xab; 4]));
    let losses = l.losses(0).unwrap();
    // the scans are read with every point; only their trailer values are gone
    assert_eq!((losses.read, losses.headers), (SCANS, SCANS));
    for k in 0..SCANS {
        assert_eq!(l.scan(0, k).unwrap().mz, good.scan(0, k).unwrap().mz);
    }
}

/// The names and paths between the scan numbers and the addresses say nothing about the scans: junk there changes nothing.
#[test]
fn junk_over_the_names_of_the_run_header_reads_the_whole_file() {
    let (b, at) = whole("run_header_names");
    let mut l = common_thermo_hr::reader_of(put(&b, at + 600, &[0xab; 4096]));
    assert_eq!(l.losses(0).unwrap().headers, 0);
    assert_eq!(l.index(0).unwrap().len(), SCANS);
}
