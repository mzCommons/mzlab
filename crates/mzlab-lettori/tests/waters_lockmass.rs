#![cfg(feature = "waters")]
//! The lock mass of a folder: the reference measured on its function corrects the continuum scans stored as measured, can be left out, and never
//! touches scans the acquisition stored calibrated. The reference is leucine enkephalin, sprayed 50 ppm high.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::{Limits, Reader};

const REFERENCE: f64 = 556.2766;
const ERROR: f64 = 50e-6;

/// Function 1 (the sample, `mark` on its rows) and function 2 (the reference, one peak at `spray`), three scans each.
fn folder(mark: u8, spray: f64) -> Vec<(String, Vec<u8>)> {
    let mut inf = function_record(0x12, 0x25, 1.0, &[(100.0, 1000.0, 0.0)]);
    inf.extend(function_record(0x12, 0xA5, 1.0, &[(100.0, 1000.0, 0.0)]));
    let (mut dat1, mut idx1, mut dat2, mut idx2) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (k, rt) in RT.iter().enumerate() {
        let word = (u32::from(mark) << 24) | 1;
        idx1.extend(idx_row_word(dat1.len() as u32, word, 900.0, *rt));
        dat1.extend(word_int(900).to_le_bytes());
        dat1.extend(word_mz(300.0 + k as f64).to_le_bytes());
        idx2.extend(idx_row_word(dat2.len() as u32, 0x1800_0001, 4000.0, *rt));
        dat2.extend(word_int(4000).to_le_bytes());
        dat2.extend(word_mz(spray).to_le_bytes());
    }
    let header =
        b"$$ Acquired Name: LOCK_001\r\n$$ Cal Function 1: 0,1,T1\r\n$$ Cal Function 2: 0,1,T1\r\n";
    vec![
        ("_FUNCTNS.INF".into(), inf),
        ("_FUNC001.DAT".into(), dat1),
        ("_FUNC001.IDX".into(), idx1),
        ("_FUNC002.DAT".into(), dat2),
        ("_FUNC002.IDX".into(), idx2),
        ("_HEADER.TXT".into(), header.to_vec()),
    ]
}

fn open(mark: u8, spray: f64) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set(folder(mark, spray)), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key))
}

/// The m/z of the first point of the first scan of the sample.
fn sample(l: &mut dyn Reader) -> f64 {
    let k = l
        .index(0)
        .unwrap()
        .iter()
        .position(|v| v.id.starts_with("function=1 "))
        .unwrap();
    l.scan(0, k).unwrap().mz[0]
}

fn said(l: &mut dyn Reader) -> Option<String> {
    let h = l.mzml_header(0).unwrap().unwrap();
    h.run_params
        .into_iter()
        .find(|p| p.0 == "lock mass correction")
        .map(|p| p.1)
}

#[test]
fn a_continuum_run_is_corrected_on_its_reference() {
    let mut l = open(0x18, REFERENCE * (1.0 + ERROR));
    let got = sample(&mut *l);
    assert!((got - 300.0 / (1.0 + ERROR)).abs() < 1e-5, "{got}");
    assert_eq!(said(&mut *l).as_deref(), Some("applied"));
    let h = l.scan_header(0, 0).unwrap();
    let ppm: f64 = h
        .iter()
        .find(|f| f.name == "lock mass correction (ppm)")
        .unwrap()
        .valore
        .parse()
        .unwrap();
    assert!((ppm + 50.0).abs() < 0.05, "{ppm}");
    assert!(l
        .method(0)
        .unwrap()
        .contains("applied to the scans stored as measured"));
}

#[test]
fn left_out_on_request_the_m_z_are_the_measured_ones() {
    let mut l = open(0x18, REFERENCE * (1.0 + ERROR));
    assert!(l.leave_lock_mass(0).unwrap());
    assert!((sample(&mut *l) - 300.0).abs() < 1e-5);
    assert_eq!(said(&mut *l).as_deref(), Some("off"));
}

#[test]
fn scans_stored_calibrated_are_never_corrected_again() {
    let mut l = open(0x4C, REFERENCE * (1.0 + ERROR));
    assert!((sample(&mut *l) - 300.0).abs() < 1e-5);
    assert_eq!(said(&mut *l), None);
    assert!(!l.leave_lock_mass(0).unwrap());
}

#[test]
fn without_a_reference_peak_nothing_is_corrected_and_it_is_said() {
    let mut l = open(0x18, 700.0);
    assert!((sample(&mut *l) - 300.0).abs() < 1e-5);
    assert_eq!(said(&mut *l), None);
    assert!(l.method(0).unwrap().contains("lock mass not corrected"));
}
