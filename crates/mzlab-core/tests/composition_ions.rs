//! Elemental composition in positive and negative mode: the electron mass is taken off a cation and added to an anion, so the same neutral
//! (glucose, C6H12O6, M = 180.063388) gives the same formula and a near-zero error from [M+H]+, [M-H]-, [M+Na]+ and [M+NH4]+ (synthetic values).

use mzlab_core::composition::{compose, parse_elements, Opts};
use serde_json::Value;

const ELECTRON: f64 = 0.000548579909;

/// The best candidate (formula, error in ppm) for an m/z, ion and the elements of glucose plus Na and N (the tolerance in ppm is the last argument).
fn best(mz: f64, ion: &str, tol: f64) -> (String, f64) {
    let o = Opts {
        elements: Some(parse_elements("C:0-6,H:0-16,O:0-6,N:0-1,Na:0-1").unwrap()),
        ion,
        tol,
        max_results: 5,
        ..Opts::default()
    };
    let j: Value = serde_json::from_str(&compose(mz, &o).unwrap()).unwrap();
    let r = &j["results"][0];
    if r.is_null() {
        panic!("{ion} {mz}: {j}");
    }
    (
        r["formula"].as_str().unwrap().to_string(),
        r["delta_ppm"].as_f64().unwrap(),
    )
}

#[test]
fn positive_and_negative_modes_agree() {
    // (ion, m/z computed by hand from the masses of C, H, O, N, Na and the electron)
    for (ion, mz, formula) in [
        ("[M+H]+", 181.070665, "C6H13O6"),
        ("[M-H]-", 179.056112, "C6H11O6"),
        ("[M+Na]+", 203.052609, "C6H12NaO6"),
        ("[M+NH4]+", 198.097214, "C6H16NO6"),
    ] {
        let (f, ppm) = best(mz, ion, 2.0);
        assert_eq!(f, formula, "{ion}");
        assert!(ppm.abs() < 0.02, "{ion}: {ppm} ppm");
    }
}

/// The two ions of issue #7090: the neutral is M itself, with the acetate taken away and the lost water put back.
#[test]
fn acetate_and_water_loss_give_the_neutral_molecule() {
    // the second set has no O: the ion C6H9N3 keeps none, the neutral has the one it lost
    for (set, ion, mz, formula, neutral) in [
        (
            "C:0-10,H:0-20,O:0-9",
            "[M+CH3COO]-",
            239.077241,
            "C8H15O8",
            "C6H12O6",
        ),
        (
            "C:0-10,H:0-20,O:0-9",
            "[M+H-H2O]+",
            163.060100,
            "C6H11O5",
            "C6H12O6",
        ),
        (
            "C:0-10,H:0-20,N:0-4",
            "[M+H-H2O]+",
            124.086925,
            "C6H10N3",
            "C6H11N3O",
        ),
    ] {
        let o = Opts {
            elements: Some(parse_elements(set).unwrap()),
            ion,
            tol: 2.0,
            ..Opts::default()
        };
        let j: Value = serde_json::from_str(&compose(mz, &o).unwrap()).unwrap();
        let r = &j["results"][0];
        assert_eq!(
            (r["formula"].as_str(), r["neutral"].as_str()),
            (Some(formula), Some(neutral)),
            "{j}"
        );
        assert!(r["delta_ppm"].as_f64().unwrap().abs() < 0.05, "{j}");
    }
}

#[test]
fn the_electron_has_the_right_sign() {
    // an m/z with the electron on the wrong side of the ion is about 6 ppm off at m/z 181 and 179 (2 x 0.55 mDa)
    let (_, plus) = best(181.070665 + 2.0 * ELECTRON, "[M+H]+", 10.0);
    let (_, minus) = best(179.056112 - 2.0 * ELECTRON, "[M-H]-", 10.0);
    assert!(
        (plus.abs() - 2.0 * ELECTRON / 181.07 * 1e6).abs() < 0.1,
        "{plus}"
    );
    assert!(
        (minus.abs() - 2.0 * ELECTRON / 179.06 * 1e6).abs() < 0.1,
        "{minus}"
    );
    // and the error is (observed - theoretical) / theoretical: positive when the typed m/z lies above the candidate (plus), negative below it (minus)
    assert!(plus > 0.0 && minus < 0.0, "{plus} {minus}");
}

/// Study item A3: one sign everywhere. Caffeine [M+H]+ (C8H11N4O2, 195.08765) typed 1 mDa high is +5.13 ppm, as the adduct table reports it.
#[test]
fn the_mass_error_is_observed_minus_theoretical() {
    let o = Opts {
        elements: Some(parse_elements("C:0-8,H:0-12,N:0-4,O:0-2").unwrap()),
        ion: "[M+H]+",
        tol: 10.0,
        max_results: 3,
        ..Opts::default()
    };
    let j: Value = serde_json::from_str(&compose(195.088652, &o).unwrap()).unwrap();
    let r = j["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["formula"] == "C8H11N4O2")
        .expect("caffeine ion");
    let (ppm, mda) = (
        r["delta_ppm"].as_f64().unwrap(),
        r["delta_mda"].as_f64().unwrap(),
    );
    assert!(
        (ppm - 5.13).abs() < 0.05 && (mda - 1.0).abs() < 0.05,
        "{ppm} {mda}"
    );
}

/// An error that rounds to minus zero is written `0`, not `-0` (the bare proton, typed a little below its m/z).
#[test]
fn a_mass_error_of_nothing_is_a_plain_zero() {
    let o = Opts {
        ion: "[M+H]+",
        ..Opts::default()
    };
    let text = compose(1.007276, &o).unwrap();
    assert!(text.contains("\"delta_mda\":0,"), "{text}");
}

/// The isotope pool says how many candidates it scored when it left some out, and stays silent otherwise (synthetic glucose isotopes).
#[test]
fn the_isotope_pool_names_how_many_it_scored() {
    let run = |pool: usize, obs: Vec<(f64, f64)>| -> Value {
        let o = Opts {
            elements: Some(parse_elements("C:0-12,H:0-30,O:0-8,N:0-4,S:0-2,P:0-1").unwrap()),
            tol: 50.0,
            max_results: 2,
            pool,
            obs,
            ..Opts::default()
        };
        serde_json::from_str(&compose(181.070665, &o).unwrap()).unwrap()
    };
    let obs = vec![(181.070665, 100.0), (182.074, 6.7)];
    let cut = run(3, obs.clone());
    let n = cut["n_candidates"].as_i64().unwrap();
    assert!(n > 3, "{cut}");
    assert_eq!(cut["scored"].as_i64(), Some(3), "{cut}");
    assert!(
        run(n as usize, obs)["scored"].is_null(),
        "a pool that holds every candidate is not a cut"
    );
    assert!(
        run(3, vec![])["scored"].is_null(),
        "no observed peaks: nothing is scored, nothing to report"
    );
}

/// A neutral with an odd number of electrons is listed after the others, whatever its score; the ions taken as they are keep the order of the score.
#[test]
fn a_radical_neutral_goes_after_the_others() {
    for (ion, demoted) in [("[M+H]+", true), ("[M]+", false)] {
        let o = Opts {
            elements: Some(parse_elements("C:0-20,H:0-40,N:0-6,O:0-8,S:0-2").unwrap()),
            ion,
            tol: 8.0,
            max_results: 100,
            obs: vec![(285.0790, 100.0), (286.0820, 17.0)],
            ..Opts::default()
        };
        let j: Value = serde_json::from_str(&compose(285.0790, &o).unwrap()).unwrap();
        let rows: Vec<(bool, f64)> = j["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let failed = r["rules_failed"].as_array().unwrap();
                let total = r["score"]["total"].as_f64().unwrap();
                (failed.iter().any(|f| f == "LEWIS"), total)
            })
            .collect();
        let by_score = rows.windows(2).all(|w| w[0].1 >= w[1].1);
        if demoted {
            let first = rows.iter().position(|r| r.0).unwrap();
            assert!(first > 0 && rows[first..].iter().all(|r| r.0), "{rows:?}");
            assert!(rows[first].1 > rows[first - 1].1, "nothing was moved");
            for part in [&rows[..first], &rows[first..]] {
                assert!(part.windows(2).all(|w| w[0].1 >= w[1].1), "{rows:?}");
            }
        } else {
            assert!(by_score, "{ion}: {rows:?}");
        }
    }
}

#[test]
fn non_finite_or_overflowing_mz_and_tol_are_refused() {
    let base = Opts::default();
    for (mz, want) in [
        (f64::NAN, "err.comp.mz"),
        (f64::INFINITY, "err.comp.mz"),
        (f64::NEG_INFINITY, "err.comp.mz"),
        (0.0, "err.comp.mz"),
        (-1.0, "err.comp.mz"),
        (1e20, "err.comp.query"),
        (1e308, "err.comp.query"),
    ] {
        assert_eq!(compose(mz, &base).unwrap_err().key, want, "mz={mz}");
    }
    for tol in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
        let o = Opts {
            tol,
            ..Opts::default()
        };
        assert_eq!(compose(180.0634, &o).unwrap_err().key, "err.comp.query");
    }
    let huge_tol = Opts {
        tol: 1e308,
        ..Opts::default()
    };
    assert_eq!(
        compose(180.0634, &huge_tol).unwrap_err().key,
        "err.comp.query"
    );
    let min_z = Opts {
        z: Some(i32::MIN),
        ..Opts::default()
    };
    assert_eq!(
        compose(180.0634, &min_z).unwrap_err().key,
        "err.comp.charge"
    );
}
