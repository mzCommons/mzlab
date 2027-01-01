//! `peak alkanes` and `--alkanes` on a synthetic GC-EI run: the series is found, the table and the library search take its indices.

use mzlab_core::json::{parse, Value};
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_lib::build::{build_in_memory, BuildOpts};
use mzlab_lib::spec::{Meta, Spectrum};

use crate::extract::tests::{dir, run};

/// C8 to C14, one peak each minute from 2.0: invented EI spectra with the molecular ion.
fn alkane_run(tag: &str) -> (std::path::PathBuf, String) {
    let d = dir(tag);
    let scans = 800;
    let mut w = MzmlWriter::new(Vec::new(), &Header::default()).unwrap();
    w.open_spectra(scans).unwrap();
    for k in 0..scans {
        let rt = 1.0 + 0.01 * k as f64;
        let n = (rt.round() - 2.0).max(0.0).min(6.0);
        let centre = 2.0 + n;
        let h = 100_000.0 * (-((rt - centre) / 0.02).powi(2)).exp() + 10.0;
        let m = 14.01565 * (8.0 + n) + 2.01565;
        let ions = [
            (41.0, 0.3),
            (43.0, 0.9),
            (55.0, 0.2),
            (57.0, 1.0),
            (71.0, 0.6),
            (85.0, 0.4),
            (99.0, 0.1),
            (m, 0.02),
        ];
        let s = mzlab_core::mzml::Spectrum {
            index: k,
            id: format!("scan={}", k + 1),
            level: 1,
            rt,
            polarity: 1,
            profile: false,
            filter: "EI Scan".into(),
            mz: ions.iter().map(|p| p.0).collect(),
            intensity: ions.iter().map(|p| (p.1 * h) as f32).collect(),
            ..Default::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    let bytes = w.finish().unwrap();
    let file = d.join("alkanes.mzML");
    std::fs::write(&file, bytes).unwrap();
    let text = file.to_string_lossy().into_owned();
    (d, text)
}

fn carbons(v: &Value) -> Vec<u32> {
    v.get("members")
        .unwrap()
        .arr()
        .iter()
        .map(|m| m.get("carbons").and_then(Value::f64).unwrap() as u32)
        .collect()
}

#[test]
fn the_series_of_a_run_is_found_and_renumbered_on_request() {
    let (d, file) = alkane_run("alkanes-find");
    let o = run(&["peak", "alkanes", &file]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    assert_eq!(v.get("schema").and_then(Value::str), Some("ri-ladder/1"));
    assert_eq!(carbons(&v), (8..=14).collect::<Vec<_>>());
    let out = d.join("l.json").to_string_lossy().into_owned();
    let o = run(&["peak", "alkanes", &file, "--first", "9", "--out", &out]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let v = parse(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(carbons(&v), (9..=15).collect::<Vec<_>>());
    // Kovats needs the dead time
    let o = run(&["peak", "alkanes", &file, "--method", "log"]);
    assert_ne!(o.code, 0);
    assert!(o.stderr.contains("err.ri.t0"), "{}", o.stderr);
    let o = run(&["peak", "alkanes", &file, "--method", "log", "--t0", "0.5"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    for bad in [["--first", "0"], ["--method", "x"]] {
        assert_eq!(run(&["peak", "alkanes", &file, bad[0], bad[1]]).code, 2);
    }
}

#[test]
fn the_integrations_table_gains_the_index() {
    let (d, file) = alkane_run("alkanes-table");
    let traces = d.join("t.json");
    let rt: Vec<f64> = (0..800).map(|k| 1.0 + 0.01 * k as f64).collect();
    let y: Vec<f64> = rt
        .iter()
        .map(|t| 5000.0 * (-((t - 4.5) / 0.03).powi(2)).exp() + 1.0)
        .collect();
    std::fs::write(
        &traces,
        format!(r#"[{{"name":"s","transitions":[{{"rt":{rt:?},"y":{y:?}}}]}}]"#),
    )
    .unwrap();
    let windows = d.join("w.json");
    std::fs::write(
        &windows,
        r#"[{"file":0,"tr":0,"a":4.4,"b":4.6},{"file":0,"tr":0,"a":1.1,"b":1.3}]"#,
    )
    .unwrap();
    let (t, w) = (
        traces.to_string_lossy().into_owned(),
        windows.to_string_lossy().into_owned(),
    );
    let o = run(&[
        "peak",
        "table",
        "--traces",
        &t,
        "--windows",
        &w,
        "--alkanes",
        &file,
    ]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let csv = String::from_utf8(o.stdout).unwrap();
    let mut lines = csv.lines();
    assert!(lines.next().unwrap().ends_with(",ri"));
    // rows by time: before the series there is no index, then half way between C10 (4 min) and C11 (5 min)
    assert!(lines.next().unwrap().ends_with(','), "{csv}");
    assert!(lines.next().unwrap().ends_with(",1050"), "{csv}");
    assert!(o.stderr.contains("C8 to C14"), "{}", o.stderr);
    let o = run(&[
        "peak",
        "table",
        "--traces",
        &t,
        "--auto",
        "--alkanes",
        &file,
    ]);
    assert_eq!(o.code, 2, "{}", o.stderr);
}

#[test]
fn the_library_search_takes_the_index_of_the_scan() {
    let (d, file) = alkane_run("alkanes-match");
    let record = Spectrum {
        prec: 0.0,
        pol: 0,
        mz: vec![43.0, 57.0, 71.0, 85.0],
        it: vec![900.0, 1000.0, 600.0, 400.0],
        meta: Meta {
            name: "Invented".into(),
            accession: "ACC-1".into(),
            ..Meta::default()
        },
        rt: None,
        ri: Some(1200.0),
        ei: true,
        isolation: None,
    };
    let lib = d.join("ei.mzlib");
    std::fs::write(
        &lib,
        build_in_memory(&[record], BuildOpts::default()).unwrap().0,
    )
    .unwrap();
    let lib = lib.to_string_lossy().into_owned();
    let go = |rt: &str| {
        run(&[
            "spectrum",
            "match",
            &file,
            "--rt",
            rt,
            "--ms-level",
            "1",
            "--lib",
            &lib,
            "--alkanes",
            &file,
        ])
    };
    // the C12 apex at 6 min: index 1200, the one of the record
    let o = go("6");
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stderr.contains("retention index 1200 of the scan"),
        "{}",
        o.stderr
    );
    let v = parse(&o.stdout).unwrap();
    assert_eq!(v.get("compounds").unwrap().arr().len(), 1);
    assert_eq!(v.get("query_ri").and_then(Value::f64), Some(1200.0));
    let o = go("8.5");
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(
        o.stderr.contains("outside the alkane series"),
        "{}",
        o.stderr
    );
    assert!(parse(&o.stdout).unwrap().get("query_ri").unwrap().is_null());
}
