#![cfg(feature = "shimadzu")]
//! The Q-TOF `.lcd` on containers built here (invented numbers): profiles and centroids, the calibration table and the mass correction, precursors, damaged scans and refusals.
mod common;
#[path = "shared/via_session.rs"]
mod via_session;

use common::ole::ole;
use common::shimadzu_qtof::*;
use common::{file_set, written_mzml};
use mzlab_core::readers::{Limits, Reader};

fn open(b: Vec<u8>) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set("t.lcd", b), &Limits::sito())
        .unwrap_or_else(|e| panic!("{} {:?}", e.key, e.params))
}

/// The m/z of a bin by table `k` (from 0) of the synthetic file, corrected or not.
fn mz(bin: u64, k: f64, corrected: bool) -> f64 {
    let t = bin as f64 * 4_294_967_296.0 * if corrected { 1.0 + 40e-6 } else { 1.0 };
    let r = t * SLOPE;
    r * r * (1.0 + 20e-6 * k)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 6e-5, "{a} and {b}");
}

#[test]
fn a_run_with_dependent_scans_gives_profiles_precursors_and_the_first_table() {
    let mut l = open(lcd_qtof_run(RUN));
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix.len(), 8);
    assert_eq!((ix[0].livello, ix[1].livello), (1, 2));
    assert_eq!(ix[0].polarita, 1);
    // raw counts x 100 / 50; the TIC is that of the centroids
    assert_eq!(ix[0].tic, 2.0 * (1001.0 + 2001.0));
    assert!((ix[3].rt - 1800.0 / 60_000.0).abs() < 1e-12);
    let s = l.scan(0, 0).unwrap();
    assert!(s.profile);
    // the ends of the range, and each peak between two empty bins
    let y = [0, 0, 40, 2002, 80, 0, 0, 80, 4002, 160, 0, 0].map(|y| y as f32);
    assert_eq!(s.intensity, y);
    assert_eq!((s.mz[0], s.mz[11]), (100.0, 400.0));
    near(s.mz[3], mz(bin(150.0) + 2, 0.0, false));
    // the precursor is the peak of the survey scan, not the value 0.004 away of the method
    let p = ix[1].precursore.unwrap();
    near(p, mz(bin(220.0) + 2, 0.0, false));
    assert!(ix[1].filtro.contains(&format!("product ion {p:.4}")));
}

#[test]
fn a_run_of_survey_scans_alone_uses_the_third_table() {
    let run = Run {
        dependent: false,
        negative: true,
        ..RUN
    };
    let mut l = open(lcd_qtof_run(run));
    let s = l.scan(0, 0).unwrap();
    assert_eq!((s.polarity, s.level), (-1, 1));
    near(s.mz[3], mz(bin(150.0) + 2, 2.0, false));
    let m = l.method(0).unwrap();
    assert!(m.contains("tuning table 3"), "{m}");
    assert!(m.contains("negative scans") && !m.contains("positive scans"));
}

#[test]
fn the_mass_correction_of_the_run_moves_the_masses() {
    let run = Run {
        corrected: true,
        ..RUN
    };
    let mut l = open(lcd_qtof_run(run));
    near(l.scan(0, 0).unwrap().mz[3], mz(bin(150.0) + 2, 0.0, true));
    let m = l.method(0).unwrap();
    assert!(
        m.contains("tuning table 1, with the mass correction"),
        "{m}"
    );
}

#[test]
fn a_run_with_centroids_alone_gives_the_centroids() {
    let run = Run {
        profile: false,
        ..RUN
    };
    let mut l = open(lcd_qtof_run(run));
    let s = l.scan(0, 0).unwrap();
    assert!(!s.profile);
    assert_eq!(s.intensity, vec![2002.0, 4002.0]);
    near(s.mz[1], mz(bin(220.0) + 2, 0.0, false));
}

#[test]
fn the_mzml_says_the_analyzer_the_range_and_the_precursor() {
    let mut l = open(lcd_qtof_run(RUN));
    let x = String::from_utf8(written_mzml(&mut l)).unwrap();
    for term in ["MS:1000084", "MS:1000128", "MS:1000501", "MS:1000744"] {
        assert!(x.contains(term), "{term}");
    }
    assert!(x.contains("<spectrumList count=\"8\""));
}

#[test]
fn a_damaged_profile_is_an_error_and_not_other_numbers() {
    let good = lcd_qtof_run(RUN);
    let want = open(good.clone()).scan(0, 0).unwrap();
    // the highest bin of the first scan: the sum the file keeps no longer agrees
    let at = good
        .windows(9)
        .position(|w| w == [20, 0, 0, 0xE9, 3, 0, 40, 0, 0])
        .unwrap();
    let mut bad = good;
    bad[at + 3] ^= 0x10;
    via_session::loses_the_same(|| open(bad.clone()));
    let mut l = open(bad);
    assert_eq!(l.scan(0, 0).unwrap_err().key, "err.file.shimadzu");
    assert_eq!(l.index(0).unwrap().len(), 8);
    assert_ne!(l.scan(0, 2).unwrap().mz, want.mz);
}

#[test]
fn data_that_do_not_say_their_events_are_refused() {
    let b = ole(&[
        ("Mass Raw Data/MS Raw Data", Vec::new()),
        ("QTFL RawData/Profile Data", vec![1, 2, 3, 4, 5, 6, 7, 8]),
        ("QTFL RawData/Retention Time", vec![0; 12]),
    ]);
    let e = mzlab_lettori::open_bare(file_set("q.lcd", b), &Limits::sito())
        .err()
        .expect("refused");
    assert_eq!(e.key, "err.file.shimadzu");
    let detail = format!("{:?}", e.params);
    assert!(detail.contains("Q-TOF"), "{detail}");
}
