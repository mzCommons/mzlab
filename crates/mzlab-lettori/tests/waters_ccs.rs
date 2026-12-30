#![cfg(feature = "waters")]
//! The CCS calibration of a Waters ion-mobility folder (`mob_cal.csv`): it goes with the drift times to the mobilogram, the same in the site and in the CLI.
//! Without it, or with one that cannot be used, the drift times stay and there is no CCS. Synthetic folder, invented curve.
mod common_waters;
use common_waters::*;
use mzlab_core::ccs::Curve;
use mzlab_core::idxread::Scan;
use mzlab_core::mobility_frames::{pack, Frames};
use mzlab_core::readers::{Limits, Reader};
use mzlab_core::source::{ReaderSource, Scansioni};

const CAL: &str = "* Coefficient: 300\r\n* Exponent: 0.5\r\n* RMS % CCS: 0.25\r\n* t0: 1\r\n* tc,OmegaC,m/z\r\n3,600,500.5\r\n8,900,900.25\r\n";

fn with(cal: &str) -> Vec<(String, Vec<u8>)> {
    let mut f = drift_folder(true, false);
    f.push(("mob_cal.csv".into(), cal.as_bytes().to_vec()));
    f
}

fn open(f: Vec<(String, Vec<u8>)>) -> Box<dyn Reader> {
    mzlab_lettori::open_bare(file_set(f), &Limits::sito()).unwrap_or_else(|e| panic!("{}", e.key))
}

/// The curve of each scan with drift times, from the reader and from the block of bytes the site gets: they must be the same.
fn curves(f: &[(String, Vec<u8>)]) -> Vec<Option<Curve>> {
    let (mut direct, mut packed) = (open(f.to_vec()), open(f.to_vec()));
    let n = direct.index(0).unwrap().len();
    let mut of_reader = ReaderSource {
        l: &mut *direct,
        c: 0,
    };
    let mut frames = Frames(|k| pack(&mut *packed, 0, k).ok());
    let mut out = Vec::new();
    for k in 0..n {
        let row = Scan {
            k: Some(k),
            ..Scan::default()
        };
        let a = of_reader.mobility_points(&row).unwrap();
        let b = frames.mobility_points(&row).unwrap();
        let (Some(a), Some(b)) = (&a, &b) else {
            assert!(a.is_none() && b.is_none(), "{k}");
            continue;
        };
        assert_eq!((&a.mob, a.unit, a.curve), (&b.mob, b.unit, b.curve), "{k}");
        out.push(a.curve);
    }
    out
}

fn method(f: Vec<(String, Vec<u8>)>) -> String {
    open(f).method(0).unwrap()
}

#[test]
fn the_calibration_goes_with_the_drift_times() {
    let c = Curve {
        coefficient: 300.0,
        exponent: 0.5,
        t0: 1.0,
    };
    assert_eq!(curves(&with(CAL)), [Some(c); 3]);
    assert!(!method(with(CAL)).contains("CCS calibration, "));
    let head = open(with(CAL)).scan_header(0, 0).unwrap();
    let cal = head.iter().find(|f| f.name == "CCS calibration").unwrap();
    assert_eq!(
        cal.valore,
        "coefficient 300, exponent 0.5, t0 1 ms, RMS 0.25 %"
    );
}

#[test]
fn without_a_usable_calibration_the_drift_times_stay() {
    // no file: a run that was not calibrated, nothing to say
    let none = drift_folder(true, false);
    assert_eq!(curves(&none), [None; 3]);
    assert!(!method(none).contains("CCS calibration"));
    let curve = CAL.replace("Coefficient: 300", "Coefficient: 3");
    for (cal, why) in [
        ("", "cut short"),
        (&CAL[..40], "cut short"),
        (&CAL.replace("* t0: 1\r\n", ""), "without t0"),
        (&curve, "not the one of its standards"),
    ] {
        assert_eq!(curves(&with(cal)), [None; 3], "{why}");
        let m = method(with(cal));
        assert!(m.contains("CCS calibration, "), "{why}: {m}");
        assert!(m.contains(why), "{why}: {m}");
    }
}

/// The bins of SONAR are positions of the quadrupole: no drift time, so no CCS.
#[test]
fn a_sonar_function_has_no_calibration() {
    let mut f = with(CAL);
    let i = f.iter().position(|x| x.0 == "_extern.inf").unwrap();
    f[i].1.extend(b"UseSONARMode\t\t\t\tTRUE\r\n");
    assert!(curves(&f).is_empty());
}
