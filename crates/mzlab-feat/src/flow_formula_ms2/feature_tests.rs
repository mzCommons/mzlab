//! `formula.ms2` with `by_feature`: invented features and a spectrum of caffeine, a public molecule.

use mzlab_core::json::{self, Value};

use crate::flow_formula_ms2::ms2_text;

/// Two features with the same two candidates; MS1 prefers the one the fragments do not support.
fn formulas() -> String {
    let feature = |id: &str, mz: f64| {
        format!(
            "{{\"id\":\"{id}\",\"mz\":{mz},\"rt\":3.0,\"result\":{{\"charge\":{{\"value\":1}},\"candidates\":[\
             {{\"neutral\":\"C6H6N6O2\",\"error_ppm\":0.0,\"score\":0.7,\"confidence\":0.6}},\
             {{\"neutral\":\"C8H10N4O2\",\"error_ppm\":0.0,\"score\":0.5,\"confidence\":0.4}}],\
             \"chosen\":0,\"alternatives\":[1]}}}}"
        )
    };
    format!(
        "{{\"format\":\"formulas/1\",\"features\":[{},{}]}}",
        feature("1", 195.08765),
        feature("2", 195.08765)
    )
}

/// Feature 1 has two spectra, the weak one without a fragment of caffeine; feature 2 has none.
fn spectra() -> String {
    let record = |id: &str, peaks: &str| {
        format!(
            "BEGIN IONS\nSPECTRUMID={id}\nPEPMASS=195.0877\nCHARGE=1+\nRTINSECONDS=180\nMSLEVEL=2\n{peaks}END IONS\n"
        )
    };
    record("1", "100.0000 5\n")
        + &record(
            "1",
            "83.0604 2000\n110.0713 5000\n138.0662 9000\n69.0447 1500\n123.0427 800\n",
        )
}

#[test]
fn the_spectrum_of_a_feature_orders_its_formulas_and_a_feature_without_one_keeps_the_ms1_order() {
    let params = [
        ("by_feature".to_string(), Value::Bool(true)),
        ("ppm_ion".to_string(), Value::Num(5.0)),
        ("ppm_frag".to_string(), Value::Num(10.0)),
        ("max_subformulas".to_string(), Value::Num(3e6)),
    ];
    let mgf = spectra();
    let text = ms2_text(
        "",
        &params,
        ("a.mgf", mgf.as_bytes()),
        &[formulas().as_bytes()],
    )
    .unwrap();
    let v = json::parse(text.as_bytes()).unwrap();
    let features = v.get("features").unwrap().arr();
    let of = |k: usize| features[k].get("result").unwrap();
    let first = |k: usize| of(k).get("candidates").unwrap().arr()[0].clone();
    assert_eq!(
        first(0).get("neutral").and_then(Value::str),
        Some("C8H10N4O2"),
        "{text}"
    );
    assert_eq!(first(0).get("ms1_score").and_then(Value::f64), Some(0.5));
    assert!(first(0).get("n_explained").and_then(Value::f64).unwrap() >= 3.0);
    // `chosen` and `alternatives` follow their candidates
    assert_eq!(of(0).get("chosen").and_then(Value::f64), Some(1.0));
    assert_eq!(of(0).get("alternatives").unwrap().arr()[0].f64(), Some(0.0));
    assert_eq!(features[0].get("ms2"), Some(&Value::Bool(true)));
    let p = of(0).get("p_first").and_then(Value::f64).unwrap();
    assert!((0.1..=0.9).contains(&p), "{p}");
    assert_eq!(of(1).get("p_first"), None);
    assert_eq!(
        first(1).get("neutral").and_then(Value::str),
        Some("C6H6N6O2")
    );
    assert_eq!(features[1].get("ms2"), None);
}
