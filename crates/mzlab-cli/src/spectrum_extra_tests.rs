//! `spectrum get --scan` carries the extra per-peak arrays of the scan (charge, signal-to-noise) as `evidence.extra_arrays`, and nothing for a scan without.
//! The document of `spectrum get` is also searched by `spectrum match` as the scan itself.

use super::compare_tests::mzml;
use super::match_tests::{library, IT, MZ};
use mzlab_core::json::parse;
use mzlab_core::mzml::{Extra, Spectrum};
use mzlab_core::mzmlwrite::{Header, MzmlWriter, SpectrumExtra};

use crate::extract::tests::{dir, run};

#[test]
fn the_extra_arrays_of_a_scan_are_in_its_evidence() {
    let d = dir("spec_extra");
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(2).unwrap();
    for k in 0..2 {
        let s = Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt: k as f64,
            polarity: 1,
            mz: vec![100.0, 200.0, 300.0],
            intensity: vec![10.0, 20.0, 30.0],
            ..Default::default()
        };
        let arrays = if k == 0 {
            vec![Extra {
                index: 0,
                cv: "MS:1000516".into(),
                name: "charge array".into(),
                values: vec![1.0, 2.0, 3.0],
            }]
        } else {
            vec![]
        };
        w.spectrum_with(
            &s,
            &SpectrumExtra {
                arrays,
                ..Default::default()
            },
        )
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("e.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    let f = f.to_string_lossy().into_owned();
    let get = |no: &str| {
        let o = run(&["spectrum", "get", &f, "--scan", no]);
        assert_eq!(o.code, 0, "{}", o.stderr);
        String::from_utf8(o.stdout).unwrap()
    };
    let with = get("1");
    let v = parse(with.trim().as_bytes()).unwrap();
    let e = v.get("evidence").unwrap().get("extra_arrays").unwrap();
    assert!(
        with.contains("\"extra_arrays\":[{\"cv\":\"MS:1000516\",\"name\":\"charge array\",\"values\":[1,2,3]}]"),
        "{with} {e:?}"
    );
    assert!(!get("2").contains("extra_arrays"));
    let _ = std::fs::remove_dir_all(d);
}

/// What `spectrum get` writes is searched like the scan itself, with its time and precursor; a JSON with no peak list is refused, not taken for an empty spectrum.
#[test]
fn the_document_of_spectrum_get_is_searched() {
    let peaks: Vec<(f64, f32)> = MZ.iter().zip(IT).map(|(m, i)| (*m, i as f32)).collect();
    let (d, file) = mzml("matchget", "q.mzML", &[(1.0, 200.0, 25.0, peaks)]);
    library(&d, "alpha.mzlib", "Alpha", "AAAAAAAAAAAAAA-AAAAAAAAAA-N");
    let a = d.join("alpha.mzlib").to_string_lossy().into_owned();
    let doc = d.join("got.json").to_string_lossy().into_owned();
    let got = run(&["spectrum", "get", &file, "--scan", "1", "--out", &doc]);
    assert_eq!(got.code, 0, "{}", got.stderr);
    let search = |f: &str| {
        run(&[
            "spectrum",
            "match",
            "--spectrum",
            f,
            "--lib",
            &a,
            "--set",
            "tol=0.5,tol_unit=da,frag_da=0.5",
        ])
    };
    let x = search(&doc);
    let y = run(&[
        "spectrum",
        "match",
        &file,
        "--rt",
        "1",
        "--lib",
        &a,
        "--set",
        "tol=0.5,tol_unit=da,frag_da=0.5",
    ]);
    assert_eq!((x.code, y.code), (0, 0), "{} {}", x.stderr, y.stderr);
    let part = |o: &crate::Outcome, k: &str| {
        let v = parse(&o.stdout).unwrap();
        format!("{:?}", v.get(k).unwrap())
    };
    assert_eq!(part(&x, "compounds"), part(&y, "compounds"));
    assert!(x.stderr.contains("1 compounds"), "{}", x.stderr);
    let table = d.join("table.json").to_string_lossy().into_owned();
    std::fs::write(&table, "{\"features\":[]}").unwrap();
    let bad = search(&table);
    assert_eq!(bad.code, 2, "{}", bad.stderr);
    assert!(bad.stderr.contains("not a mass spectrum"), "{}", bad.stderr);
}
