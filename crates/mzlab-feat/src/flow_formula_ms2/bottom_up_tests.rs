//! The wider search of `formula.ms2`: an invented molecule with fluorine, which the MS1 list cannot hold.

use mzlab_core::json::{self, Value};

use crate::flow_formula_ms2::ms2_text;

/// One feature of C10H9F3N2O as [M+H]+ whose MS1 list holds one formula without fluorine.
fn formulas(extra: &str) -> String {
    format!(
        "{{\"format\":\"formulas/1\",\"features\":[{{\"id\":\"1\",\"mz\":231.074,\"rt\":3.0,\"ion\":\"[M+H]+\"{extra},\
         \"result\":{{\"charge\":{{\"value\":1}},\"candidates\":[{{\"neutral\":\"C8H10N2O6\",\"formula\":\"C8H11N2O6+\",\
         \"error_ppm\":-3.0,\"score\":0.5,\"confidence\":1.0}}],\"chosen\":0,\"alternatives\":[]}}}}]}}"
    )
}

fn spectrum(peaks: &[&str]) -> String {
    let lines: String = peaks.iter().map(|p| format!("{p}\n")).collect();
    format!("BEGIN IONS\nSPECTRUMID=1\nPEPMASS=231.074\nCHARGE=1+\nRTINSECONDS=180\nMSLEVEL=2\n{lines}END IONS\n")
}

const PEAKS: [&str; 6] = [
    "213.0634 9000",
    "203.0791 4000",
    "174.0525 5000",
    "172.0369 3000",
    "145.0260 8000",
    "129.0385 1000",
];

fn run(formulas: &str, spectrum: &str) -> Vec<Value> {
    let params = [
        ("by_feature".to_string(), Value::Bool(true)),
        ("ppm_ion".to_string(), Value::Num(5.0)),
        ("ppm_frag".to_string(), Value::Num(10.0)),
        ("max_subformulas".to_string(), Value::Num(3e6)),
    ];
    let text = ms2_text(
        "",
        &params,
        ("a.mgf", spectrum.as_bytes()),
        &[formulas.as_bytes()],
    )
    .unwrap();
    let v = json::parse(text.as_bytes()).unwrap();
    let result = v.get("features").unwrap().arr()[0].get("result").unwrap();
    result.get("candidates").unwrap().arr().to_vec()
}

fn neutral(c: &Value) -> &str {
    c.get("neutral").and_then(Value::str).unwrap()
}

#[test]
fn a_formula_with_fluorine_comes_from_the_fragments() {
    let list = run(&formulas(""), &spectrum(&PEAKS));
    let at = list.iter().position(|c| neutral(c) == "C10H9F3N2O");
    let found = &list[at.expect("the right formula is listed")];
    assert!(at < Some(3), "{at:?}");
    assert_eq!(found.get("from").and_then(Value::str), Some("ms2"));
    assert!(list.len() <= super::LISTED);
    // the formula of the MS1 list stays, without the mark
    let old = list.iter().find(|c| neutral(c) == "C8H10N2O6").unwrap();
    assert_eq!(old.get("from"), None);
}

#[test]
fn few_fragments_add_nothing() {
    let list = run(&formulas(""), &spectrum(&PEAKS[..4]));
    assert_eq!(list.len(), 1);
}

#[test]
fn the_elements_the_user_wrote_bound_the_wider_search() {
    let limits = ",\"elements\":\"C:0-20,H:0-40,N:0-4,O:0-8\"";
    let list = run(&formulas(limits), &spectrum(&PEAKS));
    assert!(list.iter().all(|c| !neutral(c).contains('F')), "{list:?}");
}
