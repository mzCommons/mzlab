#![cfg(feature = "thermo")]
//! A Thermo `.raw` cut before its MS run header, with the UV run headers still readable, is a cut file (`err.file.rawTruncated`), not a
//! 0-MS file that converts to an mzML with no spectrum and exit 0 (`#4932`). Pure-Rust synthetic `.raw` only.
#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use std::io::Cursor;

use mzlab_core::readers::{FileSet, Limits, Member};
use opentfraw::RawFileReader;

mod common_thermo_multi_uv;
use common_thermo_multi_uv::{
    build_raw_ms_last, build_raw_ms_last_addrs, build_raw_ms_last_listed, AnalogSpec,
};

fn uv() -> [AnalogSpec<'static>; 1] {
    [AnalogSpec {
        name: "UV_VIS_1",
        unit: "mAU",
        stride_16: true,
        points: &[(0.1, 10.0), (0.5, 42.0), (1.0, 15.0)],
    }]
}

fn set(b: Vec<u8>) -> FileSet {
    FileSet {
        members: vec![Member {
            name: "cut.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    }
}

#[test]
fn intact_file_with_uv_before_ms_opens_with_its_scans() {
    let (raw, _) = build_raw_ms_last(3, &uv());
    let r = RawFileReader::open(Cursor::new(&raw)).unwrap();
    assert_eq!(r.num_scans, 3);
}

#[test]
fn cut_before_the_ms_run_header_keeps_only_the_points_of_the_packets() {
    let (raw, ms_rh) = build_raw_ms_last(3, &uv());
    let cut = raw[..(ms_rh as usize + 8)].to_vec();
    match RawFileReader::open(Cursor::new(&cut)) {
        Err(opentfraw::Error::Truncated { stage, .. }) => assert_eq!(stage, "RunHeader"),
        other => panic!("expected a cut-file refusal, got {:?}", other.map(|_| ())),
    }
    // the reader refuses the run; its scan packets are still walked, and the run says the index is lost
    let mut l = mzlab_lettori::open(set(cut), &Limits::sito()).unwrap();
    let lost = l.losses(0).unwrap();
    assert_eq!(lost.cause, mzlab_core::readers::NO_INDEX);
    assert!(lost.partial() && lost.no_times);
}

#[test]
fn an_unreadable_earlier_run_header_does_not_hide_the_cut_of_the_ms_one() {
    // the first UV header holds a lone UTF-16 surrogate in its first file name (a read error that is not `Truncated`), the second is intact
    // and the MS header is gone: the cut file must still be refused, not opened as a 0-MS run
    let ([a], [b]) = (uv(), uv());
    let two = [a, b];
    let (mut raw, addrs) = build_raw_ms_last_addrs(3, &two);
    let name0 = addrs[0] as usize + 592;
    raw[name0..name0 + 2].copy_from_slice(&[0x00, 0xD8]);
    let cut = raw[..(addrs[2] as usize + 8)].to_vec();
    match RawFileReader::open(Cursor::new(&cut)) {
        Err(opentfraw::Error::Truncated { stage, .. }) => assert_eq!(stage, "RunHeader"),
        other => panic!("expected a cut-file refusal, got {:?}", other.map(|_| ())),
    }
}

#[test]
fn a_cut_header_listed_first_keeps_its_truncation_when_no_header_is_readable() {
    // the MS header is listed first and cut; the only other controller holds a lone UTF-16 surrogate (an error that is not `Truncated`):
    // no header is readable and the first error is the answer, as before the cut was kept apart
    let (mut raw, addrs) = build_raw_ms_last_listed(3, &uv(), true);
    let name0 = addrs[0] as usize + 592;
    raw[name0..name0 + 2].copy_from_slice(&[0x00, 0xD8]);
    let cut = raw[..(addrs[1] as usize + 8)].to_vec();
    match RawFileReader::open(Cursor::new(&cut)) {
        Err(opentfraw::Error::Truncated { stage, .. }) => assert_eq!(stage, "RunHeader"),
        other => panic!(
            "expected the cut-file refusal first, got {:?}",
            other.map(|_| ())
        ),
    }
}
