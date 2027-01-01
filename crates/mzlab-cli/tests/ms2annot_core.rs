//! (Lives in mzlab-cli, which turns the `ms2annot` feature on, so that the CI runs it.) `ms2-annot/1`: formulas of MS2 peaks as sub-formulas of the precursor, losses against the precursor or a picked peak, and the cuts that keep noise
//! out. Spectra are invented: each peak is the exact m/z of a formula of an amino-acid-like precursor C9H11NO2 [M+H]+ plus a small error.

use mzlab_core::composition::annot_route::route;
use mzlab_core::elements::{mass, parse_formula, ELECTRON};
use mzlab_core::json::{parse, Value};

/// The m/z of a singly charged cation formula.
fn mz(f: &str) -> f64 {
    mass(&parse_formula(f).unwrap()) - ELECTRON
}

fn doc(req: &str) -> Value {
    parse(route(req).unwrap().as_bytes()).unwrap()
}

/// Request with the peaks of the formulas (+1 ppm) at the given intensities and extra keys.
fn request(peaks: &[(&str, f64)], extra: &str) -> String {
    let p: Vec<String> = peaks
        .iter()
        .map(|(f, y)| format!("[{},{}]", mz(f) * (1.0 + 1e-6), y))
        .collect();
    format!(
        r#"{{"formula":"C9H11NO2","adduct":"[M+H]+","peaks":[{}]{}}}"#,
        p.join(","),
        extra
    )
}

fn cand(d: &Value, peak: usize) -> &Value {
    d.get("peaks")
        .unwrap()
        .at(peak)
        .unwrap()
        .get("cands")
        .unwrap()
        .at(0)
        .unwrap_or(&Value::Null)
}

#[test]
fn each_peak_gets_its_subformula_and_the_loss_from_the_precursor() {
    let d = doc(&request(
        &[
            ("C9H12NO2", 100.0),
            ("C9H9O2", 400.0),
            ("C8H10N", 1000.0),
            ("C8H7", 300.0),
        ],
        "",
    ));
    assert_eq!(
        d.get("precursor").unwrap().get("ion").unwrap().str(),
        Some("C9H12NO2")
    );
    for (i, (f, loss)) in [
        ("C9H12NO2", None),
        ("C9H9O2", Some("H3N")),
        ("C8H10N", Some("CH2O2")),
        ("C8H7", Some("CH5NO2")),
    ]
    .iter()
    .enumerate()
    {
        let c = cand(&d, i);
        assert_eq!(c.get("formula").unwrap().str(), Some(*f), "peak {i}");
        assert!(c.get("err_ppm").unwrap().f64().unwrap().abs() < 1.1);
        let l = c.get("loss").unwrap();
        assert_eq!(l.get("formula").and_then(Value::str), *loss, "peak {i}");
    }
    assert_eq!(
        cand(&d, 1)
            .get("loss")
            .unwrap()
            .get("known")
            .unwrap()
            .bool(),
        Some(true)
    );
    assert_eq!(
        cand(&d, 2)
            .get("loss")
            .unwrap()
            .get("known")
            .unwrap()
            .bool(),
        Some(true)
    );
    assert_eq!(
        cand(&d, 3)
            .get("loss")
            .unwrap()
            .get("known")
            .unwrap()
            .bool(),
        Some(false)
    );
    assert_eq!(
        d.get("counts").unwrap().get("assigned").unwrap().f64(),
        Some(4.0)
    );
}

#[test]
fn a_formula_can_never_use_an_atom_the_precursor_lacks() {
    // 91.5 has a mass defect no CHNO ion has, and a fragment can use no atom the precursor lacks: no candidate and no label
    let sulfur = mz("C5H5S");
    let d = doc(&format!(
        r#"{{"formula":"C9H11NO2","peaks":[[77.0386,50],[91.5,40],[120.0808,500],[{sulfur},10]]}}"#
    ));
    let st = |i: usize| {
        d.get("peaks")
            .unwrap()
            .at(i)
            .unwrap()
            .get("status")
            .unwrap()
            .str()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        (
            st(0).as_str(),
            st(1).as_str(),
            st(2).as_str(),
            st(3).as_str()
        ),
        ("ok", "unassigned", "ok", "unassigned")
    );
    assert_eq!(cand(&d, 0).get("formula").unwrap().str(), Some("C6H5"));
}

#[test]
fn noise_cuts_and_constraints_keep_peaks_without_a_formula() {
    let req = request(
        &[("C8H10N", 1000.0), ("C8H7", 300.0), ("C7H7", 8.0)],
        r#","sn":3,"minrel":2"#,
    );
    let d = doc(&req);
    let st = |i: usize| {
        d.get("peaks")
            .unwrap()
            .at(i)
            .unwrap()
            .get("status")
            .unwrap()
            .str()
            .unwrap()
            .to_string()
    };
    assert_eq!(st(2), "noise");
    assert!(d
        .get("peaks")
        .unwrap()
        .at(2)
        .unwrap()
        .get("cands")
        .unwrap()
        .arr()
        .is_empty());
    // element ranges: no oxygen and at most 8 carbons leaves C8H7 out of reach of C9 oxygen-bearing ions only
    let d = doc(&request(
        &[("C9H9O2", 100.0), ("C8H10N", 100.0)],
        r#","elements":"O:0-0""#,
    ));
    assert_eq!(
        d.get("peaks")
            .unwrap()
            .at(0)
            .unwrap()
            .get("status")
            .unwrap()
            .str(),
        Some("unassigned")
    );
    assert_eq!(
        d.get("peaks")
            .unwrap()
            .at(1)
            .unwrap()
            .get("status")
            .unwrap()
            .str(),
        Some("ok")
    );
    // electron parity: C8H10N+ is even-electron, the odd-electron ion C8H9N+. is not wanted with ee=even
    let d = doc(&request(&[("C8H9N", 100.0)], r#","ee":"even""#));
    assert_eq!(
        d.get("peaks")
            .unwrap()
            .at(0)
            .unwrap()
            .get("status")
            .unwrap()
            .str(),
        Some("unassigned")
    );
    let d = doc(&request(&[("C8H9N", 100.0)], r#","ee":"odd""#));
    assert_eq!(cand(&d, 0).get("ee").unwrap().bool(), Some(false));
}

#[test]
fn any_peak_can_be_the_reference_of_the_losses() {
    let peaks = [
        ("C9H12NO2", 100.0),
        ("C8H10N", 1000.0),
        ("C8H7", 300.0),
        ("C6H5", 50.0),
    ];
    let d = doc(&request(&peaks, r#","ref":{"index":1}"#));
    assert_eq!(
        d.get("ref").unwrap().get("kind").unwrap().str(),
        Some("peak")
    );
    assert_eq!(
        d.get("ref").unwrap().get("formula").unwrap().str(),
        Some("C8H10N")
    );
    // C8H7 loses NH3 from the reference; the precursor and the reference itself carry no loss
    assert_eq!(
        cand(&d, 2)
            .get("loss")
            .unwrap()
            .get("formula")
            .unwrap()
            .str(),
        Some("H3N")
    );
    assert!(cand(&d, 0).get("loss").unwrap().is_null());
    assert!(cand(&d, 1).get("loss").unwrap().is_null());
    assert_eq!(
        cand(&d, 3)
            .get("loss")
            .unwrap()
            .get("formula")
            .unwrap()
            .str(),
        Some("C2H5N")
    );
    // by m/z, the same reference
    let m = mz("C8H10N");
    let e = doc(&request(&peaks, &format!(r#","ref":{{"mz":{m}}}"#)));
    assert_eq!(e.get("ref").unwrap().get("index").unwrap().f64(), Some(1.0));
}

#[test]
fn the_answer_is_deterministic_and_the_key_follows_the_request() {
    let a = request(&[("C8H10N", 1000.0)], "");
    assert_eq!(route(&a).unwrap(), route(&a).unwrap());
    let k = |r: &str| doc(r).get("key").unwrap().str().unwrap().to_string();
    assert_eq!(k(&a), k(&a));
    assert_ne!(k(&a), k(&request(&[("C8H10N", 1000.0)], r#","tol":2"#)));
    assert!(route(&a.replace("}", r#","tag":{"scan":7}}"#))
        .unwrap()
        .contains(r#""tag":{"scan":7}"#));
}

#[test]
fn bad_requests_are_named_errors() {
    for bad in [
        r#"{"formula":"C9H11NO2","peaks":[[1,2],[3]]}"#,
        r#"{"peaks":[]}"#,
        r#"{"formula":"Xx9","peaks":[]}"#,
        "not json",
        r#"{"formula":"C9H11NO2","peaks":[],"ee":"x"}"#,
    ] {
        assert!(route(bad).is_err(), "{bad}");
    }
    let e = route(&request(&[("C8H10N", 1.0)], r#","ref":{"index":9}"#)).unwrap_err();
    assert_eq!(e.key, "err.ms2annot.ref");
}

#[test]
fn malformed_requests_are_errors_not_empty_answers() {
    for bad in [
        r#"{"formula":"C2H6","peaks":{}}"#,
        r#"{"formula":"C2H6","peaks":[[30.0,1e999]]}"#,
        r#"{"formula":"C2H6","peaks":[[30.0,1]],"tol":"x"}"#,
        r#"{"formula":"C2H6","peaks":[[30.0,1]],"dbe":[0,"bad"]}"#,
    ] {
        assert!(route(bad).is_err(), "{bad}");
    }
    assert!(route(r#"{"formula":"C2H6","peaks":[]}"#).is_ok());
}

#[test]
fn an_adduct_in_the_formula_text_is_kept_without_the_default() {
    let out = route(r#"{"formula":"C2H6 [M-H]-","peaks":[[29.039,100]]}"#).unwrap();
    assert!(out.contains(r#""adduct":"[M-H]-""#), "{out}");
}

#[test]
fn a_minimum_the_precursor_cannot_supply_leaves_no_candidate() {
    let p = format!("{}", mz("C2H5"));
    for elements in ["C:3-4", "N:1"] {
        let r = format!(r#"{{"formula":"C2H6","peaks":[[{p},100]],"elements":"{elements}"}}"#);
        let d = doc(&r);
        let peak = d.get("peaks").unwrap().at(0).unwrap();
        assert_eq!(
            peak.get("status").unwrap().str(),
            Some("unassigned"),
            "{elements}"
        );
    }
}

#[test]
fn an_absurd_precursor_answers_at_once() {
    let t = std::time::Instant::now();
    let d = doc(r#"{"formula":"C1000000000H2","adduct":"[M]+","peaks":[[10.0,100]]}"#);
    assert!(t.elapsed().as_secs() < 5);
    let peak = d.get("peaks").unwrap().at(0).unwrap();
    assert_eq!(peak.get("status").unwrap().str(), Some("unassigned"));
}

#[test]
fn counts_indices_and_odd_text_are_checked_before_use() {
    for bad in [
        r#"{"formula":"C2H6","peaks":[],"max":0}"#,
        r#"{"formula":"C2H6","peaks":[],"max":2.5}"#,
        r#"{"formula":"C2H6","peaks":[[30.0,1],[31.0,1]],"ref":{"index":0.9}}"#,
        "{\"formula\":\"C2H6\",\"adduct\":\"[M+H]\u{e9}\",\"peaks\":[]}",
        "{\"formula\":\"C2H6 [M+H]\u{e9}\",\"peaks\":[]}",
    ] {
        assert!(route(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_huge_count_does_not_overflow_the_dbe() {
    // It must come back (an answer or a named error), not panic on the arithmetic.
    let _ = route(r#"{"formula":"C4611686018427387903","adduct":"[M]+","peaks":[]}"#);
}

#[test]
fn a_formula_at_the_edge_of_the_window_is_kept() {
    let p = mz("OH") * (1.0 + 1e-9);
    let d = doc(&format!(
        r#"{{"formula":"OH","adduct":"[M]+","peaks":[[{p},100]]}}"#
    ));
    let peak = d.get("peaks").unwrap().at(0).unwrap();
    assert_eq!(peak.get("status").unwrap().str(), Some("ok"));
}

#[test]
fn a_lower_peak_always_has_its_mass_difference() {
    let d = doc(
        r#"{"formula":"C2H6","peaks":[[30,1],[29.9,1]],"ref":{"index":0},"tol":300,"unit":"mda"}"#,
    );
    let second = d.get("peaks").unwrap().at(1).unwrap();
    assert!(second.get("delta").unwrap().f64().is_some());
}

#[test]
fn a_hydrate_with_a_middle_dot_is_still_a_formula() {
    assert!(route("{\"formula\":\"C2H6\u{b7}H2O\",\"peaks\":[]}").is_ok());
}

#[test]
fn a_spent_request_budget_leaves_the_later_peaks_truncated() {
    use mzlab_core::composition::annot::{annotate_within, Ion, Opts, Parity, Status};
    let ion = Ion {
        counts: parse_formula("C9H11NO2").unwrap(),
        z: 1,
        neutral: "C9H11NO2".into(),
        adduct: "[M+H]+".into(),
    };
    let o = Opts {
        tol: 5.0,
        ppm: true,
        dbe: (-0.5, 100.0),
        parity: Parity::All,
        limits: Vec::new(),
        sn: 0.0,
        minrel: 0.0,
        max: 5,
    };
    let peaks = [(mz("C8H8NO"), 10.0), (mz("C7H7"), 5.0)];
    let full = annotate_within(&ion, &peaks, &o, 100_000_000);
    assert!(full.iter().all(|p| p.status == Status::Ok && !p.truncated));
    let none = annotate_within(&ion, &peaks, &o, 0);
    assert!(none.iter().all(|p| p.truncated && p.cands.is_empty()));
}

/// A precursor C20H30N4O2 [M+2H]2+ with one fragment of each charge; [C7H7]+ has the m/z of [C14H14]2+.
fn doubly(peaks: &[f64], extra: &str) -> Value {
    let p: Vec<String> = peaks.iter().map(|m| format!("[{m},100]")).collect();
    doc(&format!(
        r#"{{"formula":"C20H30N4O2","adduct":"[M+2H]2+","peaks":[{}]{extra}}}"#,
        p.join(",")
    ))
}

#[test]
fn a_fragment_of_a_doubly_charged_ion_can_carry_one_charge() {
    let whole = mass(&parse_formula("C20H32N4O2").unwrap()) / 2.0 - ELECTRON;
    let d = doubly(&[mz("C7H7"), whole], "");
    let cands = d.get("peaks").unwrap().at(0).unwrap().get("cands").unwrap();
    let read: Vec<(String, f64)> = (0..2)
        .map(|k| {
            let c = cands.at(k).unwrap();
            let z = c.get("charge").unwrap().f64().unwrap();
            (c.get("formula").unwrap().str().unwrap().to_string(), z)
        })
        .collect();
    assert_eq!(read, [("C7H7".into(), 1.0), ("C14H14".into(), 2.0)]);
    // the two readings differ in charge, so there is no one mass difference and only the 2+ reading has a neutral loss
    let first = d.get("peaks").unwrap().at(0).unwrap();
    assert!(first.get("delta").unwrap().is_null());
    assert!(cands.at(0).unwrap().get("loss").unwrap().is_null());
    assert!(!cands.at(1).unwrap().get("loss").unwrap().is_null());
    assert_eq!(cand(&d, 1).get("charge").unwrap().f64(), Some(2.0));
}

#[test]
fn losses_against_a_singly_charged_peak_are_between_singly_charged_ions() {
    for extra in [
        r#","ref":{"index":0},"elements":"C:0-8""#,
        r#","ref":{"index":0},"ref_formula":"C8H11""#,
    ] {
        let d = doubly(&[mz("C8H11"), mz("C6H5")], extra);
        let second = d.get("peaks").unwrap().at(1).unwrap();
        let c = second.get("cands").unwrap().at(0).unwrap();
        assert_eq!(c.get("formula").unwrap().str(), Some("C6H5"));
        let loss = c.get("loss").unwrap().get("formula").unwrap().str();
        assert_eq!(loss, Some("C2H6"), "{extra}");
    }
}

#[test]
fn a_singly_charged_precursor_says_no_charge_per_candidate() {
    let d = doc(&request(&[("C8H10N", 100.0)], ""));
    assert!(cand(&d, 0).get("charge").is_none());
}

fn precursor(adduct: &str) -> Result<(String, f64), String> {
    let r = format!(r#"{{"formula":"C9H11NO2","adduct":"{adduct}","peaks":[]}}"#);
    let d = parse(route(&r).map_err(|e| e.key.to_string())?.as_bytes()).unwrap();
    let p = d.get("precursor").unwrap();
    Ok((
        p.get("ion").unwrap().str().unwrap().to_string(),
        p.get("mz").unwrap().f64().unwrap(),
    ))
}

#[test]
fn an_adduct_outside_the_catalogue_is_read_by_its_terms() {
    for (adduct, ion) in [
        ("[M+FA-H]-", "C10H12NO4"),
        ("[M+H-2H2O]+", "C9H8N"),
        ("[M-H2O+H]+", "C9H10NO"),
        ("[M+2Na]2+", "C9H11NNa2O2"),
        ("[2M+NH4]+", "C18H26N3O4"),
        ("[M-CH3]-", "C8H8NO2"),
    ] {
        assert_eq!(precursor(adduct).unwrap().0, ion, "{adduct}");
    }
    // the same ion as the catalogue name
    assert_eq!(precursor("[M+FA-H]-"), precursor("[M+HCOO]-"));
    // a radical anion by the notation, formate for some programs: not guessed
    for adduct in ["[M+FA]-", "[M+XYZ]+", "M+H", "[M-C20]+"] {
        assert!(precursor(adduct).is_err(), "{adduct}");
    }
}

#[test]
fn a_sulfur_with_five_fluorines_passes_the_default_dbe_window() {
    let anion = |f: &str| mass(&parse_formula(f).unwrap()) + ELECTRON;
    let d = doc(&format!(
        r#"{{"formula":"C7H5F5O2S","adduct":"[M-H]-","peaks":[[{},1000],[{},100]]}}"#,
        anion("F5S"),
        anion("OF5S")
    ));
    for (i, f) in ["F5S", "F5OS"].into_iter().enumerate() {
        assert_eq!(cand(&d, i).get("formula").unwrap().str(), Some(f));
        assert_eq!(cand(&d, i).get("dbe").unwrap().f64(), Some(-1.5));
    }
    // no other formula comes in with them: fewer fluorines, more than one oxygen, or another element beside S, O and F
    for f in ["F3S", "F5O2S", "F5O3S", "H3F5OS"] {
        let d = doc(&format!(
            r#"{{"formula":"C7H5F5O4S","adduct":"[M-H]-","peaks":[[{},1000]],"dbe":[0,100]}}"#,
            anion(f)
        ));
        let got = cand(&d, 0).get("formula").and_then(Value::str);
        assert_ne!(got, Some(f));
    }
}

#[test]
fn a_permanent_dication_is_annotated() {
    assert_eq!(precursor("[M]2+").unwrap().0, "C9H11NO2");
}
