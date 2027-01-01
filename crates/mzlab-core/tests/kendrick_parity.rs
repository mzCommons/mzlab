//! Parity of Kendrick mass defect analysis with `tests/golden/kmd.json` and null decoy simulation.

use mzlab_core::kendrick::{analyse, kendrick_json, units, Ion, KmdOpts};
use serde_json::Value;
use std::path::PathBuf;

fn golden() -> Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/kmd.json");
    serde_json::from_str(&std::fs::read_to_string(p).expect("kmd.json")).unwrap()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} vs {b}");
}

#[test]
fn the_kmd_matches_the_golden_of_the_javascript_reference() {
    let g = golden();
    let u_list = units();
    for (name, case) in g.as_object().unwrap() {
        let inp = &case["input"];
        let ions: Vec<Ion> = inp["features"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| Ion {
                mz: f(&x["mz"]),
                rt: x["rt"].as_f64(),
            })
            .collect();
        let mut o = KmdOpts::default();
        o.unit = u_list
            .iter()
            .find(|u| Some(&*u.id) == inp["unit"].as_str())
            .unwrap_or(&u_list[0])
            .clone();
        o.tol_mda = inp["tolMDa"].as_f64().unwrap_or(o.tol_mda);
        o.min_members = inp["minMembers"]
            .as_u64()
            .map_or(o.min_members, |n| n as usize);

        let r = analyse(&ions, &o);
        let rows = case["rows"].as_array().unwrap();
        assert_eq!(r.rows.len(), rows.len(), "{name}");
        for (a, b) in r.rows.iter().zip(rows) {
            close(a.km, f(&b["km"]), 1e-9);
            assert_eq!(a.nkm, f(&b["nkm"]), "{name}");
            close(a.kmd, f(&b["kmd"]), 1e-9);
            assert_eq!(a.series.map(|s| s as u64), b["series"].as_u64(), "{name}");
        }
        let series = case["series"].as_array().unwrap();
        assert_eq!(r.series.len(), series.len(), "{name}");
        for (a, b) in r.series.iter().zip(series) {
            let members: Vec<u64> = b["members"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_u64().unwrap())
                .collect();
            assert_eq!(
                a.members.iter().map(|m| *m as u64).collect::<Vec<_>>(),
                members,
                "{name}"
            );
            let steps: Vec<f64> = b["steps"].as_array().unwrap().iter().map(f).collect();
            assert_eq!(a.steps, steps, "{name}");
            close(a.kmd, f(&b["kmd"]), 1e-9);
            close(a.span_mda, f(&b["spanMDa"]), 1e-6);
            close(a.consecutive, f(&b["consecutive"]), 1e-12);
            assert_eq!(a.distinct as u64, b["distinct"].as_u64().unwrap());
            assert_eq!(a.rho.is_some(), b["rho"].as_f64().is_some(), "{name}");
            if let (Some(x), Some(y)) = (a.rho, b["rho"].as_f64()) {
                close(x, y, 1e-12);
            }
        }

        // Parity of JSON route
        let json_str = kendrick_json(&inp.to_string()).unwrap();
        let jv: Value = serde_json::from_str(&json_str).unwrap();
        assert_eq!(jv["rows"].as_array().unwrap().len(), rows.len());
        assert_eq!(jv["series"].as_array().unwrap().len(), series.len());
    }
}

/// Deterministic 64-bit XorShift PRNG for reproducible decoy generation.
struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn decoy_test_200_random_mz_produces_no_spurious_consecutive_series() {
    let mut rng = Rng(0x1234_5678_9ABC_DEF0);
    // 200 random m/z between 100.0 and 900.0 with random RT between 1.0 and 20.0
    let ions: Vec<Ion> = (0..200)
        .map(|_| Ion {
            mz: 100.0 + 800.0 * rng.next_f64(),
            rt: Some(1.0 + 19.0 * rng.next_f64()),
        })
        .collect();

    let opts = KmdOpts {
        tol_mda: 3.0,
        min_members: 3,
        ..KmdOpts::default()
    };
    let out = analyse(&ions, &opts);

    // Any series found purely by random coincidence must not have strictly consecutive unit steps (consecutive == 1.0)
    let consecutive_series = out
        .series
        .iter()
        .filter(|s| s.distinct >= opts.min_members && (s.consecutive - 1.0).abs() < 1e-12)
        .count();
    assert_eq!(
        consecutive_series, 0,
        "random decoys should not form series with consecutive repeating units"
    );

    // Broad threshold on casual non-consecutive series (31 found for this seed)
    assert!(
        out.series.len() <= 50,
        "unexpected number of casual series: {}",
        out.series.len()
    );
}

/// CF2 ions given by nominal Kendrick mass and KMD; the members of each series, as nominal masses (invented ions).
fn cf2_series(ions: &[(f64, f64)]) -> Vec<Vec<f64>> {
    let u = units()[0].clone();
    let list: Vec<Ion> = ions
        .iter()
        .map(|&(nominal, kmd)| Ion {
            mz: (nominal - kmd) * u.mass / u.nominal,
            rt: None,
        })
        .collect();
    let r = analyse(&list, &KmdOpts::default());
    r.series
        .iter()
        .map(|s| s.members.iter().map(|&i| r.rows[i].nkm).collect())
        .collect()
}

#[test]
fn an_unrelated_ion_does_not_cut_a_series_at_the_window_edge() {
    let got = cf2_series(&[
        (113.0, 0.0014),
        (213.0, 0.0068),
        (263.0, 0.0072),
        (313.0, 0.0073),
        (363.0, 0.0076),
        (413.0, 0.0078),
    ]);
    assert_eq!(got, [[213.0, 263.0, 313.0, 363.0, 413.0]]);
}

#[test]
fn ions_closer_than_the_window_stay_together_between_two_groups() {
    let mut ions = Vec::new();
    for (k, kmd) in [0.0100, 0.0104, 0.0162].iter().enumerate() {
        let count = if k == 2 { 5 } else { 3 };
        let first = [213.0, 363.0, 513.0][k];
        ions.extend((0..count).map(|j| (first + 50.0 * j as f64, *kmd)));
    }
    let got = cf2_series(&ions);
    assert_eq!(
        got,
        [
            vec![213.0, 263.0, 313.0, 363.0, 413.0, 463.0],
            vec![513.0, 563.0, 613.0, 663.0, 713.0]
        ]
    );
}
