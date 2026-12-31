#![cfg(feature = "shimadzu")]
//! The photodiode array of a `.lcd` on containers built here (invented numbers): the matrix, its trace, and what a damaged stream leaves.
mod common;
#[path = "shared/via_session.rs"]
mod via_session;

use common::file_set;
use common::shimadzu::lcd2020_with;
use common::shimadzu_pda::*;
use common::shimadzu_qtof::{lcd_qtof_with, RUN};
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::{Limits, Reader, SPECTRUM_DAMAGED};

fn open(b: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set("t.lcd", b), &Limits::sito())
        .unwrap_or_else(|e| panic!("{} {:?}", e.key, e.params))
}

fn row(k: usize) -> Vec<f32> {
    counts(k)
        .iter()
        .map(|&v| (v as f64 * 1e-3) as f32)
        .collect()
}

/// The matrix of `l` holds the spectra `kept`, each at its own time.
fn holds(l: &mut dyn Reader, kept: &[usize]) {
    let d = l.dad_data(0).unwrap().expect("a detector");
    let times: Vec<f64> = kept
        .iter()
        .map(|&k| f64::from(START + STEP * k as u32) / 60_000.0)
        .collect();
    assert_eq!(d.time_min, times);
    let nm: Vec<f64> = WAVES.iter().map(|&w| f64::from(w) / 100.0).collect();
    assert_eq!(d.wavelengths_nm, nm);
    let values: Vec<f32> = kept.iter().flat_map(|&k| row(k)).collect();
    assert_eq!(d.matrix_mau, values);
}

#[test]
fn both_readers_give_the_matrix_and_its_trace() {
    for b in [lcd2020_with(2, pda(5)), lcd_qtof_with(RUN, pda(5))] {
        let mut l = open(b);
        holds(&mut *l, &[0, 1, 2, 3, 4]);
        let c = l.chromatograms(0).unwrap();
        let uv: Vec<_> = c.iter().filter(|c| c.tipo == ChromKind::Pda).collect();
        assert_eq!(uv.len(), 1);
        assert_eq!(
            (uv[0].id.as_str(), uv[0].unita.as_str()),
            ("DAD TWC", "mAU")
        );
        let t = l.chromatogram(0, "DAD TWC").unwrap();
        let sums: Vec<f64> = (0..5)
            .map(|k| counts(k).iter().sum::<i64>() as f64 * 1e-3)
            .collect();
        assert_eq!(t.intensity, sums);
        assert_eq!(l.losses(0).unwrap().cause, "");
    }
}

#[test]
fn a_damaged_spectrum_is_left_out_and_told() {
    let size = block(&counts(0)).len();
    // a length that no longer closes its run; the last byte of the highest value
    for (at, bit) in [(24, 1), (40, 1)] {
        let mut s = pda(4);
        stream(&mut s, "3D Raw Data")[size + at] ^= bit;
        for b in [lcd2020_with(2, s.clone()), lcd_qtof_with(RUN, s)] {
            via_session::loses_the_same(|| open(b.clone()));
            let mut l = open(b);
            holds(&mut *l, &[0, 2, 3]);
            assert_eq!(l.losses(0).unwrap().cause, SPECTRUM_DAMAGED);
            assert!(l
                .method(0)
                .unwrap()
                .contains("1 of 4 UV spectra not decoded"));
        }
    }
}

#[test]
fn a_change_that_no_maximum_shows_is_told_by_the_checksum() {
    let mut s = pda(3);
    // the first value of a spectrum, far below its maximum: the difference after it moves with it
    stream(&mut s, "3D Raw Data")[26] ^= 1;
    let mut l = open(lcd2020_with(2, s));
    assert_eq!(l.dad_data(0).unwrap().unwrap().time_min.len(), 3);
    assert_eq!(l.losses(0).unwrap().cause, SPECTRUM_DAMAGED);
}

#[test]
fn maxima_counted_from_the_first_spectrum_are_accepted() {
    let tops: Vec<i64> = (0..3).map(|k| 7 * k).collect();
    let mut s = pda(3);
    *stream(&mut s, "Max Plot") = block(&tops);
    let mut l = open(lcd2020_with(2, s));
    holds(&mut *l, &[0, 1, 2]);
    assert_eq!(l.losses(0).unwrap().cause, "");
}

#[test]
fn a_detector_with_no_spectrum_read_is_told_as_lost() {
    let mut s = pda(3);
    *stream(&mut s, "Max Plot") = block(&[-1, -1, -1]);
    let mut l = open(lcd2020_with(2, s));
    assert!(l.dad_data(0).unwrap().is_none());
    assert!(!l.losses(0).unwrap().cause.is_empty());
}

#[test]
fn the_spectra_after_a_lost_head_are_lost() {
    let size = block(&counts(0)).len();
    let mut s = pda(4);
    stream(&mut s, "3D Raw Data").truncate(2 * size + 30);
    let mut l = open(lcd2020_with(2, s));
    holds(&mut *l, &[0, 1]);
    assert_eq!(l.losses(0).unwrap().cause, SPECTRUM_DAMAGED);
}

#[test]
fn a_detector_that_does_not_say_its_axes_is_named_and_the_scans_stay() {
    let unit = |s: &mut Streams| stream(s, "Status")[36] = b'x';
    let axis = |s: &mut Streams| stream(s, "Wavelength Table")[4..8].fill(0xff);
    for change in [&unit as &dyn Fn(&mut Streams), &axis] {
        let mut s = pda(3);
        change(&mut s);
        let mut l = open(lcd2020_with(2, s));
        assert!(l.dad_data(0).unwrap().is_none());
        assert_eq!(l.index(0).unwrap().len(), 4);
        assert!(l.method(0).unwrap().contains("PDA 3D Raw Data ("));
    }
}

#[test]
fn a_file_without_the_detector_has_no_matrix() {
    let mut l = open(lcd2020_with(2, Vec::new()));
    assert!(l.dad_data(0).unwrap().is_none());
    assert!(l.chromatogram(0, "DAD TWC").is_err());
}
