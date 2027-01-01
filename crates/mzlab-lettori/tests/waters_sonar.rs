#![cfg(feature = "waters")]
//! A SONAR function states the range its quadrupole positions cover, from `_sonar.inf` and the bins of `_funcNNN.ind`. Synthetic `folder_file`,
//! invented values.
mod common_waters;
use common_waters::*;
use mzlab_core::readers::Limits;

/// The userParams of the first scan and the "quadrupole range" of its header.
fn stated(calibration: Option<&str>) -> (Vec<(String, String)>, Option<String>) {
    let mut f = folder_file();
    let text = "Function Parameters - Function 1 - TOF PARENT FUNCTION\r\nUseSONARMode\t\tTRUE\r\n";
    f.push(("_extern.inf".into(), text.as_bytes().to_vec()));
    // the head of the .ind: version, then 50 bins
    let mut ind = vec![2, 1, 0, 0];
    ind.extend(50u32.to_le_bytes());
    f.push(("_func001.ind".into(), ind));
    if let Some(c) = calibration {
        f.push(("_sonar.inf".into(), c.as_bytes().to_vec()));
    }
    let mut l = mzlab_lettori::open_bare(file_set(f), &Limits::sito())
        .unwrap_or_else(|e| panic!("{}", e.key));
    let s = l.scan(0, 0).unwrap();
    let params = l.scan_extra(0, 0, &s).params;
    let header = l.scan_header(0, 0).unwrap();
    let range = header.iter().find(|x| x.name == "quadrupole range");
    (params, range.map(|x| x.valore.clone()))
}

#[test]
fn the_positions_of_the_quadrupole_give_the_range_of_each_spectrum() {
    let c = "[SONAR#1]\r\nCalibration=100,-10,0,10\r\nCalibration=300,90,100,110\r\n";
    let (params, range) = stated(Some(c));
    let bound = |side: &str, x: &str| {
        (
            format!("scanning quadrupole position {side} bound"),
            x.to_string(),
        )
    };
    for p in [bound("lower", "80.00000"), bound("upper", "218.00000")] {
        assert!(params.contains(&p), "{params:?}");
    }
    assert_eq!(
        range.as_deref(),
        Some("80.00-218.00, 50 positions, window 40.00")
    );
}

#[test]
fn without_its_calibration_no_range_is_stated() {
    for c in [None, Some("[SONAR#1]\r\nCalibration=100,-10,0,10\r\n")] {
        let (params, range) = stated(c);
        assert!(
            !params.iter().any(|p| p.0.contains("quadrupole")),
            "{params:?}"
        );
        assert_eq!(range, None);
    }
}
