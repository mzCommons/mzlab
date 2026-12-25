//! The MRM integration of the low-resolution Dig: `find_peak` against the former Python engine (values computed on this very
//! trace; the FWHM is the half-height width interpolated between scans, recomputed with numpy, 11.398 s against 11.392 s analytic for the
//! smoothed Gaussian) and the tables of `analyse` on three synthetic files.

use mzlab_core::json::{self, Value};
use mzlab_feat::legacy::lr::mrm::{analyse, MrmFile, Trace};
use mzlab_feat::legacy::lr::peak1d::{find_peak_basis, SnrBasis};

const N: usize = 300;

fn rt() -> Vec<f64> {
    (0..N)
        .map(|i| 4.0 + 3.0 * i as f64 / (N - 1) as f64)
        .collect()
}

fn trace(c: f64, h: f64) -> Vec<f64> {
    rt().iter()
        .enumerate()
        .map(|(i, t)| {
            h * (-((t - c) / 0.08).powi(2) / 2.0).exp() + 20.0 + 5.0 * (37.0 * i as f64).sin()
        })
        .collect()
}

fn near(a: f64, b: f64, what: &str) {
    assert!(
        (a - b).abs() <= 1e-4 * b.abs().max(1.0),
        "{what}: {a} against {b}"
    );
}

#[test]
fn find_peak_as_python() {
    let t = rt();
    for (c, h, apex, height, area, fwhm, snr, pts, l, r) in [
        (
            5.0,
            1000.0,
            5.00334,
            988.99028,
            11641.70227,
            11.39775,
            257.51634,
            39,
            4.76254,
            5.24415,
        ),
        (
            5.1, 300.0, 5.09365, 294.34832, 3443.76104, 11.31805, 76.99892, 38, 4.86288, 5.34448,
        ),
    ] {
        for center in [None, Some(5.0)] {
            // the former Python engine read the noise on the smoothed trace
            let p =
                find_peak_basis(&t, &trace(c, h), center, 0.25, 5, 5, SnrBasis::Smoothed).unwrap();
            near(p.apex_rt, apex, "apex");
            near(p.height, height, "height");
            near(p.area, area, "area");
            near(p.fwhm, fwhm, "fwhm");
            near(p.snr, snr, "snr");
            assert_eq!(p.points, pts);
            near(p.left, l, "left");
            near(p.right, r, "right");
            assert!(p.ok);
        }
    }
    assert!(
        mzlab_feat::legacy::lr::peak1d::find_peak(&t[..2], &[1.0, 2.0], None, 0.25, 5, 5).is_none()
    );
    assert!(
        mzlab_feat::legacy::lr::peak1d::find_peak(&t, &vec![0.0; N], None, 0.25, 5, 5).is_none()
    );
}

fn file(name: &str, kind: &str, time: Option<f64>, hs: [f64; 2]) -> MrmFile {
    let tr = |q3: f64, name: &str, h: f64| Trace {
        q1: 300.0,
        q3,
        ce: Some(25.0),
        pol: 0,
        name: name.into(),
        rt: rt(),
        y: trace(5.0, h),
    };
    MrmFile {
        name: name.into(),
        label: name.into(),
        kind_type: kind.into(),
        time,
        traces: vec![
            tr(200.0, "qualifier", hs[1]),
            tr(150.0, "quantifier", hs[0]),
        ],
    }
}

#[test]
fn tables_of_three_files() {
    let files = [
        file("s1", "standard", None, [1000.0, 500.0]),
        file("s2", "standard", None, [2000.0, 1000.0]),
        file("x", "sample", Some(10.0), [800.0, 1200.0]),
    ];
    let v = json::parse(analyse(&files, 0.25).unwrap().as_bytes()).unwrap();
    assert_eq!(v.get("quantifier").and_then(Value::str), Some("300>150"));
    assert!(v
        .get("calibration")
        .is_some_and(|c| matches!(c, Value::Null)));
    let ratio = v
        .get("ratio_ref")
        .and_then(|r| r.get("300>200"))
        .and_then(Value::f64)
        .unwrap();
    assert!((ratio - 0.5).abs() < 0.05, "{ratio}");
    let rows = v.get("rows").map(Value::arr).unwrap();
    let ok = |k: usize| rows[k].get("ratio_ok").and_then(Value::bool);
    assert_eq!((ok(0), ok(1), ok(2)), (Some(true), Some(true), Some(false)));
    assert!(rows[2]
        .get("ion")
        .and_then(|i| i.get("300>150"))
        .and_then(|i| i.get("detected"))
        .and_then(Value::bool)
        .unwrap());
}

/// Many methods write the compound before the word: the qualifier has the lower Q3 here and must not be the quantifier.
#[test]
fn the_quantifier_is_named_after_its_compound() {
    for (qual, quant) in [
        ("Alphazine qualifier", "Alphazine quantifier"),
        ("Alphazine confirm", "Alphazine"),
    ] {
        let mut f = file("s1", "standard", None, [500.0, 1000.0]);
        f.traces[0].name = quant.into();
        f.traces[1].name = qual.into();
        let v = json::parse(analyse(&[f], 0.25).unwrap().as_bytes()).unwrap();
        assert_eq!(v.get("quantifier").and_then(Value::str), Some("300>200"));
        let ratio = v.get("ratio_ref").and_then(|r| r.get("300>150"));
        let ratio = ratio.and_then(Value::f64).unwrap();
        assert!((ratio - 0.5).abs() < 0.05, "{ratio}");
    }
}

/// A file with the quantifier and two qualifiers; `None` for a qualifier means a flat trace (no peak).
fn file3(name: &str, kind: &str, h: [Option<f64>; 3]) -> MrmFile {
    let tr = |q3: f64, name: &str, h: Option<f64>| Trace {
        q1: 300.0,
        q3,
        ce: Some(25.0),
        pol: 0,
        name: name.into(),
        rt: rt(),
        y: match h {
            Some(h) => trace(5.0, h),
            None => vec![0.0; N],
        },
    };
    MrmFile {
        name: name.into(),
        label: name.into(),
        kind_type: kind.into(),
        time: None,
        traces: vec![
            tr(150.0, "quantifier", h[0]),
            tr(200.0, "qualifier", h[1]),
            tr(250.0, "qualifier", h[2]),
        ],
    }
}

#[test]
fn failed_qualifier_is_not_hidden_by_a_missing_one() {
    let files = [
        file3("s1", "standard", [Some(1000.0), Some(500.0), Some(400.0)]),
        file3("s2", "standard", [Some(2000.0), Some(1000.0), Some(800.0)]),
        // first qualifier at 3x the reference ratio, second one without a peak
        file3("x", "sample", [Some(1000.0), Some(1500.0), None]),
    ];
    let v = json::parse(analyse(&files, 0.25).unwrap().as_bytes()).unwrap();
    let rows = v.get("rows").map(Value::arr).unwrap();
    let ok = |k: usize| rows[k].get("ratio_ok");
    assert_eq!(ok(0).and_then(Value::bool), Some(true));
    assert_eq!(ok(2).and_then(Value::bool), Some(false));
}

#[test]
fn eu_tolerance_follows_the_relative_intensity() {
    use mzlab_feat::legacy::lr::mrm::eu_tol;
    assert_eq!(
        [0.8, 0.5, 0.3, 0.2, 0.15, 0.1, 0.05].map(eu_tol),
        [0.20, 0.25, 0.25, 0.30, 0.30, 0.50, 0.50]
    );
    // reference ratios 0.4 and 0.15: ±25 % and ±30 % in the table, the fixed ±30 % stays beside them
    let files = [
        file3("s1", "standard", [Some(1000.0), Some(400.0), Some(150.0)]),
        file3("s2", "standard", [Some(2000.0), Some(800.0), Some(300.0)]),
        // first qualifier at 0.4 * 1.28: inside the fixed 30 %, outside the 25 % of its band
        file3("x", "sample", [Some(1000.0), Some(512.0), Some(150.0)]),
    ];
    let v = json::parse(analyse(&files, 0.25).unwrap().as_bytes()).unwrap();
    let tol = v.get("ratio_tol_eu").unwrap();
    assert_eq!(tol.get("300>200").and_then(Value::f64), Some(0.25));
    assert_eq!(tol.get("300>250").and_then(Value::f64), Some(0.30));
    let row = &v.get("rows").map(Value::arr).unwrap()[2];
    assert_eq!(row.get("ratio_ok").and_then(Value::bool), Some(true));
    assert_eq!(row.get("ratio_ok_eu").and_then(Value::bool), Some(false));
}

/// Two precursors, each with a quantifier and one qualifier, the second one eluting later than the first (the traces of the test run from 4 to 7 min).
fn file_two_precursors(name: &str, kind: &str, h: [f64; 4]) -> MrmFile {
    let tr = |q1: f64, q3: f64, name: &str, at: f64, h: f64| Trace {
        q1,
        q3,
        ce: Some(25.0),
        pol: 0,
        name: name.into(),
        rt: rt(),
        y: trace(at, h),
    };
    MrmFile {
        name: name.into(),
        label: name.into(),
        kind_type: kind.into(),
        time: None,
        traces: vec![
            tr(300.0, 150.0, "quantifier", 5.0, h[0]),
            tr(300.0, 200.0, "qualifier", 5.0, h[1]),
            tr(400.0, 250.0, "quantifier", 6.0, h[2]),
            tr(400.0, 300.0, "qualifier", 6.0, h[3]),
        ],
    }
}

#[test]
fn each_precursor_has_its_own_quantifier_and_time() {
    let files = [
        file_two_precursors("s1", "standard", [1000.0, 500.0, 1000.0, 500.0]),
        file_two_precursors("s2", "standard", [2000.0, 1000.0, 2000.0, 1000.0]),
        // the first precursor is on the ratio of the standards, the second one is not
        file_two_precursors("a", "sample", [1000.0, 500.0, 1000.0, 1500.0]),
        file_two_precursors("b", "sample", [1000.0, 500.0, 1000.0, 500.0]),
    ];
    let v = json::parse(analyse(&files, 0.25).unwrap().as_bytes()).unwrap();
    let refs = v.get("ratio_ref").unwrap();
    // the quantifier of the second precursor has no ratio of its own
    assert!(refs.get("400>250").is_none() && refs.get("300>150").is_none());
    for q in ["300>200", "400>300"] {
        let r = refs.get(q).and_then(Value::f64).unwrap();
        assert!((r - 0.5).abs() < 0.05, "{q} {r}");
    }
    let rows = v.get("rows").map(Value::arr).unwrap();
    let ok = |k: usize| rows[k].get("ratio_ok").and_then(Value::bool);
    assert_eq!(
        (ok(0), ok(1), ok(2), ok(3)),
        (Some(true), Some(true), Some(false), Some(true))
    );
    let ratios = rows[3].get("ratios").unwrap();
    assert!(ratios.get("400>250").is_none());
    assert!(ratios.get("400>300").and_then(Value::f64).is_some());
}

#[test]
fn the_verdict_of_each_qualifier_is_decided_on_the_unrounded_ratio() {
    // reference ratio 0.4003; the sample is a hair inside the fixed ±30 %: its ratio is 0.5204 once rounded, which would fail against 0.4003
    let files = [
        file3("s1", "standard", [Some(1000.0), Some(400.0), Some(150.0)]),
        file3("s2", "standard", [Some(2000.0), Some(800.0), Some(300.0)]),
        file3("x", "sample", [Some(1000.0), Some(517.7), Some(150.0)]),
    ];
    let v = json::parse(analyse(&files, 0.25).unwrap().as_bytes()).unwrap();
    let rf = v
        .get("ratio_ref")
        .and_then(|r| r.get("300>200"))
        .and_then(Value::f64)
        .unwrap();
    let row = &v.get("rows").map(Value::arr).unwrap()[2];
    let r = row
        .get("ratios")
        .and_then(|r| r.get("300>200"))
        .and_then(Value::f64)
        .unwrap();
    assert!(
        (r - rf).abs() / rf > 0.30,
        "the rounded numbers alone would fail it: {r} {rf}"
    );
    let q = row
        .get("ratio_ok_each")
        .and_then(|e| e.get("300>200"))
        .unwrap();
    assert_eq!(q.get("fixed").and_then(Value::bool), Some(true));
}

/// One transition as a triple quadrupole writes it: a point every 60 ms, counts of 40 cps each with their Poisson spread (a fixed sequence), peaks of
/// `sigma` 0.05 min at 5 min on an empty channel.
fn counted(q3: f64, name: &str, height: f64, seed: &mut u64) -> Trace {
    let mut uniform = || {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((*seed >> 33) as f64 + 0.5) / (1u64 << 31) as f64
    };
    let rt: Vec<f64> = (0..2000).map(|i| 4.0 + i as f64 * 0.001).collect();
    let y = rt
        .iter()
        .map(|t| {
            let mean = (height * (-((t - 5.0) / 0.05).powi(2) / 2.0).exp() + 1.0) / 40.0;
            let (limit, mut k, mut p) = ((-mean).exp(), 0.0, uniform());
            while p > limit {
                k += 1.0;
                p *= uniform();
            }
            k * 40.0
        })
        .collect();
    Trace {
        q1: 300.0,
        q3,
        ce: None,
        pol: 0,
        name: name.into(),
        rt,
        y,
    }
}

#[test]
fn a_jagged_peak_is_integrated_whole_and_its_ratio_is_right() {
    let seed = &mut 11;
    let mut one = |name: &str, kind: &str, h: f64| MrmFile {
        name: name.into(),
        label: name.into(),
        kind_type: kind.into(),
        time: None,
        traces: vec![
            counted(150.0, "quantifier", h, seed),
            counted(200.0, "qualifier", h * 0.6, seed),
        ],
    };
    let hs = [20000.0, 5000.0, 2000.0, 1200.0, 800.0, 12000.0, 3000.0];
    let files: Vec<MrmFile> = (hs.iter().enumerate())
        .map(|(i, h)| {
            one(
                &format!("f{i}"),
                if i < 2 { "standard" } else { "sample" },
                *h,
            )
        })
        .collect();
    let v = json::parse(analyse(&files, 0.25).unwrap().as_bytes()).unwrap();
    for (row, h) in v.get("rows").map(Value::arr).unwrap().iter().zip(hs) {
        for (q, share) in [("300>150", 1.0), ("300>200", 0.6)] {
            let ion = row.get("ion").and_then(|i| i.get(q)).unwrap();
            let area = ion.get("area").and_then(Value::f64).unwrap();
            // height x sigma x sqrt(2 pi), in counts x s
            let want = h * share * 0.05 * 60.0 * (2.0 * std::f64::consts::PI).sqrt();
            assert!(
                (area / want - 1.0).abs() < 0.12,
                "{h} {q}: {area} against {want}"
            );
        }
        assert_eq!(
            row.get("ratio_ok_eu").and_then(Value::bool),
            Some(true),
            "{h}"
        );
    }
}

/// A channel of its own compound: name, polarity, masses, apex, height and the time its window opens (it stays open for 3 min).
fn named(name: &str, pol: i8, (q1, q3): (f64, f64), at: f64, h: f64, from: f64) -> Trace {
    let rt: Vec<f64> = (0..300).map(|i| from + i as f64 * 0.01).collect();
    let y = (rt.iter())
        .map(|t| 5.0 + h * (-0.5 * ((t - at) / 0.05f64).powi(2)).exp())
        .collect();
    Trace {
        q1,
        q3,
        ce: None,
        name: name.into(),
        pol,
        rt,
        y,
    }
}

fn series(traces: &[Trace]) -> json::Value {
    let f = |name: &str, kind: &str| MrmFile {
        name: name.into(),
        label: name.into(),
        kind_type: kind.into(),
        time: None,
        traces: traces.to_vec(),
    };
    let files = [f("s1", "standard"), f("x", "sample")];
    json::parse(analyse(&files, 0.25).unwrap().as_bytes()).unwrap()
}

fn qualifiers(v: &json::Value) -> Vec<(String, Option<f64>)> {
    (v.get("rows").map(Value::arr).unwrap()[1]
        .get("ratios")
        .unwrap())
    .entries()
    .iter()
    .map(|(k, r)| (k.to_string(), r.f64()))
    .collect()
}

#[test]
fn two_compounds_of_one_precursor_are_not_quantifier_and_qualifier() {
    // two isomers one second apart, each with two transitions
    let v = series(&[
        named("Alphazine 1", 1, (310.0, 110.0), 5.0, 9000.0, 4.0),
        named("Alphazine 2", 1, (310.0, 120.0), 5.0, 4500.0, 4.0),
        named("Betazine 1", 1, (310.0, 130.0), 5.02, 3000.0, 4.0),
        named("Betazine 2", 1, (310.0, 140.0), 5.02, 600.0, 4.0),
    ]);
    let q = qualifiers(&v);
    let names: Vec<&str> = q.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(names, ["310>120", "310>140"]);
    assert!((q[0].1.unwrap() - 0.5).abs() < 0.02, "{q:?}");
    assert!((q[1].1.unwrap() - 0.2).abs() < 0.02, "{q:?}");
}

#[test]
fn opposite_polarities_are_not_quantifier_and_qualifier() {
    let v = series(&[
        named("", 1, (310.0, 110.0), 5.0, 9000.0, 4.0),
        named("", -1, (310.0, 120.0), 5.0, 4500.0, 4.0),
    ]);
    assert_eq!(qualifiers(&v), []);
}

#[test]
fn one_transition_in_two_time_windows_is_two_transitions() {
    // the peak of the second window was lost: only the first channel of a pair of masses was read
    let v = series(&[
        named("", 1, (310.0, 110.0), 5.0, 9000.0, 4.0),
        named("", 1, (310.0, 120.0), 5.0, 4500.0, 4.0),
        named("", 1, (310.0, 110.0), 12.0, 8000.0, 11.0),
        named("", 1, (310.0, 120.0), 12.0, 2000.0, 11.0),
    ]);
    let q = qualifiers(&v);
    assert_eq!(q.len(), 2, "{q:?}");
    assert_eq!(
        (q[0].0.as_str(), q[1].0.as_str()),
        ("310>120", "310>120 #2")
    );
    assert!((q[0].1.unwrap() - 0.5).abs() < 0.02, "{q:?}");
    assert!((q[1].1.unwrap() - 0.25).abs() < 0.02, "{q:?}");
}
