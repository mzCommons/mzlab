//! What an instrument shows of the fine isotope structure (`isoscore::resolve`) and what the formula search measures on it. Reference values: a Gaussian
//! profile computed outside mzLab (IsoSpec isotopologues, 2 µDa grid). Invented ions.

use mzlab_core::composition::{compose, isotope_ratios, parse_elements, Opts};
use mzlab_core::comproute::composition_try;
use mzlab_core::isoscore::{fine_pattern, isotope_score, merge_res, IsoOpts, Peak};
use mzlab_core::routes::Query;
use serde_json::Value;

type Counts = Vec<(String, i64)>;

fn counts(f: &[(&str, i64)]) -> Counts {
    f.iter().map(|(e, k)| (e.to_string(), *k)).collect()
}

fn pattern(n: &Counts, z: i32, r200: f64) -> Vec<Peak> {
    merge_res(fine_pattern(n, z, 0.001).unwrap(), r200)
}

fn score(n: &Counts, z: i32, obs: &[(f64, f64)]) -> f64 {
    let o = IsoOpts {
        r200: 70_000.0,
        sigma_ppm: 3.0,
        sigma_int: 0.1,
        min_rel: 1.0,
        noise_rel: 1.0,
        norm: "fit",
    };
    isotope_score(n, z, obs, &o).unwrap().score
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn weak_lines_between_two_strong_ones_do_not_join_them() {
    // 34S and 13C2 of C13H25N4O3S+ are 11 mDa apart, two widths at R 70 000; 33S13C and 13C15N lie between them
    let n = counts(&[("C", 13), ("H", 25), ("N", 4), ("O", 3), ("S", 1)]);
    let at = |r: f64| -> Vec<Peak> {
        let p = pattern(&n, 1, r);
        p.into_iter()
            .filter(|p| (318.6..319.4).contains(&p.mz))
            .collect()
    };
    let p = at(70_000.0);
    assert_eq!(p.len(), 2);
    for (p, (mz, rel)) in p.iter().zip([(319.16003, 4.53), (319.16977, 1.47)]) {
        assert!((p.mz - mz).abs() < 1e-4, "{} against {mz}", p.mz);
        assert!((p.rel - rel).abs() < 0.03, "{} against {rel}", p.rel);
    }
    let one = at(35_000.0);
    assert_eq!(one.len(), 1);
    assert!((one[0].mz - 319.16075).abs() < 1e-4 && (one[0].rel - 4.94).abs() < 0.03);
}

#[test]
fn the_whole_pattern_of_many_bromines_or_selenium_is_scored() {
    for f in [
        &[("C", 12), ("H", 3), ("Br", 8), ("O", 1)][..],
        &[("C", 14), ("H", 19), ("N", 1), ("Se", 1)],
    ] {
        let n = counts(f);
        let seen: Vec<(f64, f64)> = pattern(&n, 1, 70_000.0)
            .iter()
            .map(|p| (p.mz, p.rel))
            .collect();
        assert!(score(&n, 1, &seen) > 0.99, "{f:?}");
        // the search takes a window wide enough from the raw spectrum
        let main = seen
            .iter()
            .fold((0.0, 0.0), |b, p| if p.1 > b.1 { *p } else { b });
        let mono = if f.iter().any(|(e, _)| *e == "Se") {
            main.0
        } else {
            seen[0].0
        };
        let spec: Vec<String> = seen.iter().map(|p| format!("{}+{}", p.0, p.1)).collect();
        let els: Vec<String> = f.iter().map(|(e, k)| format!("{e}:{k}")).collect();
        let q = format!(
            "mz={mono}&ion=[M]%2B&cent=max&elements={}&spec={}",
            els.join(","),
            spec.join("%0A")
        );
        let j = json(&composition_try(&Query::parse(&q)).unwrap());
        let s = j["results"][0]["iso"]["score"].as_f64().unwrap();
        assert!(s > 0.95, "{f:?}: {s} ({q})");
    }
}

#[test]
fn another_ion_in_a_wide_window_does_not_count() {
    let n = counts(&[("C", 15), ("H", 22), ("N", 1), ("O", 2)]);
    let mut seen: Vec<(f64, f64)> = pattern(&n, 1, 70_000.0)
        .iter()
        .map(|p| (p.mz, p.rel))
        .collect();
    let alone = score(&n, 1, &seen);
    seen.push((seen[0].0 + 9.0, 1e5));
    assert_eq!(score(&n, 1, &seen), alone);
}

#[test]
fn a_label_has_one_mass_and_no_pattern_of_its_own() {
    let plain = pattern(&counts(&[("C", 6), ("H", 13), ("O", 6)]), 1, 0.0);
    let heavy = pattern(&counts(&[("13C", 6), ("H", 13), ("O", 6)]), 1, 0.0);
    assert!((heavy[0].mz - plain[0].mz - 6.0 * 1.00335483507).abs() < 1e-9);
    let m1 = |p: &[Peak]| {
        let near = p.iter().filter(|q| (q.mz - p[0].mz - 1.0).abs() < 0.1);
        near.map(|q| q.rel).sum::<f64>()
    };
    assert!(m1(&plain) > 6.5 && m1(&heavy) < 0.5);
}

#[test]
fn a_doubly_charged_ion_carries_two_protons() {
    // [M+2H]2+ of an invented C20H25N3O
    let mz = (20.0 * 12.0 + 27.0 * 1.00782503223 + 3.0 * 14.00307400443 + 15.99491461957
        - 2.0 * 0.000548579909)
        / 2.0;
    let o = Opts {
        elements: Some(parse_elements("C:0-30,H:0-60,N:0-4,O:0-3").unwrap()),
        ion: "[M+H]+",
        z: Some(2),
        tol: 1.0,
        max_results: 50,
        ..Opts::default()
    };
    let j = json(&compose(mz, &o).unwrap());
    let r = j["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["formula"] == "C20H27N3O")
        .expect("the ion");
    assert_eq!(r["neutral"], "C20H25N3O");
    assert_eq!(r["rdb"], 10.0);
    assert!(r["rules_failed"].as_array().unwrap().is_empty(), "{r}");
}

#[test]
fn the_ratios_count_every_element_from_the_main_ion() {
    // 80Se: 82Se / 80Se = 0.0873 / 0.4961, plus the carbons; 64Zn: 66Zn / 64Zn = 0.2773 / 0.4917
    let (m1, m2) = isotope_ratios(&counts(&[("C", 12), ("H", 10), ("Se", 1)]));
    assert!(
        (m1 - 0.1306).abs() < 5e-4 && (m2 - 0.1831).abs() < 5e-4,
        "{m1} {m2}"
    );
    let (_, m2) = isotope_ratios(&counts(&[("C", 4), ("H", 6), ("O", 4), ("Zn", 1)]));
    assert!((m2 - 0.573).abs() < 1e-3, "{m2}");
}

#[test]
fn m2_is_measured_where_chlorine_and_the_charge_put_it() {
    let n = counts(&[("C", 14), ("H", 15), ("Cl", 1), ("N", 2), ("O", 1)]);
    let (t1, t2) = isotope_ratios(&n);
    for z in [1, 2] {
        let p = pattern(&n, z, 70_000.0);
        let spec: Vec<String> = p.iter().map(|p| format!("{}+{}", p.mz, p.rel)).collect();
        let q = format!(
            "mz={}&z={z}&ion=[M]%2B&cent=max&elements=C:14,H:15,Cl:1,N:2,O:1&spec={}",
            p[0].mz,
            spec.join("%0A")
        );
        let j = json(&composition_try(&Query::parse(&q)).unwrap());
        for (k, t) in [("m1", t1), ("m2", t2)] {
            let v = j["prep"][k].as_f64().unwrap_or_default();
            assert!((v / t - 1.0).abs() < 0.06, "z {z} {k}: {v} against {t}");
        }
    }
}
