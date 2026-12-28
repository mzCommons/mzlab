//! The backup of a Chromeleon sequence: its injections, their channels in each way of packing, the spectra of a diode array, and what is left of a cut or damaged
//! copy, the `.raw` of a mass spectrometer. Every value is invented.
#![cfg(feature = "tutte")]

use common_traces::read::*;
use common_traces::*;
use mzlab_core::mzml::ChromKind;
use mzlab_core::readers::Reader;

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
    let second = at(b"3DRawSpc") + cmbx::spectrum(0.5, 200.0, &[100, 150, -50]).len();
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

/// The `.raw` alone, as the backup names it.
fn alone(b: &[u8]) -> Box<dyn Reader> {
    open("4_101112004.raw", b).unwrap()
}

#[test]
fn the_raw_of_a_mass_spectrometer_gives_its_spectra() {
    let run = thermo();
    let (mut one, mut r) = (alone(&run), open("a.cmbx", &cmbx_with(&run)).unwrap());
    let kinds: Vec<_> = r.listing().samples.into_iter().map(|s| s.kinds).collect();
    assert_eq!(kinds, [vec!["ms", "dad"], vec![]], "without reading them");
    let rows = one.index(0).unwrap().to_vec();
    assert!(!rows.is_empty());
    assert_eq!(r.index(0).unwrap(), rows);
    assert_eq!(r.samples()[0].scansioni, rows.len());
    for k in 0..rows.len() {
        let s = one.scan(0, k).unwrap();
        assert_eq!(r.scan(0, k).unwrap(), s);
        assert_eq!(r.scan_header(0, k).unwrap(), one.scan_header(0, k).unwrap());
        assert_eq!(
            r.scan_profile(0, k).unwrap(),
            one.scan_profile(0, k).unwrap()
        );
        let extra = |r: &mut dyn Reader| format!("{:?}", r.scan_extra(0, k, &s));
        assert_eq!(extra(&mut *r), extra(&mut *one));
    }
    // the traces of the run come first, then those of the backup
    let names: Vec<_> = listed(&mut *r, 0).into_iter().map(|t| t.0).collect();
    let mut both: Vec<_> = listed(&mut *one, 0).into_iter().map(|t| t.0).collect();
    both.extend(["UV_VIS_1", "UV_VIS_2 254 nm", "Pump_Pressure", "DAD TWC"].map(String::from));
    assert_eq!(names, both);
    assert_eq!(points(&mut *r, 0, "TIC"), points(&mut *one, 0, "TIC"));
    assert_eq!(points(&mut *r, 0, "UV_VIS_1").1, [0.5, 1.5, -0.25]);
    assert_eq!(r.dad_data(0).unwrap().unwrap().time_min, [0.5, 1.0]);
    assert_eq!((lost(&mut *r, 0), lost(&mut *r, 1)), (0, 0));
    // the injection without a mass spectrometer has no scans
    assert!(r.index(1).unwrap().is_empty() && r.scan(1, 0).is_err());
}

#[test]
fn the_header_names_both_files_and_the_document_what_both_say() {
    let run = thermo();
    let (mut one, mut r) = (alone(&run), open("a.cmbx", &cmbx_with(&run)).unwrap());
    let (of, h) = (one.mzml_header(0).unwrap(), r.mzml_header(0).unwrap());
    let (of, h) = (of.unwrap(), h.unwrap());
    assert_eq!(h.run, "Sample A");
    assert_eq!(h.sources, ["4_101112004.raw", "a.cmbx"]);
    assert_eq!(h.source_sha1.len(), 2);
    assert_eq!(h.source_sha1[0], of.source_sha1[0]);
    assert_eq!(h.instrument, of.instrument);
    let doc: serde_json::Value = serde_json::from_str(&r.method(0).unwrap()).unwrap();
    let was: serde_json::Value = serde_json::from_str(&one.method(0).unwrap()).unwrap();
    assert_eq!(doc["origin"]["format"], "thermo-raw");
    let fields = |d: &serde_json::Value| d["fields"].as_array().map_or(0, Vec::len);
    let more = fields(&doc) - fields(&was);
    assert!(more > 4 && doc.to_string().contains("Invented sequence"));
    assert_eq!(doc["fields"][more], was["fields"][0]);
}

#[test]
fn a_cut_or_damaged_raw_keeps_what_it_has() {
    let (run, whole) = (thermo(), cmbx_with(&thermo()));
    let at = |b: &[u8]| whole.windows(b.len()).position(|w| w == b).unwrap();
    let start = at(b"4_101112004.raw") + 15;
    let end = at(b"6_101112006.raw") - 30;
    // the copy ends inside the `.raw`: the traces before it stay
    let mut r = open("a.cmbx", &whole[..start + 40]).unwrap();
    assert_eq!(points(&mut *r, 0, "UV_VIS_1").1, [0.5, 1.5, -0.25]);
    assert!(r.index(0).unwrap().is_empty());
    assert!(r.method(0).unwrap().contains("MSDevice (MSRawItem)"));
    // the `.raw`, the second UV channel and the diode array
    assert_eq!(lost(&mut *r, 0), 3);
    // the `.raw` itself was cut before the backup was made: the same as alone
    let cut = &run[..run.len() - 40];
    let alone = open("4_101112004.raw", cut).map(|mut one| {
        let l = one.losses(0).unwrap();
        (one.index(0).unwrap().len(), l.shown(), l.shown_cause())
    });
    let mut r = open("a.cmbx", &cmbx_with(cut)).unwrap();
    let l = r.losses(0).unwrap();
    let found = (r.index(0).unwrap().len(), l.shown(), l.shown_cause());
    match alone {
        Ok(of) => assert_eq!(found, of),
        Err(_) => assert_eq!(l.detectors, 1),
    }
    // a byte near the end of the packed data is wrong
    let mut b = whole.clone();
    b[end - 12] ^= 0x55;
    let mut r = open("a.cmbx", &b).unwrap();
    let l = r.losses(0).unwrap();
    assert!(l.partial() || l.detectors > 0);
}
