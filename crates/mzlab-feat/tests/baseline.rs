//! `baseline/1`: the estimate, the domain it is valid in, the groups that say the floor is the wrong number, and the table join.
use mzlab_core::json::{parse, Out, Value};
use mzlab_feat::hypo::baseline::baseline_text;

fn ask(req: &str) -> String {
    baseline_text(req).unwrap()
}

fn one(req: &str) -> String {
    let mut o = Out::default();
    o.raw("{\"structures\":").str(req).raw("}");
    ask(&o.0)
}

/// The structures of a run: a plain alkane, a phenol, a compound too greasy for the equation, a row with no SMILES.
const TABLE: &str = "id,smiles,mz\nTP1,CCCCCCCC,115.1\nTP2,Oc1ccccc1,95.1\nTP3,CCCCCCCCCCCCCCCCCCCC,283.3\nTP4,,100.1\n";

fn structures(j: &Value) -> Vec<Value> {
    j.get("structures").unwrap().arr().to_vec()
}

#[test]
fn the_floor_is_the_equation_on_the_crippen_logp() {
    let j = parse(one(TABLE).as_bytes()).unwrap();
    assert_eq!(j.get("format").unwrap().str(), Some("baseline/1"));
    assert_eq!(j.get("kind").unwrap().str(), Some("prediction"));
    assert_eq!(j.get("rows").unwrap().f64(), Some(4.0));
    let s = structures(&j);
    assert_eq!(
        s.len(),
        3,
        "the row with no SMILES is left out, not estimated"
    );
    let a = &s[0];
    let logp = a.get("logp").unwrap().f64().unwrap();
    let mw = a.get("mw").unwrap().f64().unwrap();
    // the published equation: log LC50(mol/L) = -0.846 logKow - 1.390, times the molar mass for mg/L
    let want = 10f64.powf(-0.846 * logp - 1.390) * mw * 1000.0;
    let got = a.get("fish_96h_lc50_mg_l").unwrap().f64().unwrap();
    assert!((got - want).abs() < 1e-3, "{got} is not {want}");
    assert_eq!(a.get("domain").unwrap().str(), Some("in"));
    assert!(a
        .get("provenance")
        .unwrap()
        .str()
        .unwrap()
        .contains("Veith"));
}

#[test]
fn a_structure_outside_the_domain_has_no_value_and_says_why() {
    let j = parse(one(TABLE).as_bytes()).unwrap();
    let s = structures(&j);
    let far = s
        .iter()
        .find(|r| r.get("id").unwrap().str() == Some("TP3"))
        .unwrap();
    assert!(far.get("logp").unwrap().f64().unwrap() > 5.0);
    assert!(far.get("fish_96h_lc50_mg_l").unwrap().is_null());
    assert_eq!(far.get("domain").unwrap().str(), Some("logp_above_5"));
    assert!(far
        .get("provenance")
        .unwrap()
        .str()
        .unwrap()
        .starts_with("No baseline estimate (logp_above_5)"));
}

#[test]
fn the_groups_of_the_list_are_named_with_what_they_mean() {
    let cases = [
        ("Oc1ccccc1", vec!["phenol or aryl O"]),
        ("Nc1ccccc1", vec!["aromatic N"]),
        ("C1CO1", vec!["epoxide"]),
        ("CC=CC=O", vec!["Michael acceptor"]),
        ("CCOP(=O)(OCC)OCC", vec!["organophosphorus ester"]),
        ("COC(=O)NC", vec!["carbamate"]),
        ("CCN=C=S", vec!["isothiocyanate"]),
        ("CCC#N", vec!["nitrile"]),
        // no group of the list: an alkane and an alcohol that is not on a ring
        ("CCCCCCCC", vec![]),
        ("CCCCO", vec![]),
    ];
    for (smiles, want) in cases {
        let j = parse(one(&format!("id,smiles\nX,{smiles}\n")).as_bytes()).unwrap();
        let s = structures(&j);
        let got: Vec<&str> = s[0]
            .get("alerts")
            .unwrap()
            .arr()
            .iter()
            .map(|a| a.get("group").unwrap().str().unwrap())
            .collect();
        assert_eq!(got, want, "{smiles}");
        for a in s[0].get("alerts").unwrap().arr() {
            assert!(!a.get("means").unwrap().str().unwrap().is_empty());
        }
    }
}

#[test]
fn a_reactive_group_says_the_floor_is_not_the_number() {
    let j = parse(one("id,smiles\nTP5,C1CO1CCCCCC\n").as_bytes()).unwrap();
    let s = structures(&j);
    let p = s[0].get("provenance").unwrap().str().unwrap();
    assert!(p.contains("the floor of aquatic toxicity, never the whole of it"));
    assert!(p.contains("epoxide (reacts or acts on a target"));
}

#[test]
fn the_table_takes_three_columns_and_names_what_it_did_not_match() {
    let mut o = Out::default();
    o.raw("{\"structures\":")
        .str(TABLE)
        .raw(",\"table\":")
        .str("id,area\nTP1,100\nTP2,200\nTP9,300\n")
        .raw("}");
    let j = parse(ask(&o.0).as_bytes()).unwrap();
    let table = j.get("table").unwrap().str().unwrap();
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(
        lines[0],
        "id,area,baseline_fish_lc50_mg_l_pred,baseline_logp_pred,baseline_provenance"
    );
    assert!(lines[1].starts_with("TP1,100,"), "{}", lines[1]);
    assert_eq!(
        lines[3].split(',').take(3).collect::<Vec<_>>(),
        vec!["TP9", "300", ""],
        "a row no structure names keeps its empty cells"
    );
    let unmatched: Vec<&str> = j
        .get("unmatched")
        .unwrap()
        .arr()
        .iter()
        .map(|u| u.str().unwrap())
        .collect();
    assert_eq!(unmatched, vec!["TP3"], "TP4 was never a structure");
}

#[test]
fn a_table_that_already_has_a_column_or_no_id_is_refused() {
    let ask_err = |table: &str| {
        let mut o = Out::default();
        o.raw("{\"structures\":")
            .str(TABLE)
            .raw(",\"table\":")
            .str(table)
            .raw("}");
        baseline_text(&o.0).unwrap_err().to_string()
    };
    assert!(ask_err("id,baseline_logp_pred\nTP1,1\n").contains("error.baseline.exists"));
    assert!(ask_err("area\n100\n").contains("error.baseline.table_id"));
    assert!(baseline_text("{\"structures\":\"area\\n100\\n\"}")
        .unwrap_err()
        .to_string()
        .contains("error.baseline.columns"));
    assert!(baseline_text("{}")
        .unwrap_err()
        .to_string()
        .contains("error.baseline.request"));
}
