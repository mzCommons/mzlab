use super::{structure_json, Run};
use mzlab_core::json::{parse, Out, Value};

fn row(smiles: &str, formula: &str, mz: &[f64], extra: &str) -> Value {
    let list = |v: &[f64]| {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let rel: Vec<f64> = mz.iter().map(|_| 100.0).collect();
    let text = format!(
        r#"{{"parent":{{"smiles":"{smiles}"}},"change":{{"delta":"-CH2","neutral_formula":"{formula}"{extra}}},"ms2":{{"consensus":{{"mz":[{}],"rel":[{}]}}}}}}"#,
        list(mz),
        list(&rel)
    );
    parse(text.as_bytes()).unwrap()
}

fn run(high: bool, parent: Option<Vec<(f64, f64)>>) -> Run {
    Run {
        high,
        positive: true,
        parent_ms2: parent,
    }
}

fn said(doc: Option<&Value>, r: &Run) -> Value {
    let mut o = Out::default();
    structure_json(&mut o, doc, r);
    parse(o.0.as_bytes()).unwrap()
}

#[test]
fn a_row_without_text_has_no_structure_and_a_run_without_the_parent_says_so() {
    assert!(said(None, &run(true, None)).is_null());
    let doc = row("CN(C)CCc1ccccc1", "C9H13N", &[58.0652, 91.0542], "");
    let v = said(Some(&doc), &run(true, None));
    assert_eq!(v.get("status").unwrap().str(), Some("computed"));
    assert_eq!(v.get("parent_ms2").unwrap().bool(), Some(false));
    let level = v.get("level").unwrap().str().unwrap();
    assert!(["answer", "hypothesis", "none"].contains(&level));
    assert_eq!(
        v.get("detail").unwrap().get("level").unwrap().str(),
        Some(level)
    );
    assert!(v.get("where").is_some());
}

#[test]
fn the_page_cases_come_back_with_the_same_words() {
    let ok = row("CN(C)CCc1ccccc1", "C9H13N", &[58.0652], "");
    let case = |doc: &Value, high: bool| {
        said(Some(doc), &run(high, None))
            .get("why")
            .and_then(Value::str)
            .map(str::to_string)
    };
    assert_eq!(case(&ok, false).as_deref(), Some("unit"));
    assert_eq!(
        case(&row("", "C9H13N", &[58.0], ""), true).as_deref(),
        Some("parent")
    );
    assert_eq!(
        case(&row("CCO", "", &[58.0], ""), true).as_deref(),
        Some("formula")
    );
    assert_eq!(
        case(&row("CCO", "C2H4O", &[58.0], r#","on":"[M+Na]+""#), true).as_deref(),
        Some("ion")
    );
    assert_eq!(
        case(&row("CCO", "C2H4O", &[], ""), true).as_deref(),
        Some("ms2")
    );
}

#[test]
fn a_formula_the_engine_refuses_is_failed_not_a_level() {
    let doc = row("CCO", "not a formula", &[45.03], "");
    assert_eq!(
        said(Some(&doc), &run(true, None)).get("why").unwrap().str(),
        Some("failed")
    );
}
