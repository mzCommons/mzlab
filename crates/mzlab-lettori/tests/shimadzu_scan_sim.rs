#![cfg(feature = "shimadzu")]
//! A Shimadzu `.qgd` where every record says its own layout (invented numbers): full scans and SIM in turn, and the 4-byte intensities of an MRM record.
//! Zeros in a SIM record are unused channels; in a full scan they are damage.
mod common;

use common::shimadzu::*;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{FileSet, Limits, Member, Reader, SPECTRUM_DAMAGED};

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

/// Zeros written over the points of a full scan are damage, not unused channels: the scan is told as damaged, never read with fewer points and a lower sum.
#[test]
fn zeros_over_a_full_scan_are_told_as_damage() {
    let mut b = lcd2020(3);
    // the points of the second scan: (m/z x 20, counts) from (2100, 21), 6 bytes each
    let point: Vec<u8> = [&2100u16.to_le_bytes()[..], &21u32.to_le_bytes()].concat();
    let at = b.windows(6).position(|w| w == point).unwrap();
    b[at..at + 5 * 6].fill(0);
    let mut l = open(b);
    assert_eq!(l.index(0).unwrap().len(), 6);
    assert_eq!(l.scan(0, 0).unwrap().mz.len(), 8);
    assert_eq!(l.scan(0, 1).unwrap_err().key, "err.file.scanImplausible");
    let lost = l.losses(0).unwrap();
    assert_eq!((lost.read, lost.declared), (5, 6));
}

/// The instrument writes the sum of the points of a record as its TIC. The last TIC as zeros, or the last counts, are the end of a copy that did not arrive:
/// the run keeps its records and says that one is damaged. A whole run says nothing.
#[test]
fn an_end_of_zeros_does_not_agree_with_the_tic_and_is_told() {
    for b in [qgd(6), qgd_scan_sim(3), qgd_mrm(4), lcd2020(3), lcd_tlm(4)] {
        let mut whole = open(b.clone());
        assert_eq!(whole.losses(0).unwrap().cause, "");
        let n = whole.index(0).unwrap().len();
        let tic = whole.chromatogram(0, "TIC").unwrap().intensity;
        let stream: Vec<u8> = (tic.iter())
            .flat_map(|v| (*v as u64).to_le_bytes())
            .collect();
        let at = b.windows(stream.len()).position(|w| w == stream).unwrap();
        for lost in [1, 2] {
            let mut b = b.clone();
            b[at + stream.len() - 8 * lost..at + stream.len()].fill(0);
            let mut l = open(b);
            assert_eq!(l.index(0).unwrap().len(), n, "every scan stays");
            let told = l.losses(0).unwrap();
            assert_eq!((told.lost(), told.cause), (lost, SPECTRUM_DAMAGED));
        }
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
