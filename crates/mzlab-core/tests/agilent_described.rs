//! What the mzML of an Agilent LC/MS run says of its scans beyond the points: the charge of the precursor and the scan it was chosen from, the beam-type
//! dissociation, the collision energy without the sign of the voltage, the scan window. Synthetic folders, invented numbers.

#![allow(clippy::disallowed_methods)]

mod agilent_synth;

use agilent_synth::lc;
use mzlab_core::readers::{self, FileSet, Limits, Member};

const FULL: i32 = 1;
const PRODUCT: i32 = 512;
const LOSS: i32 = 2048;
const MZ: [f64; 2] = [110.5, 441.75];

/// A scan of the run: its kind, its level and the fields of its record that the mzML describes.
#[derive(Clone, Copy)]
struct Scan {
    kind: i32,
    level: i32,
    ce: f64,
    ion: f64,
    charge: i32,
    parent: i32,
}

const MS1: Scan = Scan {
    kind: FULL,
    level: 1,
    ce: 0.0,
    ion: 0.0,
    charge: 0,
    parent: 0,
};
const MS2: Scan = Scan {
    kind: PRODUCT,
    level: 2,
    ce: 20.0,
    ion: 305.5,
    ..MS1
};

fn put(r: &mut [u8], at: usize, v: &[u8]) {
    r[at..at + v.len()].copy_from_slice(v);
}

fn member(n: &str, b: Vec<u8>) -> Member {
    Member {
        name: format!("x.d/AcqData/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    }
}

/// The mzML of a run of `scans`, its folder with the `more` members.
fn document(scans: &[Scan], xsd: Vec<u8>, more: Vec<Member>) -> String {
    let (mut data, mut records) = (Vec::new(), Vec::new());
    for (k, s) in scans.iter().enumerate() {
        let mut r = lc::record(k as i32 + 1, s.kind, 3, data.len() as i64, 24, 2, 24);
        put(&mut r, 20, &s.level.to_le_bytes());
        put(&mut r, 28, &120f64.to_le_bytes());
        put(&mut r, 76, &s.ce.to_le_bytes());
        put(&mut r, 84, &s.ion.to_le_bytes());
        put(&mut r, 116, &s.charge.to_le_bytes());
        put(&mut r, 144, &s.parent.to_le_bytes());
        put(&mut r, 180, &MZ[0].to_le_bytes());
        put(&mut r, 188, &MZ[1].to_le_bytes());
        records.push(r);
        MZ.iter().for_each(|v| data.extend(v.to_le_bytes()));
        [40f32, 80.0]
            .iter()
            .for_each(|v| data.extend(v.to_le_bytes()));
    }
    let mut members = vec![
        member("MSScan.bin", lc::index(&records)),
        member("MSScan.xsd", xsd),
        member("MSPeak.bin", data),
    ];
    members.extend(more);
    let mut l = readers::open(FileSet { members }, &Limits::sito()).expect("the run opens");
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    String::from_utf8(out).unwrap()
}

/// The `<spectrum>` texts of that mzML.
fn spectra(scans: &[Scan], xsd: Vec<u8>, more: Vec<Member>) -> Vec<String> {
    let text = document(scans, xsd, more);
    let v: Vec<String> = text.split("<spectrum ").skip(1).map(String::from).collect();
    assert_eq!(v.len(), scans.len());
    v
}

fn plain(scans: &[Scan]) -> Vec<String> {
    spectra(scans, lc::xsd("DataDependentScanParamType"), vec![])
}

/// The value of the first cvParam `accession` of a spectrum.
fn value<'a>(s: &'a str, accession: &str) -> Option<&'a str> {
    let rest = s.split_once(&format!("accession=\"{accession}\""))?.1;
    rest.split_once("value=\"")?.1.split('"').next()
}

fn parent(s: &str) -> Option<&str> {
    s.split_once("spectrumRef=\"")?.1.split('"').next()
}

#[test]
fn a_dependent_scan_says_the_charge_and_the_scan_its_ion_was_chosen_from() {
    let of = |charge, parent| Scan {
        charge,
        parent,
        ..MS2
    };
    let v = plain(&[MS1, of(2, 1), of(3, 1), MS1, of(0, 4), of(1, 0)]);
    let said: Vec<_> = v
        .iter()
        .map(|s| (value(s, "MS:1000041"), parent(s)))
        .collect();
    assert_eq!(
        said,
        [
            (None, None),
            (Some("2"), Some("scan=1")),
            (Some("3"), Some("scan=1")),
            (None, None),
            (None, Some("scan=4")),
            (Some("1"), None),
        ]
    );
    for s in [&v[1], &v[4], &v[5]] {
        assert_eq!(value(s, "MS:1000744"), Some("305.5"));
        assert_eq!(value(s, "MS:1000827"), Some("305.5"));
        assert_eq!(value(s, "MS:1000045"), Some("20"));
        assert_eq!(s.matches("accession=\"MS:1000422\"").count(), 1);
        assert!(!s.contains("MS:1000133"));
        // the intensity of the ion is in no field of the record
        assert_eq!(value(s, "MS:1000042"), None);
    }
}

#[test]
fn a_parent_or_a_charge_that_cannot_be_is_not_written() {
    // a scan that comes later, the scan itself, one of the same level, one that is not in the run, a negative and an impossible charge
    let bad = |charge, parent| Scan {
        charge,
        parent,
        ..MS2
    };
    let first = Scan { parent: 1, ..MS1 };
    let v = plain(&[first, bad(0, 9), bad(-2, 3), bad(100_000, 3), bad(0, 77)]);
    for s in &v {
        assert_eq!((value(s, "MS:1000041"), parent(s)), (None, None));
    }
    // the plain precursor stays
    assert_eq!(value(&v[1], "MS:1000744"), Some("305.5"));
    assert!(v[1].contains("MS:1000422"));
}

#[test]
fn an_energy_has_no_sign_and_a_neutral_loss_no_isolation_window() {
    let negative = Scan { ce: -25.0, ..MS2 };
    let loss = Scan { kind: LOSS, ..MS2 };
    let v = plain(&[negative, loss]);
    assert_eq!(value(&v[0], "MS:1000045"), Some("25"));
    assert!(v[0].contains("<isolationWindow>"));
    assert_eq!(value(&v[1], "MS:1000744"), Some("305.5"));
    assert!(!v[1].contains("<isolationWindow>"));
    assert!(v[1].contains("value=\"Neutral loss\""));
    // its own type, or the scan reads as the fragments of an ion as heavy as the loss
    assert!(v[1].contains("MS:1000326") && !v[1].contains("MS:1000580"));
    assert!(v[0].contains("MS:1000580") && !v[0].contains("MS:1000326"));
}

/// `AcqMethod.xml` with the parameters `(name, value)` of one segment.
fn method(params: &[(&str, &str)]) -> Vec<Member> {
    let mut x = String::new();
    for (n, v) in params {
        x += &format!("&lt;SectionInfo&gt;&lt;SectionType&gt;Parameter&lt;/SectionType&gt;&lt;Name&gt;{n}&lt;/Name&gt;&lt;Value&gt;{v}&lt;/Value&gt;&lt;/SectionInfo&gt;");
    }
    let text = format!("<Report><SCICDevicesXml>{x}</SCICDevicesXml></Report>");
    vec![member("AcqMethod.xml", text.into_bytes())]
}

#[test]
fn a_q_tof_scan_has_the_window_of_its_method_when_there_is_one() {
    let windows = |params: &[(&str, &str)]| -> Vec<_> {
        spectra(
            &[MS1, MS2],
            lc::xsd("DataDependentScanParamType"),
            method(params),
        )
        .iter()
        .map(|s| {
            let end = |a| value(s, a).map(|v| v.parse::<f64>().unwrap());
            end("MS:1000501").zip(end("MS:1000500"))
        })
        .collect()
    };
    let (ms, msms) = (
        [("MS Min Range (m/z)", "100"), ("MS Max Range (m/z)", "900")],
        [
            ("MS/MS Min Range (m/z)", "50"),
            ("MS/MS Max Range (m/z)", "700"),
        ],
    );
    let both = [ms, msms].concat();
    assert_eq!(windows(&both), [Some((100.0, 900.0)), Some((50.0, 700.0))]);
    let only = [("Min Range (m/z)", "100"), ("Max Range (m/z)", "900")];
    assert_eq!(windows(&only), [Some((100.0, 900.0)), None]);
    // two segments with ranges of their own: which one a scan had is not known
    let two = [
        ms,
        [("MS Min Range (m/z)", "100"), ("MS Max Range (m/z)", "800")],
    ]
    .concat();
    assert_eq!(windows(&two), [None, None]);
    // a range the points are not in is not the one of the scan
    let other = [("Min Range (m/z)", "200"), ("Max Range (m/z)", "900")];
    assert_eq!(windows(&other), [None, None]);
    assert_eq!(windows(&[]), [None, None]);
}

#[test]
fn a_qqq_scan_has_the_measured_range_of_its_record() {
    // the two unused fields of the layout renamed as a triple quadrupole has them
    let xsd = |lo: &str, hi: &str| {
        String::from_utf8(lc::xsd("DataDependentScanParamType"))
            .unwrap()
            .replace("AbundanceLimit", lo)
            .replace("Threshold", hi)
            .into_bytes()
    };
    // the record of `lc` holds 0 there: no range
    let v = spectra(
        &[MS1],
        xsd("MeasuredMassRangeMin", "MeasuredMassRangeMax"),
        vec![],
    );
    assert_eq!(value(&v[0], "MS:1000501"), None);
    // `MzOfInterest` and `BasePeakMZ` have numbers: read as the range they give the window
    let named = String::from_utf8(lc::xsd("DataDependentScanParamType"))
        .unwrap()
        .replace("BasePeakMZ", "MeasuredMassRangeMin")
        .replace("MzOfInterest", "MeasuredMassRangeMax")
        .into_bytes();
    let v = spectra(&[Scan { ion: 650.0, ..MS1 }], named, vec![]);
    assert_eq!(value(&v[0], "MS:1000501"), Some("100"));
    assert_eq!(value(&v[0], "MS:1000500"), Some("650"));
}

#[test]
fn a_triple_quadrupole_is_named_by_its_tune_file_when_devices_has_the_driver_model() {
    let device = |model: &str| {
        let x = format!("<Devices><Device><Name>TandemQuadrupole</Name><ModelNumber>{model}</ModelNumber></Device></Devices>");
        member("Devices.xml", x.into_bytes())
    };
    let tune = |model: &str| {
        let x = format!("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?><QQQTuneFile><msModel>{model}</msModel></QQQTuneFile>");
        member("atunes.TUNE.XML", x.into_bytes())
    };
    let named = |more: Vec<Member>| {
        let text = document(&[MS1], lc::xsd("DataDependentScanParamType"), more);
        let name = text
            .split_once("name=\"instrument model\" value=\"")
            .unwrap()
            .1;
        name.split('"').next().unwrap().to_string()
    };
    let g6410 = "Agilent G6410A TandemQuadrupole";
    assert_eq!(
        named(vec![device("G6410A"), tune("G6495B")]),
        "Agilent G6495B TandemQuadrupole"
    );
    assert_eq!(named(vec![device("G6410A")]), g6410);
    assert_eq!(named(vec![device("G6410A"), tune("")]), g6410);
    // a model that Devices.xml names itself is not changed
    assert_eq!(
        named(vec![device("G6495D"), tune("G6470A")]),
        "Agilent G6495D TandemQuadrupole"
    );
}
