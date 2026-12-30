#![cfg(feature = "shimadzu")]
//! The LCMS-IT-TOF `.lcd` on containers built here (invented numbers): m/z of both polarities, intensities, precursor, UV, damaged scans, cut copies and refusals.
mod common;
#[path = "shared/via_session.rs"]
mod via_session;

use common::shimadzu_ittof::*;
use common::shimadzu_pda::pda;
use common::{file_set, written_mzml};
use mzlab_core::error::Error;
use mzlab_core::readers::{Limits, Reader};

fn try_open(b: Vec<u8>) -> Result<Box<dyn Reader>, Error> {
    mzlab_lettori::open_bare(file_set("t.lcd", b), &Limits::sito())
}

fn open(b: Vec<u8>) -> Box<dyn Reader> {
    try_open(b).unwrap_or_else(|e| panic!("{} {:?}", e.key, e.params))
}

fn near(a: f64, b: f64) {
    assert!((a / b - 1.0).abs() < 1e-7, "{a} and {b}");
}

#[test]
fn the_scans_have_their_masses_times_and_intensities() {
    let mut l = open(lcd_ittof(2));
    let ix = l.index(0).unwrap().to_vec();
    let kind: Vec<_> = ix.iter().map(|e| (e.livello, e.polarita)).collect();
    assert_eq!(kind, [(1, 1), (2, 1), (1, -1), (1, 1), (2, 1), (1, -1)]);
    near(ix[1].rt, 1_800.0 / 60_000.0);
    assert_eq!(ix[0].tic, 350.0 * 128.0);
    assert_eq!(ix[1].tic, 350.0 * 200.0);
    let s = l.scan(0, 0).unwrap();
    assert!(s.profile);
    // each peak between two empty samples
    let y = [0, 10, 50, 20, 0, 0, 30, 200, 40, 0].map(|y| (y * 128) as f32);
    assert_eq!(s.intensity, y);
    near(s.mz[2], mz(3_001.0, false));
    near(s.mz[9], mz(8_003.0, false));
    // the later cycle has one count more, the MS2 scan another scale
    assert_eq!(l.scan(0, 4).unwrap().intensity[7], 201.0 * 200.0);
    let n = l.scan(0, 2).unwrap();
    near(n.mz[7], mz(8_001.0, true));
}

#[test]
fn only_a_product_ion_scan_has_a_precursor() {
    let mut l = open(lcd_ittof(1));
    let ix = l.index(0).unwrap().to_vec();
    assert_eq!(ix[0].precursore, None);
    assert_eq!(ix[1].precursore, Some(ION));
    assert!(ix[1].filtro.contains("product ion MS2 321.5000"));
    let head = l.scan_header(0, 1).unwrap();
    let charge = head.iter().find(|f| f.name == "precursor charge").unwrap();
    assert_eq!(charge.valore, "2");
    assert!(l
        .scan_header(0, 0)
        .unwrap()
        .iter()
        .all(|f| f.name != "precursor charge"));
}

#[test]
fn the_mzml_names_the_instrument_and_the_method_the_calibration() {
    let mut l = open(lcd_ittof(1));
    let x = String::from_utf8(written_mzml(&mut l)).unwrap();
    for term in [
        "accession=\"MS:1000604\" name=\"LCMS-IT-TOF\"",
        "MS:1000264",
        "MS:1000084",
        "MS:1000128",
        "MS:1000129",
        "MS:1000744",
        "2021-03-04T05:06:07",
    ] {
        assert!(x.contains(term), "{term}");
    }
    assert!(!x.contains("operatorXyz") && !x.contains("personQ"));
    let m = l.method(0).unwrap();
    assert!(m.contains("operatorXyz") && m.contains("Sample A") && m.contains("LCMSsolution"));
    for p in ["positive", "negative"] {
        assert!(m.contains(&format!("m/z calibration, {p} scans")), "{m}");
    }
}

#[test]
fn the_uv_detector_of_the_run_is_read_too() {
    let mut l = open(lcd_ittof_of(2, &[MS], pda(4), ""));
    assert!(l.dad_map(0).unwrap().is_some());
    assert_eq!(l.chromatograms(0).unwrap().len(), 2);
}

#[test]
fn a_damaged_scan_is_counted_and_the_others_are_read() {
    let mut b = lcd_ittof(3);
    let peak: Vec<u8> = [0x8003u16, 30, 200, 40]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    let at = b.windows(8).position(|w| w == peak).unwrap();
    // a count no longer agrees with the total the file keeps
    b[at + 2] ^= 4;
    via_session::loses_the_same(|| open(b.clone()));
    let mut l = open(b);
    let ids: Vec<_> = l.index(0).unwrap().iter().map(|e| e.id.clone()).collect();
    assert_eq!(ids.len(), 8);
    assert_eq!(ids[0], "scan=2");
    assert_eq!(l.losses(0).unwrap().lost(), 1);
}

#[test]
fn data_with_no_calibration_are_refused_with_the_reason() {
    let b = lcd_ittof_of(2, &[MS], Vec::new(), "TTFL Tuning/Tuning Result 01");
    let e = try_open(b).err().expect("refused");
    assert_eq!(e.key, "err.file.shimadzu");
    let detail = format!("{:?}", e.params);
    assert!(detail.contains("LCMS-IT-TOF"), "{detail}");
}
