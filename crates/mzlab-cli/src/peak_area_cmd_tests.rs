use super::run;
use mzlab_core::baseline::{peak_area_json, Baseline};

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// A Gaussian (apex 1e5 at 2 min, sigma 0.05 min) on a background of 2000 counts, one point every 0.01 min.
fn trace_file(name: &str) -> (Vec<f64>, Vec<f64>, String) {
    let rt: Vec<f64> = (0..400).map(|i| f64::from(i) * 0.01).collect();
    let y: Vec<f64> = rt
        .iter()
        .map(|t| 1.0e5 * (-((t - 2.0) / 0.05).powi(2) / 2.0).exp() + 2000.0)
        .collect();
    let f = std::env::temp_dir().join(format!("{}-{name}", std::process::id()));
    let body: Vec<String> = rt
        .iter()
        .zip(&y)
        .map(|(a, b)| format!("{a}\t{b}"))
        .collect();
    std::fs::write(&f, body.join("\n")).unwrap();
    (rt, y, f.to_str().unwrap().to_string())
}

#[test]
fn the_area_is_the_text_of_the_page() {
    let (rt, y, p) = trace_file("mzlab_peak_area_trace.tsv");
    let o = run(args(&[
        &p,
        "--from",
        "1.7",
        "--to",
        "2.3",
        "--baseline",
        "zero",
    ]));
    assert_eq!(o.code, 0);
    let want = peak_area_json(&rt, &y, 1.7, 2.3, Baseline::Zero).unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    // from zero the background is inside the area: about 1e5 sigma sqrt(2 pi) + 2000 x 0.6 min, in counts x s
    let v: serde_json::Value = serde_json::from_str(&want).unwrap();
    let area = v["area"].as_f64().unwrap();
    let expect = (1.0e5 * 0.05 * (2.0 * std::f64::consts::PI).sqrt() + 2000.0 * 0.6) * 60.0;
    assert!((area - expect).abs() < 1e-3 * expect, "{area} {expect}");
    // a level through the middle of the peak: signed, the part under it reported
    let o = run(args(&[
        &p,
        "--from",
        "1.7",
        "--to",
        "2.3",
        "--baseline",
        "line",
        "--set",
        "base_y0=52000",
    ]));
    let line = Baseline::Line {
        t0: 0.0,
        y0: 52000.0,
        t1: 0.0,
        y1: 52000.0,
    };
    assert_eq!(
        String::from_utf8(o.stdout).unwrap(),
        format!("{}\n", peak_area_json(&rt, &y, 1.7, 2.3, line).unwrap())
    );
    let v: serde_json::Value =
        serde_json::from_str(&peak_area_json(&rt, &y, 1.7, 2.3, line).unwrap()).unwrap();
    assert!(v["below"].as_f64().unwrap() > 0.0 && v["area"].as_f64().unwrap() < 0.0);
}

#[test]
fn no_baseline_named_is_from_zero() {
    let (_, _, p) = trace_file("mzlab_peak_area_zero.tsv");
    let plain = run(args(&[&p, "--from", "1.7", "--to", "2.3"]));
    let zero = run(args(&[
        &p,
        "--from",
        "1.7",
        "--to",
        "2.3",
        "--baseline",
        "zero",
    ]));
    assert_eq!((plain.code, &plain.stdout), (0, &zero.stdout));
    assert!(String::from_utf8(plain.stdout)
        .unwrap()
        .starts_with("{\"baseline\":\"zero\""));
}

#[test]
fn bad_numbers_and_unknown_modes_are_refused() {
    let (_, _, p) = trace_file("mzlab_peak_area_trace2.tsv");
    assert_eq!(
        run(args(&[
            &p,
            "--from",
            "1",
            "--to",
            "3",
            "--baseline",
            "bogus"
        ]))
        .code,
        2
    );
    assert_eq!(
        run(args(&[
            &p,
            "--from",
            "1",
            "--to",
            "3",
            "--baseline",
            "line"
        ]))
        .code,
        2
    );
    assert_eq!(
        run(args(&[
            &p,
            "--from",
            "1",
            "--to",
            "3",
            "--baseline",
            "line",
            "--set",
            "base_y0=x"
        ]))
        .code,
        2
    );
    assert_eq!(
        run(args(&[&p, "--from", "1", "--to", "3", "--set", "hr_sn=3"])).code,
        2
    );
    assert_eq!(run(args(&[&p, "--baseline", "zero"])).code, 2);
    assert_eq!(run(args(&["--help"])).code, 0);
}

#[test]
fn a_line_dragged_past_its_points_is_held_at_zero_in_the_same_bytes_as_the_page() {
    let (rt, y, p) = trace_file("mzlab_peak_area_trace4.tsv");
    // 3e4 at 1.9 min falling to 0 at 2.0: past 2.0 the line alone would be negative and the window runs to 3.0
    let line = Baseline::Line {
        t0: 1.9,
        y0: 3.0e4,
        t1: 2.0,
        y1: 0.0,
    };
    let sets = [
        "--baseline",
        "line",
        "--set",
        "base_t0=1.9",
        "--set",
        "base_y0=30000",
        "--set",
        "base_t1=2.0",
        "--set",
        "base_y1=0",
    ];
    let o = run(args(
        &[&[p.as_str(), "--from", "1.9", "--to", "3.0"][..], &sets[..]].concat(),
    ));
    let want = peak_area_json(&rt, &y, 1.9, 3.0, line).unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    let v: serde_json::Value = serde_json::from_str(&want).unwrap();
    assert!(v["clamped"].as_f64().unwrap() > 0.0 && v["area"].as_f64().unwrap() >= 0.0);
    // inside the two points the text is the one of before: no `clamped`
    let inside = run(args(
        &[&[p.as_str(), "--from", "1.9", "--to", "2.0"][..], &sets[..]].concat(),
    ));
    assert!(!String::from_utf8(inside.stdout)
        .unwrap()
        .contains("clamped"));
}

#[test]
fn a_line_with_a_point_under_zero_is_held_at_zero_in_the_same_bytes_as_the_page() {
    let (rt, y, p) = trace_file("mzlab_peak_area_trace5.tsv");
    // the left point dragged 2e4 under the zero line: the line is 0 where it would be negative, inside its two points too
    let line = Baseline::Line {
        t0: 1.7,
        y0: -2.0e4,
        t1: 2.3,
        y1: 3.0e3,
    };
    let o = run(args(&[
        &p,
        "--from",
        "1.7",
        "--to",
        "2.3",
        "--baseline",
        "line",
        "--set",
        "base_t0=1.7",
        "--set",
        "base_y0=-20000",
        "--set",
        "base_t1=2.3",
        "--set",
        "base_y1=3000",
    ]));
    let want = peak_area_json(&rt, &y, 1.7, 2.3, line).unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
    let v: serde_json::Value = serde_json::from_str(&want).unwrap();
    assert!(v["clamped"].as_f64().unwrap() > 0.0);
    // never more than from zero would give less: the held line is at or above 0, so the area is at most the one from zero
    let z: serde_json::Value =
        serde_json::from_str(&peak_area_json(&rt, &y, 1.7, 2.3, Baseline::Zero).unwrap()).unwrap();
    assert!(v["area"].as_f64().unwrap() <= z["area"].as_f64().unwrap());
}

/// `base_*` numbers describe a line: without `--baseline line` they contradict the mode, exit 2 (usage) with the reason.
#[test]
fn line_numbers_without_a_line_are_a_usage_error() {
    let (_, _, p) = trace_file("mzlab_peak_area_line_error.tsv");
    for mode in [None, Some("zero")] {
        let mut a = vec![p.as_str(), "--from", "1", "--to", "3"];
        if let Some(m) = mode {
            a.extend(["--baseline", m]);
        }
        a.extend(["--set", "base_y0=5"]);
        let o = run(args(&a));
        assert_eq!(o.code, 2, "{}", o.stderr);
        assert!(o.stderr.contains("describe a line"), "{}", o.stderr);
    }
}

/// A Gaussian (apex 1000 at 1.3 min, sigma 0.05 min) on an offset, one point every 0.01 min.
fn offset_trace(name: &str, offset: f64) -> (Vec<f64>, Vec<f64>, String) {
    let rt: Vec<f64> = (0..300).map(|i| f64::from(i) * 0.01).collect();
    let y: Vec<f64> = rt
        .iter()
        .map(|t| 1000.0 * (-((t - 1.3) / 0.05).powi(2) / 2.0).exp() + offset)
        .collect();
    let f = std::env::temp_dir().join(name);
    let body: Vec<String> = rt
        .iter()
        .zip(&y)
        .map(|(a, b)| format!("{a}\t{b}"))
        .collect();
    std::fs::write(&f, body.join("\n")).unwrap();
    (rt, y, f.to_str().unwrap().to_string())
}

#[test]
fn edges_are_the_engines_line_on_a_positive_and_a_negative_trace() {
    for (name, offset) in [
        ("mzlab_peak_area_edges_pos.tsv", 50.0),
        ("mzlab_peak_area_edges_neg.tsv", -50.0),
    ] {
        let (rt, y, p) = offset_trace(name, offset);
        let o = run(args(&[
            &p,
            "--from",
            "1.1",
            "--to",
            "1.5",
            "--baseline",
            "edges",
        ]));
        assert_eq!(o.code, 0);
        let want = mzlab_core::manint::edges_json(&rt, &y, 1.1, 1.5).unwrap();
        assert_eq!(String::from_utf8(o.stdout).unwrap(), format!("{want}\n"));
        let v: serde_json::Value = serde_json::from_str(&want).unwrap();
        assert_eq!(v["baseline"], "edges");
        assert!(v.get("below").is_none());
        let (area, height) = (v["area"].as_f64().unwrap(), v["height"].as_f64().unwrap());
        if offset > 0.0 {
            // the line is the offset: the Gaussian alone, 1000 x 0.05 x sqrt(2 pi) x 60 counts x s
            let g = 1000.0 * 0.05 * (2.0 * std::f64::consts::PI).sqrt() * 60.0;
            assert!((area - g).abs() < 3e-3 * g, "{area} {g}");
            assert!((height - 1000.0).abs() < 1.0, "{height}");
        } else {
            // under zero the line is held at 0: the area is the trace above zero, the height the apex itself
            let g = 1000.0 * 0.05 * (2.0 * std::f64::consts::PI).sqrt() * 60.0 - 50.0 * 0.4 * 60.0;
            assert!((area - g).abs() < 3e-3 * g.abs(), "{area} {g}");
            assert!((height - 950.0).abs() < 1e-6, "{height}");
            assert_eq!(v["line"][1].as_f64().unwrap(), 0.0);
            assert_eq!(v["line"][3].as_f64().unwrap(), 0.0);
        }
    }
}

/// "nan" and "inf" parse as numbers in Rust: a trace holding one is refused like a damaged file, never measured into a JSON with `NaN` in it.
#[test]
fn a_trace_with_nan_or_inf_is_refused_not_printed_as_json() {
    for (i, bad) in ["nan", "inf", "-inf", "NaN"].iter().enumerate() {
        let f = std::env::temp_dir().join(format!("mzlab_peak_area_nonfinite{i}.tsv"));
        std::fs::write(
            &f,
            format!("rt\ty\n1.0\t10\n1.5\t{bad}\n2.0\t30\n2.5\t10\n"),
        )
        .unwrap();
        let p = f.to_str().unwrap();
        let o = run(args(&[p, "--from", "1", "--to", "2.5"]));
        assert_ne!(o.code, 0, "{bad}: {}", String::from_utf8_lossy(&o.stdout));
        assert!(o.stdout.is_empty(), "{bad}");
        assert!(
            o.stderr.contains("line 3 is not finite"),
            "{bad}: {}",
            o.stderr
        );
    }
}

#[test]
fn clamped_area_overflow_emits_no_partial_json() {
    let (_, _, path) = trace_file("clamped_overflow.tsv");
    let result = run(args(&[
        &path,
        "--from",
        "0",
        "--to",
        "2",
        "--baseline",
        "line",
        "--set",
        "base_y0=-1e307",
    ]));
    std::fs::remove_file(path).unwrap();
    assert_eq!(result.code, 2);
    assert!(result.stderr.contains("measurement unavailable"));
    assert!(result.stdout.is_empty());
}

/// Rows out of time order are sorted before the area is taken: the search of a boundary needs times in order.
#[test]
fn rows_out_of_time_order_give_the_area_of_the_sorted_trace() {
    let area = |name: &str, body: &str| {
        let f = std::env::temp_dir().join(format!("{}-{name}", std::process::id()));
        std::fs::write(&f, body).unwrap();
        let o = run(args(&[f.to_str().unwrap(), "--from", "0", "--to", "2"]));
        let _ = std::fs::remove_file(&f);
        assert_eq!(o.code, 0, "{}", o.stderr);
        String::from_utf8(o.stdout).unwrap()
    };
    let sorted = area("mzlab_sorted.csv", "0,0\n1,10\n2,0\n");
    assert!(sorted.contains("\"area\":600,"), "{sorted}");
    assert_eq!(area("mzlab_unsorted.csv", "2,0\n0,0\n1,10\n"), sorted);
}
