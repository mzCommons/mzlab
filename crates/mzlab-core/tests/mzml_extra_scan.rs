//! Extra per-peak arrays (charge, signal-to-noise, named) reach the scan route and the source: `/api/scan` carries `extra` only for a scan that has them
//! (MZML-EXTRA-ARRAYS 3/3). Files built here.

#[path = "shared/mzml_text.rs"]
mod mzml_text;

use mzlab_core::routes::{Query, Routes};
use mzlab_core::source::Scansioni;
use mzml_text::{array, index_of, mzml, spectrum};

fn files() -> Vec<u8> {
    let charge = array("MS:1000516", "charge array", &[1.0, 2.0, 3.0]);
    let snr = array("MS:1000517", "signal to noise array", &[5.5, 6.5, 7.5]);
    mzml(&[
        spectrum(0, 1.0, "", &format!("{charge}{snr}")),
        spectrum(1, 2.0, "", ""),
    ])
}

#[test]
fn the_source_gives_the_extra_arrays_of_a_scan() {
    let bytes = files();
    let idx = index_of(&bytes);
    let mut src = bytes;
    let e = src.extra_arrays(&idx.scans[0]).unwrap();
    let got: Vec<_> = e
        .iter()
        .map(|x| (x.cv.as_str(), x.values.clone()))
        .collect();
    assert_eq!(
        got,
        vec![
            ("MS:1000516", vec![1.0, 2.0, 3.0]),
            ("MS:1000517", vec![5.5, 6.5, 7.5])
        ]
    );
    assert!(src.extra_arrays(&idx.scans[1]).unwrap().is_empty());
}

#[test]
fn the_scan_route_carries_extra_only_for_a_scan_that_has_them() {
    let mut src = files();
    let mut r = Routes::new(index_of(&src.clone()));
    let with = r
        .mzml_route("/api/scan", &Query::parse("sid=0"), &mut src)
        .unwrap()
        .unwrap();
    assert!(
        with.contains("\"extra\":[{\"cv\":\"MS:1000516\",\"name\":\"charge array\",\"values\":[1,2,3]},{\"cv\":\"MS:1000517\",\"name\":\"signal to noise array\",\"values\":[5.5,6.5,7.5]}]"),
        "{with}"
    );
    let without = r
        .mzml_route("/api/scan", &Query::parse("sid=1"), &mut src)
        .unwrap()
        .unwrap();
    assert!(!without.contains("extra"), "{without}");
}
