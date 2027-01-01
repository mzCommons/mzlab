//! `untargeted::formula_id`: candidate compositions of known molecules ([M+H]+ and a doubly charged ion) whose spectra come from the natural isotope
//! abundances (`tools/formula_id_reference.py`), the choice of the program, the confidence and the JSON `formula_id/1`.
#![cfg(feature = "untargeted")]

use mzlab_feat::untargeted::formula_id::{identify, to_json, ChargeSource, Opts};
use serde_json::Value;

fn cases() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/untargeted/formula_id/casi.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn case(name: &str) -> (Vec<f64>, Vec<f64>, Value) {
    let c = cases().into_iter().find(|c| c["name"] == name).unwrap();
    let v = |k: &str| {
        c[k].as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect::<Vec<f64>>()
    };
    (v("mz"), v("y"), c)
}

#[test]
fn the_true_composition_is_found_and_the_confidences_add_up() {
    for name in [
        "glucose",
        "caffeine",
        "paracetamol",
        "atrazine",
        "bromazepam",
    ] {
        let (mz, y, c) = case(name);
        let r = identify(&mz, &y, mz[0], &Opts::default()).unwrap();
        let want = c["neutral"].as_str().unwrap();
        let at = r
            .candidates
            .iter()
            .position(|k| k.neutral.as_deref() == Some(want));
        assert!(
            at.is_some_and(|i| i < 3),
            "{name}: {want} not in the first 3: {:?}",
            r.candidates.iter().map(|k| &k.formula).collect::<Vec<_>>()
        );
        assert_eq!(r.charge, 1, "{name}");
        assert_eq!(r.charge_source, ChargeSource::Finder, "{name}");
        let sum: f64 = r.candidates.iter().map(|k| k.confidence).sum();
        assert!((sum - 1.0).abs() < 1e-9, "{name}: {sum}");
        // by score, the neutrals that are radicals after the others
        let key = |k: &mzlab_feat::untargeted::formula_id::Candidate| {
            (k.rules_failed.iter().any(|r| r == "LEWIS"), -k.score)
        };
        assert!(
            r.candidates.windows(2).all(|w| key(&w[0]) <= key(&w[1])),
            "{name}"
        );
        assert_eq!(r.chosen, Some(0));
    }
}

#[test]
fn the_heavy_elements_of_the_spectrum_open_their_ranges() {
    for (name, el) in [("atrazine", "Cl"), ("bromazepam", "Br")] {
        let (mz, y, _) = case(name);
        let r = identify(&mz, &y, mz[0], &Opts::default()).unwrap();
        assert!(
            r.elements_found.iter().any(|f| f.symbol == el),
            "{name}: {:?}",
            r.elements_found
        );
        // the element is in the first formula: its isotope peaks are in the pattern
        assert!(
            r.candidates[0].formula.contains(el),
            "{name}: {}",
            r.candidates[0].formula
        );
    }
    // a CHNO molecule finds none
    let (mz, y, _) = case("glucose");
    assert!(identify(&mz, &y, mz[0], &Opts::default())
        .unwrap()
        .elements_found
        .is_empty());
}

#[test]
fn the_finder_decides_the_charge_and_the_formulas_are_those_of_the_ion() {
    let (mz, y, _) = case("peptide_2plus");
    let r = identify(&mz, &y, mz[0], &Opts::default()).unwrap();
    assert_eq!((r.charge, r.charge_source), (2, ChargeSource::Finder));
    assert!(r.charge_probability.is_some_and(|p| p > 0.5));
    let at = r.candidates.iter().position(|k| k.formula == "C34H52N8O9");
    assert!(
        at.is_some_and(|i| i < 3),
        "{:?}",
        r.candidates.iter().map(|k| &k.formula).collect::<Vec<_>>()
    );
}

#[test]
fn the_given_charge_wins_and_without_a_pattern_only_the_mass_ranks() {
    let (mz, y, _) = case("caffeine");
    let given = identify(
        &mz,
        &y,
        mz[0],
        &Opts {
            z: Some(1),
            ..Opts::default()
        },
    )
    .unwrap();
    assert_eq!(given.charge_source, ChargeSource::Given);
    // a lone peak: no pattern, the charge is that of the ion type and the candidates are ranked by their mass error
    let lone = identify(&[195.0877], &[1e6], 195.0877, &Opts::default()).unwrap();
    assert_eq!(
        (lone.charge, lone.charge_source),
        (1, ChargeSource::Assumed)
    );
    assert!(lone.observed.is_empty() && !lone.candidates.is_empty());
    assert!(lone
        .candidates
        .iter()
        .all(|k| k.why.iter().any(|w| w.code == "massOnly")));
    let sum: f64 = lone.candidates.iter().map(|k| k.confidence).sum();
    assert!((sum - 1.0).abs() < 1e-9);
}

#[test]
fn the_explanation_and_the_json_say_why() {
    let (mz, y, _) = case("caffeine");
    let r = identify(&mz, &y, mz[0], &Opts::default()).unwrap();
    let best = &r.candidates[r.chosen.unwrap()];
    for code in ["massError", "rdb", "isotopeFit", "rulesOk"] {
        assert!(best.why.iter().any(|w| w.code == code), "{code}");
    }
    let j: Value = serde_json::from_str(&to_json(&r)).unwrap();
    assert_eq!(j["v"], "formula_id/1");
    assert_eq!(j["charge"]["source"], "finder");
    assert_eq!(j["chosen"], 0);
    assert_eq!(
        j["candidates"].as_array().unwrap().len(),
        r.candidates.len()
    );
    assert!(j["candidates"][0]["why"].as_array().unwrap().len() >= 4);
    assert!(j["observed"].as_array().unwrap().len() >= 2);
    // the alternatives are indexes of the list, never the chosen one
    assert!(j["alternatives"]
        .as_array()
        .unwrap()
        .iter()
        .all(|a| a.as_u64().unwrap() > 0));
}

#[test]
fn bad_input_is_an_error_not_a_panic() {
    let (mz, y, _) = case("caffeine");
    assert!(identify(&mz, &y, -1.0, &Opts::default()).is_err());
    assert!(identify(
        &mz,
        &y,
        mz[0],
        &Opts {
            ion: "[M+X]+".into(),
            ..Opts::default()
        }
    )
    .is_err());
    assert!(identify(
        &mz,
        &y,
        mz[0],
        &Opts {
            elements: Some("Q".into()),
            ..Opts::default()
        }
    )
    .is_err());
    assert!(identify(&[], &[], 195.0877, &Opts::default()).is_ok());
}

#[test]
fn the_options_come_from_json() {
    let o = Opts::from_json(r#"{"ion":"[M-H]-","z":null,"tol_ppm":3,"elements":"C:0-10,H:0-20","nitrogen":"odd","rdb_min":0,"max_results":5}"#).unwrap();
    assert_eq!(
        (o.ion.as_str(), o.z, o.tol_ppm, o.max_results),
        ("[M-H]-", None, 3.0, 5)
    );
    assert_eq!(o.elements.as_deref(), Some("C:0-10,H:0-20"));
    assert_eq!(Opts::from_json("").unwrap().ion, "[M+H]+");
    for bad in [
        r#"{"ion":3}"#,
        r#"{"tol_ppm":0}"#,
        r#"{"max_results":0}"#,
        r#"{"elements":4}"#,
        "{",
    ] {
        assert!(Opts::from_json(bad).is_err(), "{bad}");
    }
}

/// `score_terms` opens the score of every candidate as the weighted mean of its mass and isotope terms, less a term for uncommon element counts: the terms give
/// the value back to 1e-12, the value
/// rounded to 4 decimals is the score shown, and with the option off the text is the one of before.
#[test]
fn score_terms_open_the_combined_score_and_leave_it_unchanged() {
    for name in [
        "glucose",
        "caffeine",
        "paracetamol",
        "atrazine",
        "bromazepam",
    ] {
        let (mz, y, _) = case(name);
        let plain = identify(&mz, &y, mz[0], &Opts::default()).unwrap();
        let on = Opts {
            score_terms: true,
            ..Opts::default()
        };
        let with = identify(&mz, &y, mz[0], &on).unwrap();
        assert!(!to_json(&plain).contains("score_terms"), "{name}");
        assert_eq!(plain.candidates.len(), with.candidates.len(), "{name}");
        for (p, w) in plain.candidates.iter().zip(&with.candidates) {
            assert_eq!(
                (p.score, p.confidence, &p.formula),
                (w.score, w.confidence, &w.formula)
            );
            let t = w.score_terms.as_ref().unwrap();
            assert!(t.residual().abs() < 1e-12, "{name}");
            let mean = t.terms.iter().filter(|x| x.weight > 0.0);
            assert!((mean.map(|x| x.weight).sum::<f64>() - 1.0).abs() < 1e-12);
            // the chlorine of atrazine costs its formula a part of the score, and the record says how much
            if name == "atrazine" && w.formula.contains("Cl") && w.iso_term.is_some() {
                let off = t.terms.iter().find(|x| x.weight < 0.0).unwrap();
                assert_eq!(off.name, "uncommon composition");
                assert!(off.value > 0.0, "{name}: {}", off.value);
            }
            if w.iso_term.is_some() {
                assert_eq!(
                    mzlab_core::jsonround::round(t.value, 4),
                    w.score,
                    "{name}: {} vs {}",
                    t.value,
                    w.score
                );
            }
        }
        let j: Value = serde_json::from_str(&to_json(&with)).unwrap();
        assert_eq!(
            j["candidates"][0]["score_terms"]["formula_ref"],
            "score/composition"
        );
    }
}

/// m/z of the ion `formula` (monoisotopic atoms of C, H, O) with charge `z` of the sign `sign`: the atoms plus (minus) `z` electrons, per charge.
fn ion_mz(c: f64, h: f64, o: f64, z: i32, sign: i32) -> f64 {
    const ELECTRON: f64 = 0.000_548_579_909_46;
    let m = c * 12.0 + h * 1.007_825_032_23 + o * 15.994_914_619_57;
    (m - sign as f64 * z as f64 * ELECTRON) / z as f64
}

/// The exact m/z of the ion C16H26O12 at charge 2 and 3, searched as an anion and as a cation.
#[test]
fn a_multiply_charged_anion_is_searched_with_the_electrons_on_the_right_side() {
    for (z, c, h, o, formula) in [
        (2, 16.0, 26.0, 12.0, "C16H26O12"),
        (3, 24.0, 38.0, 18.0, "C24H38O18"),
    ] {
        for (ion, sign) in [("[M-H]-", -1), ("[M+H]+", 1)] {
            let mz = ion_mz(c, h, o, z, sign);
            let opts = Opts {
                ion: ion.into(),
                z: Some(z),
                elements: Some("C:0-30,H:0-60,O:0-20".into()),
                max_results: 100,
                ..Opts::default()
            };
            // a lone peak: no pattern, the mass term alone ranks
            let r = identify(&[mz], &[1e6], mz, &opts).unwrap();
            let k = r
                .candidates
                .iter()
                .find(|k| k.formula == formula)
                .unwrap_or_else(|| {
                    panic!(
                        "{ion} z={z}: {formula} lost: {:?}",
                        r.candidates.iter().map(|k| &k.formula).collect::<Vec<_>>()
                    )
                });
            assert!(k.error_ppm.abs() < 0.01, "{ion} z={z}: {}", k.error_ppm);
            assert_eq!(k.mass_term, 1.0, "{ion} z={z}");
            // the JSON names the ion that was searched
            let j: Value = serde_json::from_str(&to_json(&r)).unwrap();
            let want = if sign < 0 { "[M]-" } else { "[M]+" };
            assert_eq!(j["ion_searched"], want, "{ion} z={z}");
        }
    }
}

/// Charge 1 is searched as the ion the user set, and its JSON carries no extra key (the bytes of `formula_id/1` do not move).
#[test]
fn a_singly_charged_ion_keeps_its_ion_and_its_bytes() {
    let mz = ion_mz(8.0, 10.0, 6.0, 1, -1) + 1.007_825_032_23;
    let opts = Opts {
        ion: "[M-H]-".into(),
        z: Some(1),
        ..Opts::default()
    };
    let r = identify(&[mz], &[1e6], mz, &opts).unwrap();
    assert!(r
        .candidates
        .iter()
        .any(|k| k.formula == "C8H11O6" || k.neutral.as_deref() == Some("C8H12O6")));
    assert!(!to_json(&r).contains("ion_searched"));
}

/// With the mass alone a radical neutral goes after the others too, and the list is still cut to `max_results` after that.
#[test]
fn a_radical_neutral_goes_last_without_a_pattern() {
    let run = |max_results| {
        let opts = Opts {
            max_results,
            ..Opts::default()
        };
        identify(&[285.0790], &[1e6], 285.0790, &opts).unwrap()
    };
    let radical = |k: &mzlab_feat::untargeted::formula_id::Candidate| {
        k.rules_failed.iter().any(|r| r == "LEWIS")
    };
    let all = run(100).candidates;
    let first = all.iter().position(radical).unwrap();
    assert!(all[first..].iter().all(radical));
    assert!(all[first].mass_term > all[first - 1].mass_term);
    let short = run(3);
    assert_eq!(short.candidates.len(), 3);
    assert_eq!(short.chosen, Some(0));
    for (a, b) in short.candidates.iter().zip(&all) {
        assert_eq!(a.formula, b.formula);
    }
}
