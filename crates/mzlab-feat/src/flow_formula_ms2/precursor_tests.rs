//! A written precursor that is off its feature: invented features and a spectrum of caffeine, a public molecule.

use mzlab_core::json::{self, Value};

use crate::flow_formula_ms2::ms2_text;

fn run(precursor: &str, rt_s: &str) -> Value {
    let formulas = "{\"format\":\"formulas/1\",\"features\":[{\"id\":\"1\",\"mz\":195.08765,\"rt\":3.0,\"result\":{\"candidates\":[\
                    {\"neutral\":\"C8H10N4O2\",\"score\":0.5}]}}]}";
    let mgf = format!(
        "BEGIN IONS\nSPECTRUMID=a.7\nPEPMASS={precursor}\nCHARGE=1+\nRTINSECONDS={rt_s}\nMSLEVEL=2\n\
         83.0604 2000\n110.0713 5000\n138.0662 9000\n69.0447 1500\n123.0427 800\nEND IONS\n"
    );
    let params = [
        ("ppm_ion".to_string(), Value::Num(5.0)),
        ("ppm_frag".to_string(), Value::Num(10.0)),
        ("max_subformulas".to_string(), Value::Num(3e6)),
    ];
    let text = ms2_text(
        "",
        &params,
        ("a.mgf", mgf.as_bytes()),
        &[formulas.as_bytes()],
    )
    .unwrap();
    json::parse(text.as_bytes()).unwrap()
}

fn spectrum(v: &Value) -> &Value {
    &v.get("spectra").unwrap().arr()[0]
}

#[test]
fn a_precursor_off_its_feature_is_read_at_the_feature_and_says_so() {
    // 10 ppm under the feature
    let v = run("195.08570", "180");
    let s = spectrum(&v);
    assert_eq!(s.get("candidates").unwrap().arr().len(), 1);
    assert_eq!(s.get("feature_mz").and_then(Value::f64), Some(195.08765));
    assert_eq!(s.get("precursor").and_then(Value::f64), Some(195.0857));
}

#[test]
fn an_accurate_precursor_another_time_or_a_far_one_is_read_as_written() {
    let v = run("195.08765", "180");
    assert_eq!(spectrum(&v).get("feature_mz"), None);
    assert_eq!(spectrum(&v).get("candidates").unwrap().arr().len(), 1);
    for (mz, rt) in [("195.08570", "600"), ("195.09500", "180")] {
        let v = run(mz, rt);
        let s = spectrum(&v);
        assert_eq!(s.get("feature_mz"), None);
        assert!(s.get("candidates").unwrap().arr().is_empty(), "{mz} {rt}");
    }
}
