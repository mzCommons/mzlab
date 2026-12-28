//! `glycan/1`: masses against glypy (`tools/glycan_reference.py`), then the cases that decide whether an answer can be trusted: compositions with the same
//! atoms, a mixture of explanations, an ion that is no glycan, a derivatization, a label, a nominal spectrum. All spectra are calculated, none is measured.
#![cfg(feature = "ms2annot")]
#![allow(clippy::unwrap_used)]

use mzlab_core::elements::{mass, parse_formula, ELECTRON};
use mzlab_core::glycan::route;
use serde_json::{json, Value};

fn ask(r: Value) -> Value {
    serde_json::from_str(&route(&r.to_string()).unwrap()).unwrap()
}

fn fails(r: Value) -> &'static str {
    route(&r.to_string()).unwrap_err().key
}

fn names(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect()
}

/// The m/z of a singly charged ion written as its formula.
fn ion(f: &str, z: f64) -> f64 {
    mass(&parse_formula(f).unwrap()) - z * ELECTRON
}

fn peaks(l: &[(&str, f64)], z: f64) -> Value {
    json!(l
        .iter()
        .map(|(f, y)| json!([ion(f, z), y]))
        .collect::<Vec<_>>())
}

#[test]
fn neutral_masses_agree_with_glypy_for_every_derivatization_and_end() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/glycan/masses.json"
    );
    let rows: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let rows = rows.as_array().unwrap();
    assert!(rows.len() > 70);
    for r in rows {
        let want = r["mass"].as_f64().unwrap();
        let residues: Vec<String> = r["counts"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, n)| format!("{k}:{n}"))
            .collect();
        let a = ask(
            json!({"mz": want + 1.007276, "deriv": r["deriv"], "end": r["end"],
            "residues": residues.join(","), "tol": 5}),
        );
        assert_eq!(a["n_found"], 1, "{r}");
        let got = a["candidates"][0]["neutral"].as_f64().unwrap();
        assert!((got - want).abs() < 2e-4, "{r}: {got}");
    }
}

#[test]
fn compositions_with_the_same_atoms_stay_together_without_fragments() {
    // NeuAc + Hex and NeuGc + dHex are C17H27NO13 both
    let a = ask(json!({"mz": ion("C23H40NO19", 1.0), "tol": 5}));
    assert_eq!(a["status"], "ambiguous");
    let n = names(&a["candidates"]);
    assert!(
        n.contains(&"Hex2NeuAc1") && n.contains(&"Hex1dHex1NeuGc1"),
        "{n:?}"
    );
    for c in a["candidates"].as_array().unwrap() {
        assert_eq!(c["composition"]["confidence"], "mass_only");
        assert_eq!(c["structure"]["confidence"], "unresolved");
        assert_eq!(
            c["composition"]["same_formula"].as_array().unwrap().len(),
            a["candidates"].as_array().unwrap().len() - 1
        );
    }
}

#[test]
fn marker_ions_separate_them_and_the_other_stays_listed_with_the_reason() {
    // B ions of NeuAc, of NeuAc-Hex and of Hex, plus the loss of water of NeuAc
    let ms2 = peaks(
        &[
            ("C11H18NO8", 60.0),
            ("C11H16NO7", 100.0),
            ("C17H28NO13", 40.0),
            ("C6H11O5", 30.0),
        ],
        1.0,
    );
    let a = ask(json!({"mz": ion("C23H40NO19", 1.0), "peaks": ms2}));
    assert_eq!(a["status"], "single");
    let c = &a["candidates"][0];
    assert_eq!(c["name"], "Hex2NeuAc1");
    assert_eq!(c["composition"]["confidence"], "fragments");
    assert_eq!(c["composition"]["explained_share"], 1.0);
    assert_eq!(c["structure"]["confidence"], "unresolved");
    let other = a["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "Hex1dHex1NeuGc1")
        .unwrap();
    assert_eq!(other["composition"]["confidence"], "contradicted");
    assert_eq!(other["composition"]["against"][0]["residue"], "NeuAc");
    // the fragment of two sugars is C17H28NO13+ for both: it alone would say nothing
    let two =
        ask(json!({"mz": ion("C23H40NO19", 1.0), "peaks": peaks(&[("C17H28NO13", 100.0)], 1.0)}));
    assert_eq!(two["status"], "ambiguous");
}

#[test]
fn a_label_tells_the_reducing_end_and_the_core_is_counted_only_then() {
    // Hex5HexNAc2 with 2-AB: Y ions HexNAc1, HexNAc2, Hex1..3HexNAc2
    let y = |h: i64, n: i64| {
        let (c, hy, ni, o) = (
            6 * h + 8 * n + 7,
            10 * h + 13 * n + 11,
            n + 2,
            5 * (h + n) + 1,
        );
        format!("C{c}H{hy}N{ni}O{o}")
    };
    let ions: Vec<String> = [(0, 1), (0, 2), (1, 2), (2, 2), (3, 2)]
        .map(|(h, n)| y(h, n))
        .to_vec();
    let list: Vec<(&str, f64)> = ions.iter().map(|f| (f.as_str(), 50.0)).collect();
    let whole = ion(&y(5, 2), 1.0);
    let a = ask(json!({"mz": whole, "end": "2-AB", "peaks": peaks(&list, 1.0)}));
    let c = &a["candidates"][0];
    assert_eq!(c["name"], "Hex5HexNAc2");
    assert_eq!(
        c["structure"]["class_hints"][0],
        json!({"class": "n_glycan_core", "basis": "fragments"})
    );
    assert!(c["fragments"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| f["ion"] == "Y"));
    assert_eq!(c["structure"]["wurcs"], Value::Null);
    // the same glycan without a label: B or Z, C or Y are one formula, so the core is only possible
    let free = ask(json!({"mz": whole - 120.0687}));
    let c = &free["candidates"][0];
    assert_eq!(c["structure"]["class_hints"][0]["basis"], "composition");
    let ms2 = json!({"mz": whole - 120.0687, "peaks": [[ion("C8H14NO5", 1.0), 10.0]]});
    assert!(ask(ms2)["assumptions"]
        .as_array()
        .unwrap()
        .contains(&json!("fragment_end_unknown")));
}

#[test]
fn permethylated_sodium_ions_fragment_with_their_sodium() {
    // Hex2NeuAc1 permethylated: B ion of NeuAc 376.1966 and of NeuAc-Hex with sodium
    let m = 361.17367 + 2.0 * 204.09977 + 46.04186;
    let na = 22.989770 - ELECTRON;
    let ms2 = json!([
        [361.17367 + 14.01565 + na, 100.0],
        [361.17367 + 204.09977 + 14.01565 + na, 80.0],
        [376.1966, 50.0]
    ]);
    let a =
        ask(json!({"mz": m + na, "adducts": ["[M+Na]+"], "deriv": "permethylated", "peaks": ms2}));
    assert_eq!(a["candidates"][0]["name"], "Hex2NeuAc1");
    assert_eq!(a["candidates"][0]["composition"]["explained_peaks"], 3);
}

#[test]
fn permethylated_sialic_acids_give_their_known_pairs_of_ions() {
    // terminal NeuAc 376 and 344, terminal NeuGc 406 and 374 (B ion and its loss of methanol)
    for (n, pair) in [
        ("NeuAc", [376.1966, 344.1704]),
        ("NeuGc", [406.2072, 374.1809]),
    ] {
        let whole =
            if n == "NeuAc" { 361.17367 } else { 391.18424 } + 204.09977 + 46.04186 + 1.007276;
        let a = ask(
            json!({"mz": whole, "deriv": "permethylated", "residues": format!("Hex:0-3,{n}:0-1"),
            "peaks": [[pair[0], 10.0], [pair[1], 9.0]]}),
        );
        assert_eq!(a["ms2"]["markers"], json!([n]));
        assert_eq!(a["candidates"][0]["composition"]["shown"], json!([n]));
    }
}

#[test]
fn sulfate_and_phosphate_differ_by_mass_and_by_their_anions() {
    let (s, p) = ("C6H11O9S", "C6H12O9P");
    let ask_one = |f: &str, small: &[(&str, f64)]| {
        ask(json!({"mz": ion(f, -1.0), "adducts": ["[M-H]-"], "tol": 60,
            "residues": "Hex:0-2,Sulf:0-1,Phos:0-1", "peaks": peaks(small, -1.0)}))
    };
    let a = ask_one(s, &[("HO4S", 100.0), ("SO3", 20.0)]);
    assert_eq!(a["n_found"], 2);
    assert_eq!(a["candidates"][0]["name"], "Hex1Sulf1");
    assert_eq!(
        a["candidates"][1]["composition"]["confidence"],
        "contradicted"
    );
    assert_eq!(
        ask_one(p, &[("H2O4P", 100.0)])["candidates"][0]["name"],
        "Hex1Phos1"
    );
}

#[test]
fn a_sialic_acid_explains_the_hexnac_ions_it_gives_and_one_marker_is_no_contradiction() {
    let hexnac = [("C8H14NO5", 50.0), ("C7H8NO2", 40.0)];
    let a = ask(
        json!({"mz": ion("C23H40NO19", 1.0), "residues": "Hex:0-3,HexNAc:0-3,NeuAc:0-2", "peaks": peaks(&hexnac, 1.0)}),
    );
    let c = &a["candidates"][0];
    assert_eq!(
        (c["name"].as_str(), c["composition"]["confidence"].as_str()),
        (Some("Hex2NeuAc1"), Some("partial"))
    );
    assert_eq!(a["ms2"]["markers"], json!([]));
    // the same two ions exclude a glycan of hexoses only, one of them does not
    let hex3 = |l: &[(&str, f64)]| {
        let a = ask(
            json!({"mz": ion("C18H33O16", 1.0), "residues": "Hex:0-5", "peaks": peaks(l, 1.0)}),
        );
        a["candidates"][0]["composition"]["confidence"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(hex3(&hexnac), "contradicted");
    assert_eq!(hex3(&hexnac[..1]), "mass_only");
}

#[test]
fn no_glycan_is_an_empty_answer_and_not_the_nearest_one() {
    let a = ask(json!({"mz": 301.2162, "peaks": [[150.1, 10.0]]}));
    assert_eq!(
        (a["status"].as_str(), a["n_found"].as_i64()),
        (Some("none"), Some(0))
    );
    // the right composition outside the limits is absent, not replaced
    let b = ask(json!({"mz": ion("C23H40NO19", 1.0), "residues": "Hex:0-12"}));
    assert_eq!(b["status"], "none");
}

#[test]
fn unrelated_peaks_give_no_support_and_nominal_peaks_no_verdict() {
    let mz = ion("C23H40NO19", 1.0);
    let a = ask(json!({"mz": mz, "peaks": [[111.111, 50.0], [222.222, 100.0], [333.333, 70.0]]}));
    assert_eq!(a["candidates"][0]["composition"]["confidence"], "mass_only");
    let b = ask(json!({"mz": mz, "ms2_tol": 300, "ms2_unit": "mda",
        "peaks": [[292.1, 60.0], [274.1, 100.0], [454.2, 40.0], [163.1, 30.0]]}));
    for c in b["candidates"].as_array().unwrap() {
        let k = c["composition"]["confidence"].as_str().unwrap();
        assert!(k == "partial" || k == "mass_only", "{k}");
    }
    assert!(b["assumptions"]
        .as_array()
        .unwrap()
        .contains(&json!("nominal_ms2")));
}

#[test]
fn several_adducts_are_competing_answers() {
    let a = ask(
        json!({"mz": ion("C18H33O16", 1.0), "adducts": ["[M+H]+", "[M+NH4]+", "[M+Na]+", "[M+2H]2+"]}),
    );
    let c = a["candidates"].as_array().unwrap();
    assert!(c
        .iter()
        .any(|c| c["name"] == "Hex3" && c["adduct"] == "[M+H]+"));
    assert!(c
        .iter()
        .all(|c| c["err_ppm"].as_f64().unwrap().abs() <= 5.0));
}

#[test]
fn a_free_native_composition_is_written_as_wurcs() {
    let a = ask(json!({"mz": ion("C20H36NO16", 1.0), "residues": "Hex:0-3,HexNAc:0-2"}));
    let c = &a["candidates"][0];
    assert_eq!(c["name"], "Hex2HexNAc1");
    assert_eq!(c["byonic"], "Hex(2)HexNAc(1)");
    assert_eq!(
        c["structure"]["wurcs"],
        "WURCS=2.0/2,3,2/[uxxxxh_2*NCC/3=O][uxxxxh]/1-2-2/a?|b?|c?}-{a?|b?|c?_a?|b?|c?}-{a?|b?|c?"
    );
}

#[test]
fn a_request_that_is_not_one_is_refused_with_its_key() {
    assert_eq!(fails(json!({})), "err.glycan.query");
    assert_eq!(fails(json!({"mz": -1})), "err.glycan.query");
    assert_eq!(fails(json!({"mz": 500, "max": 0})), "err.glycan.query");
    assert_eq!(
        fails(json!({"mz": 500, "residues": "Hex:3-1"})),
        "err.glycan.residues"
    );
    assert_eq!(
        fails(json!({"mz": 500, "residues": "Xyz:1"})),
        "err.glycan.residues"
    );
    assert_eq!(
        fails(json!({"mz": 500, "adducts": ["[M+H]+", "[M-H]-"]})),
        "err.glycan.adduct"
    );
    assert_eq!(
        fails(json!({"mz": 500, "adducts": ["[2M+H]+"]})),
        "err.glycan.adduct"
    );
    assert_eq!(
        fails(json!({"mz": 500, "deriv": "permethylated", "end": "2-AB"})),
        "err.glycan.deriv"
    );
    assert_eq!(
        fails(json!({"mz": 500, "deriv": "permethylated", "residues": "HexN:1"})),
        "err.glycan.deriv"
    );
}

#[test]
fn a_wide_search_on_a_heavy_ion_ends_and_says_if_it_was_cut() {
    let t = std::time::Instant::now();
    let a = ask(
        json!({"mz": 1500.6, "adducts": ["[M+2H]2+", "[M+3H]3+"], "tol": 50,
        "residues": "Hex:0-20,HexNAc:0-20,dHex:0-20,NeuAc:0-20,NeuGc:0-20,Pent:0-20,HexA:0-20,Kdn:0-20"}),
    );
    assert_eq!(a["truncated"], true);
    assert!(t.elapsed().as_secs() < 30);
}
