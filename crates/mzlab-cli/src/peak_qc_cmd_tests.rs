//! `mzlab-cli peak qc` on an invented series (a blank without the ion, then a sample and two QC files with a known shift, area and error in ppm):
//! the bytes of the core on the page's index, the measures against the values put in, the roles taken from the names and the refused questions.

use mzlab_core::json::{parse, Value};
use mzlab_core::mzml::Spectrum;
use mzlab_core::mzmlwrite::{Header, MzmlWriter};
use mzlab_core::qaqc;
use mzlab_core::routes::Query;

use crate::execute;
use crate::extract::tests::page_routes;

const MZ: f64 = 301.2;

fn run(args: &[&str]) -> (u8, String, String) {
    let o = execute(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    (o.code, String::from_utf8(o.stdout).unwrap(), o.stderr)
}

/// A run of 200 scans with a peak of `height` at `apex` min, `ppm` away from `MZ` (no peak when `height` is 0).
fn mzml(path: &std::path::Path, apex: f64, height: f64, ppm: f64) {
    mzml_of(path, apex, height, ppm, &Header::default());
}

fn mzml_of(path: &std::path::Path, apex: f64, height: f64, ppm: f64, header: &Header) {
    let mut w = MzmlWriter::new(Vec::new(), header).unwrap();
    w.open_spectra(200).unwrap();
    for i in 0..200 {
        let rt = 4.0 + i as f64 * 0.01;
        let y = height * (-0.5 * ((rt - apex) / 0.05).powi(2)).exp();
        let (mut mz, mut intensity) = (vec![250.0], vec![10.0]);
        if y > 0.0 {
            mz.push(MZ * (1.0 + ppm * 1e-6));
            intensity.push(y as f32);
        }
        let s = Spectrum {
            index: i,
            id: format!("scan={}", i + 1),
            level: 1,
            rt,
            polarity: 1,
            mz,
            intensity,
            ..Spectrum::default()
        };
        w.spectrum(&s).unwrap();
    }
    w.close_spectra().unwrap();
    std::fs::write(path, w.finish().unwrap()).unwrap();
}

/// The files of the series, in order.
fn series(d: &std::path::Path) -> Vec<String> {
    [
        ("blank_1", 5.0, 0.0, 0.0),
        ("run_1", 5.0, 1000.0, 1.0),
        ("QC_1", 5.05, 1100.0, 2.0),
        ("QC_2", 5.1, 900.0, 3.0),
    ]
    .iter()
    .map(|(name, apex, height, ppm)| {
        let f = d.join(format!("{name}.mzML"));
        mzml(&f, *apex, *height, *ppm);
        f.display().to_string()
    })
    .collect()
}

fn ask<'a>(files: &'a [String], more: &[&'a str]) -> (u8, String, String) {
    let mut a = vec!["peak", "qc"];
    a.extend(files.iter().map(String::as_str));
    a.extend(["--mz", "301.2", "--rt", "5"]);
    a.extend(more);
    run(&a)
}

#[test]
fn the_measures_are_the_bytes_of_the_core_on_the_index_of_the_page() {
    let d = tempfile::tempdir().unwrap();
    let files = series(d.path());
    for (flags, query) in [
        ("--ppm 10 --ratio", "tol=10&unit=ppm&win=0.5&thr=3&ratio=1"),
        ("--da 0.3 --win 0.4", "tol=0.3&unit=da&win=0.4"),
    ] {
        let q = format!("k=0,1,2,3&roles=blank,sample,qc,qc&mz=301.2&rt=5&level=1&{query}");
        let plan = qaqc::plan(&Query::parse(&q)).unwrap().unwrap();
        let rows: Vec<_> = files
            .iter()
            .enumerate()
            .map(|(k, f)| {
                plan.measure(k as u32, &mut page_routes(f))
                    .unwrap()
                    .unwrap()
            })
            .collect();
        let (code, out, err) = ask(&files, &flags.split(' ').collect::<Vec<_>>());
        assert_eq!((code, err.as_str()), (0, ""));
        let page = plan.finish(&rows);
        assert!(out.trim_end().ends_with(&page[1..]), "{out}\n{page}");
        assert!(
            out.starts_with("{\"schema\":\"qaqc/1\",\"files\":["),
            "{out}"
        );
    }
}

#[test]
fn the_series_gives_back_the_shift_the_error_and_the_ratio_put_in_and_the_roles_of_the_names() {
    let d = tempfile::tempdir().unwrap();
    let files = series(d.path());
    let (code, out, err) = ask(&files, &["--ppm", "10", "--ratio"]);
    assert_eq!(code, 0, "{err}");
    let v = parse(out.as_bytes()).unwrap();
    let roles: Vec<&str> = v
        .get("files")
        .unwrap()
        .arr()
        .iter()
        .map(|f| f.get("role").and_then(Value::str).unwrap())
        .collect();
    assert_eq!(roles, ["blank", "sample", "qc", "qc"]);
    let num = |k: &str| v.get(k).and_then(Value::f64).unwrap();
    assert!((num("rt_drift_per_file") - 0.05).abs() < 0.006, "{out}");
    assert!((num("cv_area_qc") - 14.14).abs() < 0.3, "{out}");
    let accuracy = v.get("mass_accuracy").unwrap();
    assert!((accuracy.get("mean").and_then(Value::f64).unwrap() - 2.0).abs() < 0.05);
    let rows = v.get("rows").unwrap().arr();
    assert!(
        matches!(rows[0], Value::Null),
        "the blank has no ion: {out}"
    );
    let ratio = v.get("ratio").unwrap().get("rows").unwrap().arr();
    assert!(matches!(
        ratio[1].get("absent_in_blank"),
        Some(Value::Bool(true))
    ));

    let (_, out, _) = ask(&files, &["--roles", "blank,standard,dark,sample"]);
    assert!(
        out.contains("QC_1.mzML\",\"sample\":null,\"sample_name\":null,\"role\":\"dark\""),
        "{out}"
    );
}

#[test]
fn the_area_is_the_one_the_chromatogram_gives_for_the_same_peak() {
    let d = tempfile::tempdir().unwrap();
    let files = series(d.path());
    let csv = d.path().join("trace.csv").display().to_string();
    for (window, peaks) in [
        (["--ppm", "10"], ["auto", "--set", "click=1"]),
        (["--da", "0.3"], ["auto-lr", "--set", "sn=5"]),
    ] {
        let mut xic = vec![
            "trace",
            "xic",
            &files[1],
            "--mz",
            "301.2",
            "--ms-level",
            "1",
        ];
        xic.extend(window.iter().chain(&["--format", "csv", "--out", &csv]));
        assert_eq!(run(&xic).0, 0);
        let mut ask_peaks = vec!["peak", peaks[0], csv.as_str()];
        ask_peaks.extend(&peaks[1..]);
        let (code, out, err) = run(&ask_peaks);
        assert_eq!(code, 0, "{err}");
        let v = parse(out.as_bytes()).unwrap();
        let there = v.get("peaks").unwrap().arr();
        assert_eq!(there.len(), 1, "{out}");
        let want = there[0].get("area").and_then(Value::f64).unwrap();
        let (_, out, _) = ask(&files, &window);
        let answer = parse(out.as_bytes()).unwrap();
        let row = &answer.get("rows").unwrap().arr()[1];
        let got = row.get("area").and_then(Value::f64).unwrap();
        assert!((got / want - 1.0).abs() < 1e-9, "{window:?}: {got}, {want}");
        assert_eq!(row.get("limits").and_then(Value::str), Some("peak"));
        // 1000 counts, sigma 0.05 min
        assert!((got / 7519.9 - 1.0).abs() < 0.02, "{got}");
    }
}

#[test]
fn a_question_that_cannot_be_read_is_a_usage_error_before_any_file_is_opened() {
    let absent = ["absent.mzML".to_string()];
    for (flags, word) in [
        ("--ppm 5 --da 0.3", "exclude"),
        ("--ppm 0", "above 0"),
        ("--thr 10", "--ratio"),
        ("--ms-level 0", "--ms-level"),
    ] {
        let (code, _, err) = ask(&absent, &flags.split(' ').collect::<Vec<_>>());
        assert!(code == 2 && err.contains(word), "{flags}: {code} {err}");
    }
    assert_eq!(run(&["peak", "qc", "absent.mzML", "--rt", "5"]).0, 2);
    assert_eq!(run(&["peak", "qc", "absent.mzML", "--mz", "5"]).0, 2);
    assert_eq!(ask(&absent, &[]).0, 4);
    let d = tempfile::tempdir().unwrap();
    let files = series(d.path());
    for roles in ["blank,sample", "blank,sample,qc,other"] {
        assert_eq!(ask(&files, &["--roles", roles]).0, 2, "{roles}");
    }
    assert_eq!(
        ask(&files, &["--sample", "1"]).0,
        2,
        "an mzML has no samples"
    );
}

/// Without --ppm and --da the analyzer of the scans gives the window, and stderr says which one.
#[test]
fn the_analyzer_gives_the_window_when_none_is_named() {
    let d = tempfile::tempdir().unwrap();
    for (name, accession, ppm, same_as, said) in [
        (
            "orbitrap",
            "MS:1000484",
            1.0,
            ["--ppm", "5"],
            "window 5 ppm",
        ),
        (
            "quadrupole",
            "MS:1000081",
            900.0,
            ["--da", "0.5"],
            "window 0.5 Da",
        ),
    ] {
        let part = |kind: &str, acc: &str, name: &str| (kind.into(), acc.into(), name.into());
        let header = Header {
            components: vec![
                part("source", "MS:1000073", "electrospray ionization"),
                part("analyzer", accession, name),
                part("detector", "MS:1000253", "electron multiplier"),
            ],
            ..Header::default()
        };
        let f = d.path().join(format!("{name}.mzML"));
        mzml_of(&f, 5.0, 1000.0, ppm, &header);
        let files = [f.display().to_string()];
        let (code, out, err) = ask(&files, &[]);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains(said), "{name}: {err}");
        assert!(!out.contains("\"rows\":[null]"), "{name}: {out}");
        assert_eq!((0, out, String::new()), ask(&files, &same_as), "{name}");
    }
}
