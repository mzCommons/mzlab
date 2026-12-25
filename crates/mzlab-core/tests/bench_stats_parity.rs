//! Parity tests for `bench_stats`: McNemar exact against Python `math.comb`.

use std::path::{Path, PathBuf};
use std::process::Command;

use mzlab_core::bench_stats::*;
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a == b || (a - b).abs() <= tol
}

fn load_reference_data() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let script = root().join("tools/bench_stats_reference.py");
        let output = Command::new("python3")
            .arg(&script)
            .arg("-")
            .output()
            .expect("Failed to execute python3 tools/bench_stats_reference.py");
        assert!(
            output.status.success(),
            "Reference generation script failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).expect("Failed to parse reference json")
    })
}

#[test]
fn parity_mcnemar_exact_grid_and_vectors() {
    let data = load_reference_data();
    let cases = data["mcnemar_cases"]
        .as_array()
        .expect("mcnemar_cases array");
    assert!(
        cases.len() >= 500,
        "Expected >= 500 McNemar cases, got {}",
        cases.len()
    );

    for (i, c) in cases.iter().enumerate() {
        let n10 = c["n10"].as_u64().expect("n10") as usize;
        let n01 = c["n01"].as_u64().expect("n01") as usize;
        let want_p = c["p"].as_f64().expect("p");
        let got_p = mcnemar_p_value(n10, n01);
        assert!(
            close(got_p, want_p, 1e-12),
            "mcnemar case {i} (n10={n10}, n01={n01}): got {got_p}, want {want_p}"
        );
    }

    let vec_cases = data["mcnemar_vectors"].as_array().expect("mcnemar_vectors");
    for (i, c) in vec_cases.iter().enumerate() {
        let a: Vec<i32> = c["a"]
            .as_array()
            .expect("a")
            .iter()
            .map(|v| v.as_i64().expect("i") as i32)
            .collect();
        let b: Vec<i32> = c["b"]
            .as_array()
            .expect("b")
            .iter()
            .map(|v| v.as_i64().expect("i") as i32)
            .collect();
        let want_n10 = c["n10"].as_u64().expect("n10") as usize;
        let want_n01 = c["n01"].as_u64().expect("n01") as usize;
        let want_p = c["p"].as_f64().expect("p");

        let (got_n10, got_n01, got_p) = mcnemar_exact(&a, &b);
        assert_eq!(got_n10, want_n10, "mcnemar vector case {i} n10");
        assert_eq!(got_n01, want_n01, "mcnemar vector case {i} n01");
        assert!(
            close(got_p, want_p, 1e-12),
            "mcnemar vector case {i} p: got {got_p}, want {want_p}"
        );
    }
}

#[test]
fn no_pairs_give_a_p_value_of_one() {
    assert_eq!(mcnemar_exact(&[], &[]), (0, 0, 1.0));
}
