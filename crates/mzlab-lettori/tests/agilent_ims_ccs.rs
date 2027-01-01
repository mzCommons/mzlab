#![cfg(feature = "agilent")]
//! The CCS calibration of a 6560 folder (`OverrideImsCal.xml`): it goes with the drift times to the mobilogram, the same in the site and in the CLI.
//! Without it, or with one that cannot be used, the drift times stay and there is no CCS. Synthetic folder, invented calibration.
mod common_ims;
use common_ims::*;
use mzlab_core::ccs::Curve;
use mzlab_core::idxread::Scan;
use mzlab_core::mobility_frames::{pack, Frames};
use mzlab_core::readers::{FileSet, Limits, Member, Reader};
use mzlab_core::source::{ReaderSource, Scansioni};

const CAL: &str = "<?xml version=\"1.0\"?><OverrideImsCalibration><FileVersion>1</FileVersion><SingleFieldCcsCalibration>\
<DriftGas mass=\"28.006148\">N2</DriftGas><TFix>-0.25</TFix><Beta>0.125</Beta></SingleFieldCcsCalibration></OverrideImsCalibration>";

fn with(cal: Option<&str>) -> Members {
    let mut m = folder(&frames(), 1);
    if let Some(c) = cal {
        m.push((
            "x.d/AcqData/OverrideImsCal.xml".into(),
            c.as_bytes().to_vec(),
        ));
    }
    m
}

fn open(m: &Members) -> Box<dyn Reader> {
    let member = |(name, b): &(String, Vec<u8>)| Member {
        name: name.clone(),
        dim: b.len() as u64,
        data: Box::new(b.clone()),
        sha1: None,
    };
    let members = m.iter().map(member).collect();
    mzlab_lettori::open(FileSet { members }, &Limits::desktop()).unwrap()
}

/// The curve of each frame, from the reader and from the block of bytes the site gets: they must be the same.
fn curves(m: &Members) -> Vec<Option<Curve>> {
    let (mut direct, mut packed) = (open(m), open(m));
    let n = direct.index(0).unwrap().len();
    let mut of_reader = ReaderSource {
        l: &mut *direct,
        c: 0,
    };
    let mut blocks = Frames(|k| pack(&mut *packed, 0, k).ok());
    let mut out = Vec::new();
    for k in 0..n {
        let row = Scan {
            k: Some(k),
            ..Scan::default()
        };
        let a = of_reader.mobility_points(&row).unwrap().unwrap();
        let b = blocks.mobility_points(&row).unwrap().unwrap();
        assert_eq!((&a.mob, a.unit, a.curve), (&b.mob, b.unit, b.curve), "{k}");
        out.push(a.curve);
    }
    out
}

/// What the run says it did not take from the folder.
fn not_decoded(m: &Members) -> String {
    open(m).method(0).unwrap()
}

#[test]
fn the_calibration_goes_with_the_drift_times() {
    let c = Curve {
        coefficient: 28.0134_f64.sqrt() / 0.125,
        exponent: 1.0,
        t0: 0.25,
    };
    let got = curves(&with(Some(CAL)));
    assert_eq!(got.len(), 4);
    assert!(got.iter().all(|g| *g == Some(c)), "{got:?}");
    assert!(!not_decoded(&with(Some(CAL))).contains("no CCS"));
}

#[test]
fn without_a_usable_calibration_the_drift_times_stay() {
    // no file, or a file that holds no single-field calibration: a run that was not calibrated, nothing to say
    let empty = "<OverrideImsCalibration><FileVersion>1</FileVersion></OverrideImsCalibration>";
    for cal in [None, Some(empty)] {
        assert_eq!(curves(&with(cal)), [None; 4]);
        assert!(!not_decoded(&with(cal)).contains("no CCS"));
    }
    let cut = &CAL[..CAL.len() - 40];
    let helium = CAL.replace("28.006148", "4.0026").replace(">N2<", ">He<");
    for (cal, why, key) in [
        (cut.to_string(), "the file is cut", "meta.damaged"),
        // a whole file in another gas is not damaged
        (helium, "the drift gas is not nitrogen", "meta.notDecoded"),
    ] {
        assert_eq!(curves(&with(Some(&cal))), [None; 4], "{why}");
        let told = not_decoded(&with(Some(&cal)));
        let note = format!("\"{key}\",\"place\":\"OverrideImsCal.xml: no CCS, {why}\"");
        assert!(told.contains(&note), "{told}");
    }
}
