//! `api/qaqc` in Rust gives the JSON of Python (`tools/qaqc_reference.py`): same keys, numbers within 1e-9 (relative), the user's error
//! with the same key, a request Python must word itself declined. Without python3 and numpy the test is skipped (`MZLAB_GOLDEN_STRICT=1` fails instead).

#![allow(clippy::disallowed_methods)] // tests compare against the standard sorts

#[path = "shared/json_same.rs"]
mod json_same;

use json_same::same_in;
use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::idxread::Index;
use mzlab_core::qaqc::{peak_near, plan, Row};
use mzlab_core::routes::{Query, Routes};
use serde_json::Value;

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// What the reference prints (the files of the session) when it answers with `lines` (none = the whole window); `None` without python3 and numpy.
fn reference(out: &Path, lines: Option<&Path>) -> Option<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match Command::new("python3")
        .current_dir(&root)
        .arg("tools/qaqc_reference.py")
        .arg(out)
        .args(lines)
        .output()
    {
        Ok(o) if o.status.success() => Some(String::from_utf8(o.stdout).unwrap()),
        other => {
            assert!(
                std::env::var("MZLAB_GOLDEN_STRICT").is_err(),
                "the reference did not run: {other:?}"
            );
            eprintln!("python3/numpy not available: test skipped");
            None
        }
    }
}

/// The limits and the baseline of each row, as the reference reads them; empty for a file without the ion or measured over the whole window.
fn lines_of(answer: &Value) -> String {
    let of = |r: &Value| match r["limits"].as_str() {
        Some("peak") => r["line"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(","),
        _ => String::new(),
    };
    answer["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(of)
        .collect::<Vec<_>>()
        .join(";")
}

/// The limits of the peaks are the engine's (their tests are those of `peakq_auto` and `peakq_lrauto`): the reference gets them and measures the area, the
/// height, the time, the m/z and the whole series on its own.
#[test]
fn qaqc_matches_python() {
    let out = std::env::temp_dir().join(format!("mzlab-qaqc-{}", std::process::id()));
    let Some(listing) = reference(&out, None) else {
        return;
    };
    let mut routes: Vec<Routes<std::fs::File>> = listing
        .lines()
        .filter(|l| !l.is_empty())
        .map(|f| {
            let p = out.join(format!(
                "{}.mzidx",
                PathBuf::from(f).file_stem().unwrap().to_string_lossy()
            ));
            Routes::new(
                Index::open(
                    std::fs::File::open(&p).unwrap(),
                    std::fs::metadata(&p).unwrap().len(),
                )
                .unwrap(),
            )
        })
        .collect();
    let read = || -> Vec<Value> {
        serde_json::from_slice(&std::fs::read(out.join("qaqc.json")).unwrap()).unwrap()
    };
    let answers: Vec<(String, Option<Result<Value, Value>>)> = read()
        .iter()
        .map(|r| {
            let qs = r["query"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| format!("{k}={}", enc(v.as_str().unwrap())))
                .collect::<Vec<_>>()
                .join("&");
            let json = |s: String| serde_json::from_str::<Value>(&s).unwrap();
            let answer = plan(&Query::parse(&qs)).map(|p| match p {
                Err(e) => Err(json(e)),
                Ok(p) => {
                    let measured: Vec<_> =
                        p.ks.iter()
                            .map(|&k| p.measure(k, &mut routes[k as usize]).unwrap().unwrap())
                            .collect();
                    Ok(json(p.finish(&measured)))
                }
            });
            (qs, answer)
        })
        .collect();
    let lines: Vec<Option<String>> = answers
        .iter()
        .map(|(_, a)| a.as_ref().and_then(|a| a.as_ref().ok()).map(lines_of))
        .collect();
    let file = out.join("lines.json");
    std::fs::write(&file, serde_json::to_vec(&lines).unwrap()).unwrap();
    if reference(&out, Some(&file)).is_none() {
        return;
    }
    let (mut compared, mut declined, mut failed) = (0, 0, 0);
    for ((qs, answer), r) in answers.iter().zip(read()) {
        let status = r["status"].as_u64().unwrap();
        match answer {
            None => {
                assert!(status != 200, "{qs}: declined, but Python answers it");
                declined += 1;
            }
            Some(Err(e)) => {
                assert_eq!(status, 400, "{qs}");
                same_in("", e, &r["body"], qs);
                failed += 1;
            }
            Some(Ok(j)) => {
                assert_eq!(status, 200, "{qs}: Rust answers, Python fails");
                same_in("", j, &r["body"], qs);
                compared += 1;
            }
        }
    }
    assert!(
        compared >= 290 && declined >= 4 && failed >= 2,
        "{compared} answers, {declined} declined, {failed} errors"
    );
    let (own, whole) = answers
        .iter()
        .filter_map(|(_, a)| a.as_ref()?.as_ref().ok())
        .flat_map(|v| v["rows"].as_array().unwrap())
        .fold((0, 0), |n, r| match r["limits"].as_str() {
            Some("peak") => (n.0 + 1, n.1),
            Some(_) => (n.0, n.1 + 1),
            None => n,
        });
    assert!(
        own >= 50 && whole >= 50,
        "{own} rows between the limits of a peak, {whole} over the whole window"
    );
    let _ = std::fs::remove_dir_all(&out);
}

/// A Gaussian of `height` counts at `apex` min, `sigma` min wide.
fn gauss(t: f64, apex: f64, sigma: f64, height: f64) -> f64 {
    height * (-0.5 * ((t - apex) / sigma).powi(2)).exp()
}

/// A trace of 1500 scans in 15 min: a background of 200 counts with a ripple, and the peaks given.
fn trace(peaks: &[(f64, f64, f64)]) -> (Vec<f64>, Vec<f64>) {
    let rt: Vec<f64> = (0..1500).map(|i| i as f64 * 0.01).collect();
    let y = rt
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            200.0
                + 8.0 * ((i * 7919) % 13) as f64 / 13.0
                + peaks.iter().map(|p| gauss(t, p.0, p.1, p.2)).sum::<f64>()
        })
        .collect();
    (rt, y)
}

#[test]
fn the_area_is_that_of_the_peak_whatever_the_window_holds_and_wherever_it_ends() {
    // a standard at 7 min; a smaller peak in its window, and a taller one that the end of a later window falls on
    let (rt, y) = trace(&[(7.0, 0.04, 2e4), (7.3, 0.04, 9e3), (7.62, 0.04, 8e4)]);
    let want = 2e4 * 0.04 * 60.0 * (2.0 * std::f64::consts::PI).sqrt();
    for hr in [true, false] {
        let area = |expected: f64| {
            let p = peak_near(&rt, &y, expected, 0.5, hr).unwrap();
            assert!(
                p.own_limits && (p.apex - 7.0).abs() < 0.011,
                "hr {hr}, {expected}: apex {}",
                p.apex
            );
            p.area
        };
        let at = area(7.0);
        assert!(
            (at / want - 1.0).abs() < 0.03,
            "hr {hr}: {at} against {want}"
        );
        for expected in [6.85, 6.95, 7.05] {
            assert_eq!(area(expected), at, "hr {hr}: the window of {expected} min");
        }
    }
}

#[test]
fn a_small_peak_is_found_beside_a_giant_and_a_window_without_a_peak_says_so() {
    // 0.2 % of the tallest peak of the run: under the prominence the chromatogram asks for
    let (rt, y) = trace(&[(4.0, 0.04, 1e4), (9.0, 0.05, 5e6)]);
    let p = peak_near(&rt, &y, 4.1, 0.5, true).unwrap();
    assert!(
        p.own_limits && (p.apex - 4.0).abs() < 0.011 && p.line[2] < 4.5,
        "{} {:?}",
        p.apex,
        p.line
    );
    let flat = peak_near(&rt, &y, 12.0, 0.5, true).unwrap();
    assert!(
        !flat.own_limits && flat.area < p.area / 20.0,
        "{}",
        flat.area
    );
    assert!(
        (flat.line[0] - 11.5).abs() < 0.011 && (flat.line[2] - 12.5).abs() < 0.011,
        "{:?}",
        flat.line
    );
    assert!(
        peak_near(&rt, &y, 20.0, 0.5, true).is_none(),
        "no scan in the window"
    );
}

#[test]
fn a_file_without_the_ion_has_no_ratio_when_the_blank_has_none_either() {
    let query = Query::parse("k=0,1,2&roles=blank,sample,sample&mz=300.1&rt=5&ratio=1");
    let peak = Row {
        k: 1,
        rt: 5.0,
        area: 2e4,
        height: 1e3,
        mz_obs: None,
        dppm: None,
        line: [4.9, 0.0, 5.1, 0.0],
        own_limits: true,
        pol: None,
    };
    let answer = plan(&query)
        .unwrap()
        .unwrap()
        .finish(&[None, Some(peak), None]);
    let rows = serde_json::from_str::<Value>(&answer).unwrap()["ratio"]["rows"].clone();
    assert_eq!(rows[1]["absent_in_blank"], true);
    assert_eq!(rows[2], Value::Null, "0 over 0 is no ratio");
}

#[test]
fn a_file_without_a_peak_moves_neither_the_rt_drift_nor_the_mass_accuracy() {
    let row = |k: u32, rt: f64, dppm: f64, own_limits: bool| {
        Some(Row {
            k,
            rt,
            area: 2e4,
            height: 1e3,
            mz_obs: Some(300.1),
            dppm: Some(dppm),
            line: [4.5, 0.0, 5.5, 0.0],
            own_limits,
            pol: None,
        })
    };
    let answer = |roles: &str, rows: &[Option<Row>]| {
        let ks = (0..rows.len())
            .map(|k| k.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let query = format!("k={ks}&roles={roles}&mz=300.1&rt=5&tol=5&unit=ppm");
        serde_json::from_str::<Value>(&plan(&Query::parse(&query)).unwrap().unwrap().finish(rows))
            .unwrap()
    };
    // the highest noise of a clean blank is 0.4 min away
    let v = answer(
        "blank,sample,sample,sample",
        &[
            row(0, 5.4, 4.8, false),
            row(1, 5.0, 1.0, true),
            row(2, 5.01, -0.5, true),
            row(3, 5.02, 1.0, true),
        ],
    );
    assert!(
        (v["rt_drift_per_file"].as_f64().unwrap() - 0.01).abs() < 1e-9,
        "{v}"
    );
    assert_eq!(
        (
            v["mass_accuracy"]["n"].as_u64(),
            v["mass_accuracy"]["max_abs"].as_f64()
        ),
        (Some(3), Some(1.0)),
        "{v}"
    );
    assert_eq!(v["rows"][0]["limits"], "window", "the row stays: {v}");
    // a blank with the standard in it counts; two peaks are too few for a drift
    let v = answer(
        "blank,sample,sample",
        &[
            row(0, 5.0, 1.0, true),
            row(1, 5.0, 1.0, true),
            row(2, 5.4, 4.8, false),
        ],
    );
    assert_eq!(
        (
            v["rt_drift_per_file"].as_f64(),
            v["mass_accuracy"]["n"].as_u64()
        ),
        (None, Some(2)),
        "{v}"
    );
    let v = answer("sample", &[row(0, 5.4, 4.8, false)]);
    assert_eq!(v["mass_accuracy"], Value::Null, "{v}");
}
