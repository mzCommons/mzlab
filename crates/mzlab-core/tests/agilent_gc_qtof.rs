//! A synthetic run of a GC Q-TOF (invented numbers, no lab data): centroids as flight times with `f64` intensities (16 bytes per point) and the default
//! calibration only. The device is a `QuadrupoleTimeOfFlight`: a time-of-flight, not a quadrupole.
#![allow(clippy::unwrap_used)]

mod agilent_synth;

use agilent_synth::lc;
use mzlab_core::readers::{self, FileSet, Limits, Member};

const CAL: &[u8] = b"<DefaultMassCal><DefaultCalibration DefaultCalibrationID=\"1\"><Step StepNumber=\"1\"><CalibrationFormula>Traditional</CalibrationFormula><Value Number=\"1\">0.01</Value><Value Number=\"2\">0</Value></Step></DefaultCalibration></DefaultMassCal>";
const DEVICE: &[u8] = b"<Devices><Version>1</Version><Device DeviceID=\"1\"><Name>QuadrupoleTimeOfFlight</Name><ModelNumber>G7200A</ModelNumber><Type>6</Type></Device></Devices>";

fn folder() -> FileSet {
    let mut r = lc::record(1, 1, 2, 0, 32, 2, 32);
    r[52..56].copy_from_slice(&1i32.to_le_bytes());
    r[124..132].copy_from_slice(&0i64.to_le_bytes());
    let peak: Vec<u8> = [1000.0f64, 2000.0, 50.25, 80.5]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let m = |n: &str, b: Vec<u8>| Member {
        name: format!("x.D/AcqData/{n}"),
        dim: b.len() as u64,
        data: Box::new(b),
        sha1: None,
    };
    FileSet {
        members: vec![
            m("MSScan.bin", lc::index(&[r])),
            m("MSPeak.bin", peak),
            m("MSScan.xsd", lc::xsd("DataDependentScanParamType")),
            m("DefaultMassCal.xml", CAL.to_vec()),
            m("Devices.xml", DEVICE.to_vec()),
        ],
    }
}

#[test]
fn the_points_have_intensities_of_eight_bytes() {
    let mut l = readers::open(folder(), &Limits::desktop()).unwrap();
    let s = l.scan(0, 0).unwrap();
    // (A·t)²
    for (got, want) in s.mz.iter().zip([100.0, 400.0]) {
        assert!((got - want).abs() < 1e-9, "{got}");
    }
    assert_eq!((s.mz.len(), &s.intensity[..]), (2, &[50.25f32, 80.5][..]));
}

#[test]
fn the_analyser_is_a_time_of_flight() {
    let mut l = readers::open(folder(), &Limits::desktop()).unwrap();
    let mut out = Vec::new();
    mzlab_core::readers_mzml::write(&mut *l, 0, &mut out, &mut |_, _| {}).unwrap();
    let x = String::from_utf8(out).unwrap();
    assert!(x.contains("accession=\"MS:1000084\""), "{x}");
    assert!(!x.contains("accession=\"MS:1000081\""), "{x}");
}
