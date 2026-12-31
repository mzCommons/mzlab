use super::super::tp_structures::structures_json;
use super::{lost, write};
use crate::chem::graph::Mol;
use crate::comparability::FragmentOutcome;
use mzlab_core::elements::parse_formula;
use mzlab_core::json::{parse, Out, Value};

fn said(extra: &str) -> Value {
    let text = format!(
        r#"{{"smiles":"CN(C)CCc1ccccc1","product":"C9H13N","where":true,{extra}"positive":true,"resolution":"high"}}"#
    );
    parse(structures_json(&text).unwrap().as_bytes()).unwrap()
}

fn list(v: &Value, key: &str) -> Vec<usize> {
    v.get("where")
        .unwrap()
        .get(key)
        .unwrap()
        .arr()
        .iter()
        .map(|a| a.f64().unwrap() as usize)
        .collect()
}

fn kept(mz: f64, competing: usize) -> FragmentOutcome {
    FragmentOutcome::Retained {
        parent_mz: mz,
        parent_charge: None,
        tp_mz: mz,
        ppm_err: 0.0,
        competing,
        corr_group: None,
    }
}

fn moved(mz: f64) -> FragmentOutcome {
    FragmentOutcome::Shifted {
        parent_mz: mz,
        parent_charge: None,
        tp_mz: mz - 14.0157,
        ppm_err: 0.0,
        delta_mz: -14.0157,
        competing: 0,
        corr_group: None,
    }
}

fn placed(outcomes: &[FragmentOutcome]) -> (Vec<usize>, Vec<usize>, Value) {
    let graph = Mol::parse("CN(C)CCc1ccccc1").unwrap();
    let (parent, product) = (
        parse_formula("C10H15N").unwrap(),
        parse_formula("C9H13N").unwrap(),
    );
    let mut o = Out::default();
    write(&mut o, &graph, outcomes, &parent, &product, None, true);
    let v = parse(format!("{{{}}}", &o.0[1..]).as_bytes()).unwrap();
    let (s, c) = (list(&v, "stays"), list(&v, "changes"));
    (s, c, v)
}

#[test]
fn the_parent_fragments_place_what_stays_and_what_changes() {
    // C3H8N (the nitrogen end) moved by the lost CH2; C6H5, C7H7 and C8H9 kept: the ring side stays, the nitrogen end changes
    let (stays, changes, v) = placed(&[
        moved(58.0651),
        kept(77.0386, 0),
        kept(91.0542, 0),
        kept(105.0699, 0),
    ]);
    assert_eq!(
        v.get("where").unwrap().get("lost").unwrap().str(),
        Some("CH2")
    );
    assert!(!stays.is_empty() && !changes.is_empty());
    assert!(
        stays.iter().all(|a| !changes.contains(a)),
        "an atom is in one zone only"
    );
    assert!(
        stays.iter().all(|a| *a >= 3),
        "the nitrogen end is not kept: {stays:?}"
    );
    assert!(changes.contains(&1), "{changes:?}");
}

#[test]
fn two_kept_ions_or_competing_ones_do_not_say_an_atom_stays() {
    let (stays, _, _) = placed(&[moved(58.0651), kept(91.0542, 0), kept(105.0699, 0)]);
    assert!(stays.is_empty(), "{stays:?}");
    let (stays, _, _) = placed(&[
        moved(58.0651),
        kept(77.0386, 1),
        kept(91.0542, 1),
        kept(105.0699, 1),
    ]);
    assert!(stays.is_empty(), "{stays:?}");
}

#[test]
fn the_precursor_alone_says_nothing_about_where() {
    let (stays, changes, v) = placed(&[moved(150.1277)]);
    assert!(stays.is_empty() && changes.is_empty());
    assert_eq!(
        v.get("where").unwrap().get("skipped").unwrap().str(),
        Some("no_ion")
    );
}

#[test]
fn without_two_spectra_there_is_nothing_to_place() {
    for (extra, why) in [
        (r#""parent_ms2":[[58.0651,100]],"#, "no_product_ms2"),
        (r#""ms2":[[44.0495,60]],"#, "no_parent_ms2"),
    ] {
        let v = said(extra);
        assert_eq!(
            v.get("where").unwrap().get("skipped").unwrap().str(),
            Some(why)
        );
        assert!(list(&v, "stays").is_empty() && list(&v, "changes").is_empty());
    }
}

#[test]
fn only_a_plain_loss_gives_a_formula() {
    let f = |s: &str| parse_formula(s).unwrap();
    assert_eq!(lost(&f("C10H15N"), &f("C9H13N")).as_deref(), Some("CH2"));
    assert_eq!(
        lost(&f("C10H15N"), &f("C10H15NO")),
        None,
        "an addition is no loss"
    );
    assert_eq!(
        lost(&f("C10H15ClN"), &f("C10H16N")),
        None,
        "a swap is no plain loss"
    );
    assert_eq!(lost(&f("C10H15N"), &f("C10H15N")), None);
}

#[test]
fn the_ions_of_a_scan_place_the_same_zones_with_no_product_to_name() {
    // the ions a group of scans holds (`ions` of a `raw-ms2/1` row), kept or moved: no spectra, no product, only where
    let by_ions = |ions: &str| {
        let text = format!(r#"{{"smiles":"CN(C)CCc1ccccc1","ions":{ions},"positive":true}}"#);
        parse(structures_json(&text).unwrap().as_bytes()).unwrap()
    };
    let v = by_ions(
        r#"[{"ion":58.0651,"kind":"shifted"},{"ion":77.0386,"kind":"kept"},{"ion":91.0542,"kind":"kept"},{"ion":105.0699,"kind":"kept"}]"#,
    );
    let (stays, changes, same) = placed(&[
        moved(58.0651),
        kept(77.0386, 0),
        kept(91.0542, 0),
        kept(105.0699, 0),
    ]);
    let w = v.get("where").unwrap();
    assert_eq!(w.get("skipped").unwrap().str(), None, "{v:?}");
    assert_eq!(list(&v, "stays"), stays);
    assert_eq!(list(&v, "changes"), changes);
    assert_eq!(
        w.get("ions").unwrap().arr().len(),
        same.get("where").unwrap().get("ions").unwrap().arr().len()
    );
    assert!(
        w.get("lost").unwrap().str().is_none(),
        "no product: nothing lost is said"
    );
    // a list with something that is not an ion is a bad request
    assert!(structures_json(r#"{"smiles":"CCO","ions":[{"ion":1,"kind":"x"}]}"#).is_err());
}
