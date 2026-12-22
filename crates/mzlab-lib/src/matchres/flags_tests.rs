//! Tests of `flags.rs`: the request, the adduct and in-source checks, the blank ratio.

use super::*;

fn p(mz: &[f64], it: &[f64]) -> Peaks {
    Peaks {
        mz: mz.to_vec(),
        it: it.to_vec(),
    }
}

#[test]
fn the_request_needs_the_switch_and_equal_lists() {
    let on = serde_json::json!({"flags": true, "ms1": {"mz": [1.0], "it": [2.0]}});
    assert!(matches!(
        parse(&on),
        Some(Ok(Req {
            ms1: Some(_),
            blank: None
        }))
    ));
    assert!(parse(&serde_json::json!({"ms1": {"mz": [1.0], "it": [2.0]}})).is_none());
    let bad = serde_json::json!({"flags": true, "blank": {"mz": [1.0, 2.0], "it": [2.0]}});
    assert_eq!(parse(&bad), Some(Err("blank")));
}

#[test]
fn a_sodium_ion_of_the_same_mass_co_elutes() {
    let neutral = 300.1;
    let prec = neutral + PROTON;
    let ms1 = p(
        &[prec, neutral + ATOM_NA - ELECTRON, 500.0],
        &[1000.0, 400.0, 3.0],
    );
    let a = adducts(&ms1, "[M+H]+", (prec, prec), 1, Tol::Ppm(10.0));
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].label, "[M+Na]+");
    assert!((a[0].value.unwrap() - 0.4).abs() < 1e-9);
}

#[test]
fn a_water_adduct_above_the_precursor_is_an_in_source_candidate() {
    let ms1 = p(&[250.0, 268.010565], &[10.0, 1000.0]);
    let a = in_source(&ms1, 250.0, Tol::Ppm(10.0));
    assert_eq!((a.len(), a[0].label.as_str()), (1, "H2O"));
    // a peak at the noise level does not count
    assert!(in_source(
        &p(&[250.0, 268.010565], &[1000.0, 1.0]),
        250.0,
        Tol::Ppm(10.0)
    )
    .is_empty());
}

#[test]
fn the_blank_gives_its_ratio_to_the_sample() {
    let b = p(&[301.1073], &[50.0]);
    let s = p(&[301.1073], &[1000.0]);
    let i = blank(&b, Some(&s), 301.1073, Tol::Ppm(10.0)).unwrap();
    assert!((i.value.unwrap() - 0.05).abs() < 1e-9);
    assert!(blank(&b, None, 400.0, Tol::Ppm(10.0)).is_none());
    assert_eq!(blank(&b, None, 301.1073, Tol::Da(0.5)).unwrap().value, None);
}

#[test]
fn an_adduct_is_known_in_every_spelling_or_not_guessed() {
    let is = |n: &str, pol| adduct_of(n, pol).map(|i| ADDUCTS[i].0);
    for n in ["[M+Na]+", "M+Na", "[M+Na]1+", " [M+Na]+ "] {
        assert_eq!(is(n, 1), Some("[M+Na]+"), "{n}");
    }
    assert_eq!(is("[M+FA-H]-", -1), Some("[M+HCOO]-"));
    assert_eq!((is("", 1), is("", -1)), (Some("[M+H]+"), Some("[M-H]-")));
    // no adduct and no polarity: the ion is not known
    assert_eq!(is("", 0), None);
    // another mass than the default ion: nothing to compare, instead of a wrong neutral mass
    assert_eq!((is("[M-H2O+H]+", 1), is("[M+2Na]2+", 1)), (None, None));
}
