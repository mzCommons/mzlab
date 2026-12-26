#![cfg(feature = "thermo")]
//! RAW-GUESS-FOLLOWUPS on built Thermo files (`common/thermo.rs`, invented numbers): the head of a guessed layout says so, and the run metadata names the
//! version the file wrote apart from the layout it is read with.
mod common;

use common::thermo::Raw;
use opentfraw::RawFileReader;
use std::io::Cursor;

fn head(declared: u32, layout: u32) -> opentfraw::ScanHead {
    let mut raw = Raw::tsq(layout, 30);
    raw.declared_version = declared;
    RawFileReader::scan_head(Cursor::new(raw.bytes())).unwrap()
}

/// A guessed layout is named by the head, so the provisional TIC does not leave before the sampled-scan check of `open`; a verified one and a verified alias are not.
#[test]
fn a_head_names_a_guessed_layout() {
    assert!(!head(63, 63).layout_guessed());
    assert!(head(58, 57).layout_guessed());
    assert!(!head(50, 57).layout_guessed());
    assert!(!head(61, 60).layout_guessed());
}

/// 50 read as 57 reports both numbers.
#[test]
fn the_run_metadata_names_the_written_version_and_the_layout() {
    let mut raw = Raw::tsq(57, 30);
    raw.declared_version = 50;
    let r = RawFileReader::open(Cursor::new(raw.bytes())).unwrap_or_else(|e| panic!("{e}"));
    let extra: std::collections::BTreeMap<_, _> =
        opentfraw::mzml::run_terms(&r).extra.into_iter().collect();
    assert_eq!(extra["opentfraw.raw_version"], "50");
    assert_eq!(extra["opentfraw.raw_layout"], "57");
}
