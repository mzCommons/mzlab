//! The backup of a Chromeleon sequence: its injections, their channels in each way of packing, the spectra of a diode array, and what is left of a cut or damaged
//! copy. Every value is invented.
#![cfg(feature = "tutte")]

use common_traces::read::*;
use common_traces::*;
use mzlab_core::mzml::ChromKind;

#[path = "../../mzlab-core/tests/agilent_synth/mod.rs"]
mod agilent_synth;
mod common;
mod common_traces;
mod common_yep;

#[test]
fn each_injection_of_a_cmbx_is_a_sample() {
    let mut r = open("a.cmbx", &cmbx()).unwrap();
    let names: Vec<_> = r.samples().iter().map(|s| s.name.clone()).collect();
    assert_eq!(
        names,
        ["Sample A", "Sample B"],
        "in the order of their times"
    );
    let pressure = ("Pump_Pressure", ChromKind::Pressure, "pascal");
    let uv = ("UV_VIS_1", ChromKind::Pda, "mAU");
    let other = ("UV_VIS_2 254 nm", ChromKind::Pda, "mAU");
    let total = ("DAD TWC", ChromKind::Pda, "mAU");
    is(&listed(&mut *r, 0), &[uv, other, pressure, total]);
    let of = points(&mut *r, 0, "UV_VIS_1");
    assert_eq!(of, (vec![0.0, 0.5, 1.0], vec![0.5, 1.5, -0.25]));
    let (time, bar) = points(&mut *r, 0, "Pump_Pressure");
    assert_eq!(time, [0.0, 1.0 / 120.0, 2.0 / 120.0, 0.025]);
    let bar: Vec<f64> = bar.iter().map(|p| (p / 1e3).round() / 100.0).collect();
    assert_eq!(bar, [100.0, 100.5, 99.5, 99.5]);
    assert_eq!(lost(&mut *r, 0), 0);
    let method = r.method(0).unwrap();
    for said in [
        "Invented sequence",
        "LC_1",
        "RA1",
        "Method A",
        "2024-01-02T11:00",
    ] {
        assert!(method.contains(said), "{said}: {method}");
    }
    // the name of the computer stays out; the mass spectra are told as not read
    assert!(!method.contains("PC-NAME"));
    is(&listed(&mut *r, 1), &[uv]);
    assert_eq!(points(&mut *r, 1, "UV_VIS_1").1, [3.0, 4.0]);
    assert_eq!(lost(&mut *r, 1), 1);
    assert!(r.method(1).unwrap().contains("MSDevice (MSRawItem)"));
    assert_eq!(points(&mut *r, 0, "UV_VIS_1"), of, "the first one again");
}

#[test]
fn a_cut_cmbx_keeps_the_channels_before_the_cut() {
    let b = cmbx();
    let at = |name: &[u8]| b.windows(name.len()).position(|w| w == name).unwrap();
    // without the list of the files; then inside the second section of the UV channel
    let mut r = open("a.cmbx", &b[..at(b"PK\x01\x02")]).unwrap();
    assert_eq!((listed(&mut *r, 0).len(), lost(&mut *r, 0)), (4, 0));
    let next = at(b"3_101112003.raw") - 30;
    let mut r = open("a.cmbx", &b[..next - 6]).unwrap();
    assert_eq!(points(&mut *r, 0, "UV_VIS_1").0, [0.0, 0.5]);
    assert_eq!((lost(&mut *r, 0), lost(&mut *r, 1)), (3, 2));
    assert!(listed(&mut *r, 1).is_empty());
    assert!(open("a.cmbx", &b[..40]).is_err() && open("a.cmbx", b"not a zip").is_err());
}

#[test]
fn a_channel_of_changes_gives_its_points() {
    let mut r = open("a.cmbx", &cmbx()).unwrap();
    let (time, y) = points(&mut *r, 0, "UV_VIS_2 254 nm");
    assert_eq!(time, [0.0, 0.25, 0.5, 0.75, 1.0]);
    assert_eq!(y, [0.0, 1.5, 4.0, 3.5, -2.0]);
}

#[test]
fn the_spectra_of_a_diode_array_have_their_wavelengths() {
    let mut r = open("a.cmbx", &cmbx()).unwrap();
    let dad = r.dad_data(0).unwrap().unwrap();
    assert_eq!(dad.wavelengths_nm, [200.0, 201.2, 202.4]);
    assert_eq!(dad.time_min, [0.5, 1.0]);
    assert_eq!(dad.matrix_mau, [1.0, 1.5, -0.5, 2.0, 0.0, 4.0]);
    assert!(r.dad_data(1).unwrap().is_none());
}

#[test]
fn damaged_spectra_leave_the_others() {
    let whole = cmbx();
    let at = |b: &[u8]| whole.windows(b.len()).position(|w| w == b).unwrap();
    // the second spectrum starts at another wavelength
    let mut b = whole.clone();
    let second = at(b"3DRawSpc") + spectrum(0.5, 200.0, &[100, 150, -50]).len();
    let nm = b[second..].windows(8).position(|w| w == b"PtsLDiff");
    let nm = second + nm.unwrap() + 16;
    b[nm..nm + 8].copy_from_slice(&210f64.to_le_bytes());
    let mut r = open("a.cmbx", &b).unwrap();
    assert_eq!(r.dad_data(0).unwrap().unwrap().time_min, [0.5]);
    assert_eq!(lost(&mut *r, 0), 1);
    // the copy ends inside the second spectrum
    let mut r = open("a.cmbx", &whole[..nm]).unwrap();
    assert_eq!(r.dad_data(0).unwrap().unwrap().time_min, [0.5]);
    assert_eq!(lost(&mut *r, 0), 1);
}
