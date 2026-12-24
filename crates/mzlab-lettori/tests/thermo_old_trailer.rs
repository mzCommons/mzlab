#![cfg(feature = "thermo")]
//! The scan trailer (ion injection time, charge...) of the versions before 64 lies after the error log, as in the later ones. Versions 57 and 63 were
//! opened without it and with no warning. Built files only (`common/thermo.rs`, invented numbers).
mod common;

use common::thermo::Raw;
use mzlab_core::readers::{FileSet, Limits, Member};
use mzlab_core::readers_mzml::Conversion;
use opentfraw::RawFileReader;
use std::io::Cursor;

const SCANS: u32 = 6;

fn with_trailer(version: u32) -> Vec<u8> {
    let mut r = Raw::tsq(version, SCANS);
    r.trailer = (0..SCANS)
        .map(|k| (12.5 + k as f32, 1 + k as i32 % 3))
        .collect();
    r.bytes()
}

fn mzml_and_method(b: Vec<u8>) -> (String, String) {
    let set = FileSet {
        members: vec![Member {
            name: "x.raw".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    let mut l = match mzlab_lettori::open(set, &Limits::sito()) {
        Ok(l) => l,
        Err(e) => panic!("refused: {} {:?}", e.key, e.params),
    };
    let method = l.method(0).unwrap();
    let xml = Conversion::default()
        .write(&mut *l, 0, Vec::new(), &mut |_, _| {})
        .expect("converts");
    (String::from_utf8_lossy(&xml).into_owned(), method)
}

#[test]
fn every_old_version_gives_the_trailer_of_each_scan() {
    for v in [57, 60, 62, 63] {
        let b = with_trailer(v);
        let r = RawFileReader::open(Cursor::new(b.clone())).unwrap_or_else(|e| panic!("v{v}: {e}"));
        assert!(r.warnings.is_empty(), "v{v}: {:?}", r.warnings);
        for k in 0..SCANS {
            let p = r
                .scan_params(&mut Cursor::new(b.clone()), k + 1)
                .unwrap_or_else(|| panic!("v{v}: scan {} has no trailer", k + 1));
            assert_eq!(p.ion_injection_time_ms(), Some(12.5 + f64::from(k)), "v{v}");
            assert_eq!(p.charge_state(), Some(1 + k as i32 % 3), "v{v}");
        }
    }
}

#[test]
fn the_mzml_of_an_old_file_has_the_injection_time() {
    for v in [57, 63] {
        let (xml, method) = mzml_and_method(with_trailer(v));
        assert_eq!(xml.matches("MS:1000927").count(), SCANS as usize, "v{v}");
        assert!(xml.contains(r#"value="12.5""#), "v{v}");
        assert!(!method.contains("Scan trailer"), "v{v}: {method}");
    }
}

#[test]
fn an_old_file_without_a_trailer_says_so() {
    for v in [57, 63] {
        let (_, method) = mzml_and_method(Raw::tsq(v, SCANS).bytes());
        assert!(
            method.contains("Scan trailer: records not found"),
            "v{v}: {method}"
        );
    }
}
