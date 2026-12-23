#![cfg(feature = "shimadzu")]
//! A Shimadzu `.qgd` where every record says its own layout (invented numbers): full scans and SIM in turn, and the 4-byte intensities of an MRM record.
mod common;

use common::shimadzu::*;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader};

fn open(b: Vec<u8>) -> Box<dyn Reader> {
    let fs = FileSet {
        members: vec![Member {
            name: "a.qgd".into(),
            dim: b.len() as u64,
            data: Box::new(b),
            sha1: None,
        }],
    };
    mzlab_lettori::open_bare(fs, &Limits::sito()).unwrap()
}

/// Both halves of a Scan/SIM file are read, the SIM without its unused channel. The scans hold few ions with one m/z list, and are still scans: the record says it, not the list.
#[test]
fn a_scan_sim_file_keeps_its_scans_and_its_sim() {
    let mut l = open(qgd_scan_sim(6));
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 12);
    for (k, v) in ix.iter().enumerate() {
        let (filter, mz, tic) = if k % 2 == 0 {
            ("EI scan", vec![50.5, 61.5, 90.5], 745.0)
        } else {
            ("EI SIM", vec![61.5, 90.5], 908.0)
        };
        assert_eq!((v.filtro.as_str(), v.tic), (filter, tic), "record {k}");
        assert_eq!(v.rt, ix[k / 2 * 2].rt, "a pair has one time");
        let s = l.scan(0, k).unwrap();
        assert_eq!(s.mz, mz, "record {k}: the unused SIM channel is no point");
        assert_eq!(s.intensity.iter().sum::<f32>() as f64, tic, "record {k}");
    }
}

/// The width code 1 is 4 bytes, and the top bit of the intensity is not counts.
#[test]
fn an_mrm_record_with_four_byte_intensities_is_read() {
    let mut l = open(qgd_mrm_wide(3));
    let id = l
        .chromatograms(0)
        .unwrap()
        .iter()
        .find(|c| c.tipo == ChromKind::Srm)
        .map(|c| c.id.clone())
        .unwrap();
    let c = l.chromatogram(0, &id).unwrap();
    assert_eq!((c.q1, c.q3), (Some(200.0), Some(100.0)));
    assert_eq!(c.intensity, vec![70_000.0; 3]);
}
