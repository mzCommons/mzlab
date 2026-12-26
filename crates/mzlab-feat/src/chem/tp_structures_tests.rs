//! `tp-structures/1` on invented spectra: masses computed from the pieces of two small structures.

use super::*;

const PARENT: &str = "O=C(c1ccccc1)NCc1ccncc1";
const PARENT_MS2: &str = "[[105.0335,100],[93.0573,40],[77.0386,60],[92.0495,30]]";
const MOVED: &str = "[[121.0284,100],[93.0335,50],[93.0573,40],[92.0495,30]]";

fn ask(rest: &str) -> Value {
    let t = structures_json(&format!("{{\"smiles\":\"{PARENT}\",{rest}}}")).unwrap();
    json::parse(t.as_bytes()).unwrap()
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::str).unwrap()
}

#[test]
fn the_change_and_the_formula_ask_the_same_thing() {
    let rest = format!("\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}");
    let a = ask(&format!("\"change\":\"+O\",{rest}"));
    let b = ask(&format!("\"product\":\"C13H12N2O2\",{rest}"));
    assert_eq!(a, b);
    assert_eq!(text(&a, "answer"), "zone");
    let zone = a.get("zone").unwrap();
    assert!(zone.get("probability").and_then(Value::f64).unwrap() >= 0.9);
    let p: Vec<f64> = a
        .get("structures")
        .unwrap()
        .arr()
        .iter()
        .map(|s| s.get("probability").and_then(Value::f64).unwrap())
        .collect();
    assert!(p.windows(2).all(|w| w[0] >= w[1]));
    assert!((p.iter().sum::<f64>() - 1.0).abs() < 1e-3);
}

#[test]
fn the_evidence_names_the_peak_that_moved() {
    let a = ask(&format!(
        "\"change\":\"+O\",\"ms2\":{MOVED},\"parent_ms2\":{PARENT_MS2}"
    ));
    let e = a.get("evidence").unwrap().arr();
    assert!(!e.is_empty() && e.len() <= EVIDENCE);
    let mz = |x: &Value| x.get("mz").and_then(Value::f64).unwrap();
    let shifted = e.iter().find(|x| mz(x) == 121.0284).unwrap();
    assert_eq!(text(shifted, "of"), "product");
    assert!(shifted.get("log_odds").and_then(Value::f64).unwrap() > 0.0);
}

#[test]
fn without_spectra_the_list_is_there_and_nothing_is_said() {
    let a = ask("\"change\":\"+O\"");
    assert_eq!(text(&a, "answer"), "open");
    assert!(a.get("structures").unwrap().arr().len() > 5);
    assert!(a.get("evidence").unwrap().arr().is_empty());
}

#[test]
fn a_change_with_no_structure_says_why() {
    let a = ask("\"change\":\"+C9H9\"");
    assert_eq!((text(&a, "answer"), text(&a, "reason")), ("none", "change"));
    let b = ask("\"product\":\"C12H10N2O\"");
    assert_eq!((text(&b, "answer"), text(&b, "reason")), ("none", "site"));
}

#[test]
fn a_request_that_cannot_be_read_is_refused() {
    let key = |t: &str| structures_json(t).unwrap_err().key;
    for t in [
        "{",
        "{}",
        r#"{"smiles":"CCO"}"#,
        r#"{"smiles":"CCO","change":"+O","product":"C2H6O2"}"#,
        r#"{"smiles":"CCO","change":"+O","ms2":[[1]]}"#,
        r#"{"smiles":"CCO","change":"+O","ms2":5}"#,
        r#"{"smiles":"CCO","change":"+O","resolution":"low"}"#,
        r#"{"smiles":"CCO","change":"+O","positive":"yes"}"#,
    ] {
        assert_eq!(key(t), "error.tpStructures.request", "{t}");
    }
    assert_eq!(
        key(r#"{"smiles":"C(","change":"+O"}"#),
        "err.mol.draw.smiles"
    );
    assert_eq!(
        key(r#"{"smiles":"CCO","change":"-N"}"#),
        "error.grafo.delta.neg"
    );
    let big = format!(
        "{{\"smiles\":\"{}\",\"change\":\"+O\"}}",
        "C".repeat(MAX_ATOMS + 1)
    );
    assert_eq!(key(&big), "error.grafo.tooBig");
}

fn next<'a>(a: &'a Value, what: &str) -> Option<&'a Value> {
    let all = a.get("next").unwrap().arr();
    all.iter().find(|n| text(n, "do") == what)
}

#[test]
fn an_open_answer_says_which_ions_and_hydrogens_would_part_the_structures() {
    let a = ask(
        "\"change\":\"+O\",\"ms2\":[[51.0229,100]],\"parent_ms2\":[[105.0335,100],[93.0573,40]]",
    );
    let named = |x: &Value| -> Vec<String> {
        let s = a.get("structures").unwrap().arr();
        let at = x.get("structures").unwrap().arr().iter();
        at.map(|i| text(&s[i.f64().unwrap() as usize], "smiles").to_string())
            .collect()
    };
    let ions = next(&a, "look_for_ions").unwrap().get("ions").unwrap();
    // the benzoyl with one oxygen more is given by the three phenols alone
    let acyl = ions
        .arr()
        .iter()
        .find(|x| x.get("mz").and_then(Value::f64) == Some(121.0284));
    assert_eq!(named(acyl.unwrap()).len(), 3);
    let groups = next(&a, "deuterium_exchange")
        .unwrap()
        .get("groups")
        .unwrap();
    let one = &groups.arr()[0];
    assert_eq!(one.get("hydrogens").and_then(Value::f64), Some(1.0));
    // the N-oxide and the N-hydroxy amide keep one exchangeable hydrogen, the alcohols and phenols have two
    assert!(named(one)
        .iter()
        .all(|s| s.contains("[O-]") || s.contains("N(CC")));
    assert!(next(&a, "parent_ms2").is_none() && next(&a, "standard").is_some());
}

#[test]
fn one_structure_left_asks_for_nothing_more() {
    let t = structures_json(r#"{"smiles":"CCN(CC)C(=O)c1ccc(OC)cc1","change":"-CH2"}"#).unwrap();
    let a = json::parse(t.as_bytes()).unwrap();
    assert!(a.get("next").unwrap().arr().is_empty());
    assert!(a.get("same_mass").unwrap().is_null());
}

#[test]
fn unit_resolution_lists_the_changes_of_the_same_nominal_mass() {
    let a = ask("\"change\":\"+CH2\",\"resolution\":\"unit\"");
    let same = a.get("same_mass").unwrap().arr();
    assert_eq!(text(&same[0], "change"), "+O -H2");
    assert_eq!(same[0].get("steps").and_then(Value::f64), Some(1.0));
    let mz = a
        .get("product")
        .unwrap()
        .get("mz")
        .and_then(Value::f64)
        .unwrap();
    for x in same {
        assert!((x.get("mz").and_then(Value::f64).unwrap() - mz).abs() < 0.5);
    }
    assert!(next(&a, "accurate_mass").is_some());
}
