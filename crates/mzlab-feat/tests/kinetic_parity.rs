//! Kinetics against the frozen answers of the former Python engine: same shape chosen, rates equal, scale and
//! AICc within 1e-6 relative, same leave-one-out shapes, same generation; two runs give the same bytes.

#[path = "shared/nums.rs"]
mod nums;

use mzlab_feat::kinetic::{
    bateman, generation, grid, grid_for, ChainBank, Form, FormBank, Resample, K_PARENT_MIN, MARGIN,
};
use nums::nums;
use serde_json::Value;
use sha2::{Digest, Sha256};

fn golden(name: &str) -> Vec<Value> {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/feat")
        .join(name);
    serde_json::from_slice::<Value>(&std::fs::read(p).unwrap())
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn close(a: f64, b: f64, what: &str) {
    assert!(
        (a - b).abs() <= 1e-6 * b.abs().max(1e-12),
        "{what}: {a} vs {b}"
    );
}

#[test]
fn shapes_match_python() {
    for case in golden("cinetica_forme.json") {
        let name = case["name"].as_str().unwrap();
        let (t, y) = (nums(&case["times"]), nums(&case["y"]));
        let bank = FormBank::new(&t);
        let fits = bank.fit(&y);
        let want = case["fits"].as_array().unwrap();
        assert_eq!(fits.len(), want.len(), "{name}");
        for (f, w) in fits.iter().zip(want) {
            assert_eq!(
                f.form.name(),
                w["form"].as_str().unwrap(),
                "{name}: order of the shapes"
            );
            // the rise-and-fall shape is symmetric in its two rates (formation and decay swap): compare the sorted pair
            let (wr, n) = (nums(&w["rates"]), nums(&w["rates"]).len());
            let mut got = f.rates[..n].to_vec();
            got.sort_by(f64::total_cmp);
            let mut wr = wr;
            wr.sort_by(f64::total_cmp);
            for (g, r) in got.iter().zip(&wr) {
                close(*g, *r, &format!("{name} rate"));
            }
            close(f.aicc, w["aicc"].as_f64().unwrap(), &format!("{name} aicc"));
            close(
                f.scale,
                w["scale"].as_f64().unwrap(),
                &format!("{name} scale"),
            );
        }
        let st = bank.stability(&y, Resample::LeaveOneOut).unwrap();
        let loo = case["leave_one_out"].as_array().unwrap();
        let same = loo
            .iter()
            .filter(|s| s.as_str().unwrap() == fits[0].form.name())
            .count();
        assert_eq!(
            (st.n as usize, st.same as usize),
            (loo.len(), same),
            "{name}: leave one out"
        );
    }
}

#[test]
fn generation_matches_python() {
    let cases = golden("cinetica_generazione.json");
    let t = nums(&cases[0]["times"]);
    let (forms, chain) = (FormBank::new(&t), ChainBank::new(&t, K_PARENT_MIN));
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let g = generation(&forms, &chain, &nums(&case["y"]), MARGIN).unwrap();
        assert_eq!(
            g.verdict.name(),
            case["verdict"].as_str().unwrap(),
            "{name}"
        );
        close(g.aicc_first, case["aicc_first"].as_f64().unwrap(), name);
        close(g.aicc_second, case["aicc_second"].as_f64().unwrap(), name);
        // the chain is symmetric in its rates: the same set, in any order
        let (mut a, mut b) = (g.rates_second.to_vec(), nums(&case["rates_second"]));
        a.sort_by(f64::total_cmp);
        b.sort_by(f64::total_cmp);
        for (x, y) in a.iter().zip(&b) {
            close(*x, *y, name);
        }
    }
}

/// Everything the module answers on the golden profiles, as bytes.
fn dump() -> Vec<u8> {
    let mut out = Vec::new();
    let cases = golden("cinetica_generazione.json");
    let t = nums(&cases[0]["times"]);
    let (forms, chain) = (FormBank::new(&t), ChainBank::new(&t, K_PARENT_MIN));
    for case in cases {
        let y = nums(&case["y"]);
        for f in forms.fit(&y) {
            for v in [f.rates[0], f.rates[1], f.scale, f.sse, f.aicc] {
                out.extend(v.to_le_bytes());
            }
        }
        let g = generation(&forms, &chain, &y, MARGIN).unwrap();
        out.extend(
            [g.delta, g.aicc_first, g.aicc_second]
                .iter()
                .flat_map(|v| v.to_le_bytes()),
        );
        let s = forms
            .stability(&y, Resample::Bootstrap { draws: 50, seed: 7 })
            .unwrap();
        out.extend(s.counts.iter().flat_map(|c| c.to_le_bytes()));
    }
    out
}

#[test]
fn two_runs_same_bytes() {
    let (a, b) = (Sha256::digest(dump()), Sha256::digest(dump()));
    assert_eq!(a, b);
}

#[test]
fn a_known_shape_is_found_from_seconds_to_days() {
    let days = [0.0, 1440.0, 2880.0, 4320.0, 7200.0, 10080.0];
    let hours = [0.0, 30.0, 60.0, 120.0, 240.0];
    let seconds = [0.0, 0.05, 0.1, 0.2, 0.4, 0.8];
    let best = |t: &[f64], f: &dyn Fn(f64) -> f64| {
        let y: Vec<f64> = t.iter().map(|&x| 1e6 * f(x)).collect();
        FormBank::new(t).fit(&y)[0].form
    };
    for (t, ks) in [
        (&days[..], [1e-4, 2e-4, 5e-4]),
        (&hours[..], [1e-3, 1.5e-3, 0.02]),
        (&seconds[..], [2.0, 5.0, 10.0]),
    ] {
        for k in ks {
            assert_eq!(
                best(t, &|x| libm::exp(-k * x)),
                Form::Decreasing,
                "decay {k}"
            );
            assert_eq!(
                best(t, &|x| 1.0 - libm::exp(-k * x)),
                Form::Formation,
                "formation {k}"
            );
        }
        assert_eq!(best(t, &|_| 1.0), Form::Flat);
    }
    // a curve that only rises is not a rise and fall
    let hour = [0.0, 5.0, 10.0, 15.0, 30.0, 45.0, 60.0];
    for k in [0.01, 0.027, 0.05, 0.1] {
        let rise = |x: f64| 1.0 - libm::exp(-k * x);
        assert_eq!(best(&hour, &rise), Form::Formation, "formation {k}");
    }
    assert_eq!(best(&days, &|x| bateman(5e-4, 3e-4, x)), Form::Bateman);
    assert_eq!(best(&days, &|x| bateman(2e-3, 6e-5, x)), Form::Bateman);
    assert_eq!(best(&seconds, &|x| bateman(20.0, 3.0, x)), Form::Bateman);
}

#[test]
fn the_grid_of_a_short_series_does_not_change() {
    assert_eq!(grid_for(&[0.0, 2.0, 5.0, 10.0, 30.0]), grid());
    assert_eq!(grid_for(&[]), grid());
    assert_eq!(grid_for(&[7.0, 7.0]), grid());
}

#[test]
fn resampling_winners_match_full_rankings_for_short_and_long_series() {
    use mzlab_feat::kinetic::SplitMix64;
    for n in 4..=10 {
        let times: Vec<_> = (0..n).map(f64::from).collect();
        let bank = FormBank::new(&times);
        for values in [
            vec![0.0; times.len()],
            times
                .iter()
                .map(|&v| if v == 2.0 { f64::NAN } else { v })
                .collect(),
        ] {
            let known: Vec<_> = (0..values.len()).filter(|&i| !values[i].is_nan()).collect();
            if known.len() < 4 {
                continue;
            }
            let best = bank.fit_cols(&values, &known)[0].form;
            for mode in [
                Resample::LeaveOneOut,
                Resample::Bootstrap {
                    draws: 32,
                    seed: 9072,
                },
            ] {
                let mut rng = SplitMix64(9072);
                let mut expected = [0u32; 4];
                let draws = match mode {
                    Resample::LeaveOneOut => known.len(),
                    Resample::Bootstrap { draws, .. } => draws as usize,
                };
                for i in 0..draws {
                    let cols: Vec<_> = match mode {
                        Resample::LeaveOneOut => {
                            known.iter().copied().filter(|&j| j != known[i]).collect()
                        }
                        Resample::Bootstrap { .. } => (0..known.len())
                            .map(|_| known[(rng.next() % known.len() as u64) as usize])
                            .collect(),
                    };
                    expected[bank.fit_cols(&values, &cols)[0].form as usize] += 1;
                }
                let got = bank.stability(&values, mode).unwrap();
                assert_eq!(got.best, best);
                assert_eq!(got.counts, expected);
                assert_eq!(got.n as usize, draws);
                assert_eq!(got.same, expected[best as usize]);
            }
        }
    }
}
