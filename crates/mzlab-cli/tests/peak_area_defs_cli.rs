//! `peak auto-lr` and `peak table` on the same trace: every window `--auto` proposes gives the same number under one name (`area` of auto-lr = `area_pos`
//! of the table, `sn` = `sn_engine`), the table's own signed `area` is `area_signed` of auto-lr, and a negative area is never a silent `detected`.

#[path = "shared/cli.rs"]
mod cli;

use cli::cli;
use std::path::PathBuf;
use std::process::Output;

/// Two Gaussian peaks on a drifting, wavy base (so the engine's line sits above part of the trace), 0.01 min step.
fn trace() -> (Vec<f64>, Vec<f64>) {
    let t: Vec<f64> = (0..600).map(|i| 1.0 + i as f64 * 0.01).collect();
    let y = t
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let g = |c: f64, h: f64, w: f64| h * (-((x - c) / w).powi(2) / 2.0).exp();
            let wave = 6.0 * ((i as f64) * 0.9).sin() + 4.0 * ((i as f64) * 2.3).cos();
            100.0 + 0.8 * (x - 1.0) + wave + g(3.0, 4000.0, 0.06) + g(5.0, 900.0, 0.08)
        })
        .collect();
    (t, y)
}

fn dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_area_defs_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (t, y) = trace();
    let csv: String = t
        .iter()
        .zip(&y)
        .map(|(a, b)| format!("{a},{b}\n"))
        .collect();
    std::fs::write(d.join("t.csv"), csv).unwrap();
    let nums = |v: &[f64]| {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let doc = format!(
        "[{{\"name\":\"S_t0\",\"transitions\":[{{\"rt\":[{}],\"y\":[{}],\"label\":\"ch\"}}]}}]",
        nums(&t),
        nums(&y)
    );
    std::fs::write(d.join("tr.json"), doc).unwrap();
    d
}

fn json(o: &Output) -> serde_json::Value {
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    serde_json::from_slice(&o.stdout).unwrap()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 2e-4 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn one_window_has_one_number_per_name_in_auto_lr_and_in_the_table() {
    let d = dir();
    let p = |n: &str| d.join(n).to_string_lossy().to_string();
    let auto = json(&cli(&["peak", "auto-lr", &p("t.csv")]));
    assert!(auto["definitions"]["area_signed"].is_string());
    let peaks = auto["peaks"].as_array().unwrap();
    let w = cli(&[
        "peak",
        "table",
        "--traces",
        &p("tr.json"),
        "--auto",
        "--out",
        &p("w.json"),
    ]);
    assert_eq!(
        w.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&w.stderr)
    );
    let t = json(&cli(&[
        "peak",
        "table",
        "--traces",
        &p("tr.json"),
        "--windows",
        &p("w.json"),
        "--columns",
        "state,engine",
        "--json",
    ]));
    assert!(t["definitions"]["area_pos"].is_string());
    let rows = t["rows"].as_array().unwrap();
    assert_eq!(rows.len(), peaks.len(), "{rows:?}");
    for (r, k) in rows.iter().zip(peaks) {
        let f = |v: &serde_json::Value, key: &str| {
            v[key]
                .as_str()
                .map_or_else(|| v[key].as_f64().unwrap(), |s| s.parse().unwrap())
        };
        assert!(near(f(r, "area_pos"), f(k, "area")), "{r} vs {k}");
        assert!(near(f(r, "area"), f(k, "area_signed")), "{r} vs {k}");
        assert!(near(f(r, "sn_engine"), f(k, "sn")), "{r} vs {k}");
        let neg = f(r, "area") < 0.0;
        assert_eq!(r["flag"], if neg { "negative_area" } else { "" });
        assert_eq!(r["state"], if neg { "forced" } else { "detected" });
    }
}
