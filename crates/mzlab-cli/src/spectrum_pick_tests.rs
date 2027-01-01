//! `--scan N` on files whose scans repeat their number (Waters functions) or their time (ion mobility frames): one scan, the one asked for.

use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};

use crate::extract::tests::{dir, run};

/// Invented scans `(id, level, rt, m/z)`, one peak each.
fn file(tag: &str, scans: &[(&str, u8, f64, f64)]) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(scans.len()).unwrap();
    for (i, &(id, level, rt, mz)) in scans.iter().enumerate() {
        w.spectrum(&Spectrum {
            index: i,
            id: id.into(),
            level,
            rt,
            polarity: 1,
            precursor: (level > 1).then_some(500.0),
            mz: vec![mz],
            intensity: vec![1000.0],
            // a reference function says so in its filter, as the Waters reader and msconvert write it
            filter: if id.starts_with("function=3 ") {
                "function 3 lock mass".into()
            } else {
                String::new()
            },
            ..Default::default()
        })
        .unwrap();
    }
    w.close_spectra().unwrap();
    let f = d.join("pick.mzML");
    std::fs::write(&f, w.finish().unwrap()).unwrap();
    (d, f.to_string_lossy().into_owned())
}

/// The m/z, the row the evidence names and the scans the answer is made of.
fn get(f: &str, more: &[&str]) -> (Vec<f64>, f64, f64, String) {
    let mut a = vec!["spectrum", "get", f];
    a.extend(more);
    let o = run(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    let ev = v.get("evidence").unwrap();
    let num = |m: &str, k: &str| {
        ev.get(m)
            .and_then(|x| x.get(k))
            .and_then(Value::f64)
            .unwrap()
    };
    let mz = (v.get("points").unwrap().arr().iter())
        .map(|p| p.arr()[0].f64().unwrap())
        .collect();
    (mz, num("scan", "scan_id"), num("answer", "scans"), o.stderr)
}

#[test]
fn a_scan_of_a_mobility_frame_is_read_alone() {
    for (tag, dec) in [("pick_frame", 0.0), ("pick_frame_hr", 0.12345)] {
        let (d, f) = file(
            tag,
            &[
                ("frame=1 scan=1", 1, 0.5, 200.0 + dec),
                ("frame=1 scan=2", 1, 0.5, 300.0 + dec),
                ("frame=1 scan=3", 1, 0.5, 400.0 + dec),
                ("frame=2 scan=4", 1, 1.0, 600.0 + dec),
            ],
        );
        let (mz, row, scans, note) = get(&f, &["--scan", "2"]);
        assert_eq!((row, scans), (1.0, 1.0), "{tag}");
        assert_eq!(mz.len(), 1, "{tag}: {mz:?}");
        assert!((mz[0] - 300.0 - dec).abs() < 1e-3, "{tag}: {mz:?}");
        assert_eq!(note, "", "{tag}");
        // a time still answers with the whole frame, and says so
        let (mz, _, scans, _) = get(&f, &["--rt", "0.5"]);
        assert_eq!((mz.len(), scans), (3, 3.0), "{tag}");
        // the scan alone keeps its peaks when a blank with nothing in common is taken off
        let (mz, ..) = get(&f, &["--scan", "2", "--minus", &f, "--minus-rt", "0.9,1.1"]);
        assert_eq!(mz.len(), 1, "{tag}: {mz:?}");
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn a_repeated_number_follows_the_level_and_is_logged() {
    let (d, f) = file(
        "pick_function",
        &[
            ("function=1 process=0 scan=1", 1, 0.1, 200.0),
            ("function=1 process=0 scan=2", 1, 0.3, 210.0),
            ("function=2 process=0 scan=1", 2, 0.2, 300.0),
            ("function=2 process=0 scan=2", 2, 0.4, 310.0),
        ],
    );
    let (mz, row, _, note) = get(&f, &["--scan", "2"]);
    assert_eq!((mz, row), (vec![210.0], 1.0));
    assert!(note.contains("(warn.scan.repeated)"), "{note}");
    let (mz, row, _, _) = get(&f, &["--scan", "2", "--ms-level", "2"]);
    assert_eq!((mz, row), (vec![310.0], 3.0));
    let o = run(&["spectrum", "header", &f, "--scan", "2", "--ms-level", "2"]);
    let sid = parse(&o.stdout).unwrap().get("sid").and_then(Value::f64);
    assert_eq!(sid, Some(3.0), "{}", o.stderr);
    let _ = std::fs::remove_dir_all(d);
}

/// The nearest MS2 scan of a precursor is compared, not the MS1 scan that carries the same number.
#[test]
fn a_comparison_reads_the_product_ion_scan_it_found() {
    let (d, f) = file(
        "pick_compare",
        &[
            ("function=1 process=0 scan=1", 1, 0.1, 200.0),
            ("function=2 process=0 scan=1", 2, 0.2, 300.0),
        ],
    );
    let a = [
        "spectrum",
        "compare",
        &f,
        "--a-rt",
        "0.2",
        "--b-rt",
        "0.2",
        "--a-precursor",
        "500",
        "--b-precursor",
        "500",
    ];
    let o = run(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(text.contains("300") && !text.contains("200"), "{text}");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_number_shared_with_a_lock_mass_scan_gives_the_scan_of_the_sample() {
    // the lock spray fires first, and function 3 has one number of its own
    let (d, f) = file(
        "pick_lock",
        &[
            ("function=3 process=0 scan=1", 1, 0.1, 556.0),
            ("function=1 process=0 scan=1", 1, 0.2, 200.0),
            ("function=3 process=0 scan=7", 1, 0.3, 557.0),
        ],
    );
    let (mz, row, scans, note) = get(&f, &["--scan", "1"]);
    assert_eq!((mz, row, scans), (vec![200.0], 1.0, 1.0), "{note}");
    let (mz, row, scans, _) = get(&f, &["--scan", "7"]);
    assert_eq!((mz, row, scans), (vec![557.0], 2.0, 1.0));
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_number_asked_alone_gives_the_sample_scan_before_the_lock_mass_one_at_any_level() {
    // a product ion run: the scans of the sample are MS2, the lock spray is MS1 and fires first
    let (d, f) = file(
        "pick_lock_ms2",
        &[
            ("function=3 process=0 scan=1", 1, 0.1, 556.0),
            ("function=1 process=0 scan=1", 2, 0.2, 200.0),
        ],
    );
    let (mz, row, scans, note) = get(&f, &["--scan", "1"]);
    assert_eq!((mz, row, scans), (vec![200.0], 1.0, 1.0), "{note}");
    // a level asked for still comes first
    let (mz, row, _, _) = get(&f, &["--scan", "1", "--ms-level", "1"]);
    assert_eq!((mz, row), (vec![556.0], 0.0));
    let _ = std::fs::remove_dir_all(d);
}
