use super::super::tp_structures::structures_json;
use super::lost;
use mzlab_core::elements::parse_formula;
use mzlab_core::json::{parse, Value};

fn said(extra: &str) -> Value {
    let text = format!(
        r#"{{"smiles":"CN(C)CCc1ccccc1","product":"C9H13N","where":true,{extra}"positive":true,"resolution":"high"}}"#
    );
    parse(structures_json(&text).unwrap().as_bytes()).unwrap()
}

fn list(v: &Value, key: &str) -> Vec<usize> {
    v.get("where").unwrap().get(key).unwrap().arr().iter().map(|a| a.f64().unwrap() as usize).collect()
}

#[test]
fn the_parent_fragments_place_what_stays_and_what_changes() {
    let v = said(r#""ms2":[[44.0495,60],[91.0542,100]],"parent_ms2":[[58.0651,100],[91.0542,30],[150.1277,20]],"#);
    let w = v.get("where").unwrap();
    assert!(w.get("skipped").unwrap().is_null());
    assert_eq!(w.get("lost").unwrap().str(), Some("CH2"));
    let (stays, changes) = (list(&v, "stays"), list(&v, "changes"));
    assert!(!stays.is_empty() && !changes.is_empty());
    assert!(stays.iter().all(|a| !changes.contains(a)), "an atom is in one zone only");
    // the ring that carries the retained ion is kept, the nitrogen end that moved is not
    assert!(stays.contains(&5) && changes.contains(&1));
    // the precursor ion alone says nothing about where
    let v = said(r#""ms2":[[136.1121,60]],"parent_ms2":[[150.1277,100]],"#);
    assert_eq!(v.get("where").unwrap().get("skipped").unwrap().str(), Some("no_ion"));
}

#[test]
fn without_two_spectra_there_is_nothing_to_place() {
    for (extra, why) in [
        (r#""parent_ms2":[[58.0651,100]],"#, "no_product_ms2"),
        (r#""ms2":[[44.0495,60]],"#, "no_parent_ms2"),
    ] {
        let v = said(extra);
        assert_eq!(v.get("where").unwrap().get("skipped").unwrap().str(), Some(why));
        assert!(list(&v, "stays").is_empty() && list(&v, "changes").is_empty());
    }
}

#[test]
fn only_a_plain_loss_gives_a_formula() {
    let f = |s: &str| parse_formula(s).unwrap();
    assert_eq!(lost(&f("C10H15N"), &f("C9H13N")).as_deref(), Some("CH2"));
    assert_eq!(lost(&f("C10H15N"), &f("C10H15NO")), None, "an addition is no loss");
    assert_eq!(lost(&f("C10H15ClN"), &f("C10H16N")), None, "a swap is no plain loss");
    assert_eq!(lost(&f("C10H15N"), &f("C10H15N")), None);
}
