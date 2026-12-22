//! The rows of the "Regulatory lists" table: which hits and annotated rows a list names, and the words of each cell.

use super::Regulatory;
use crate::json::{parse, Out, Value};

const LISTS: &str =
    r#"[{"id":"T_A","tags":{"instrument":"Act A","version_date":"2000-01-01"}},{"id":"T_B"}]"#;

fn rows(file: &str) -> Vec<Value> {
    let mut reg = Regulatory::default();
    reg.read(&parse(file.as_bytes()).unwrap());
    let mut o = Out::default();
    reg.write(&mut o);
    let v = parse(format!("{{\"k\":0{}}}", o.0).as_bytes()).unwrap();
    let rows = v.get("regulatory").and_then(|r| r.get("rows"));
    rows.map_or(Vec::new(), |r| r.arr().to_vec())
}

#[test]
fn a_mass_hit_counts_only_its_listed_candidates() {
    let got = rows(&format!(
        r#"{{"format":"screen/1","suspect_files":[{{"name":"n.mzsus","lists":{LISTS}}}],"hits":[
        {{"feature":7,"adduct":"[M+H]+","formula":"C2H6O","delta_ppm":-1.5,"level":"4","candidates":[
          {{"name":"plain","inchikey":"K0","memberships":[]}},
          {{"name":"first","inchikey":"K1","memberships":[{{"list":"T_A","entry_ref":"12","attr":"as salt"}},{{"list":"T_B","entry_ref":"3","attr":""}}]}},
          {{"name":"second","inchikey":"K2","memberships":[{{"list":"T_X","entry_ref":"9"}}]}}]}},
        {{"feature":8,"formula":"CH4","candidates":[{{"name":"plain","memberships":[]}}]}}]}}"#
    ));
    let want = parse(
        br#"[{"path":"mass","feature":7,"adduct":"[M+H]+","formula":"C2H6O","delta_ppm":-1.5,"level":"4",
        "listed_in":"Candidate formula C2H6O matches 2 listed substances","candidates":[
          {"name":"first","inchikey":"K1","memberships":["Act A, 12 (as salt), version of 2000-01-01","T_B, 3"]},
          {"name":"second","inchikey":"K2","memberships":["T_X, 9"]}]}]"#,
    )
    .unwrap();
    assert_eq!(got, want.arr());
}

#[test]
fn an_annotated_row_says_how_its_structure_matched() {
    let row = |id: u32, how: &str| {
        format!(
            r#"{{"id":{id},"level":"2a","name":"n{id}","entry":"K{id}","regulatory":[{{"match":"{how}","membership":{{"list":"T_A","entry_ref":"5"}}}}]}}"#
        )
    };
    let got = rows(&format!(
        r#"{{"format":"annot/1","regulatory":{{"lists":{LISTS}}},"rows":[{},{},{{"id":3,"name":"none","regulatory":[]}}]}}"#,
        row(1, "InChIKey"),
        row(2, "first block")
    ));
    let cells: Vec<_> = got
        .iter()
        .map(|r| r.get("listed_in").and_then(Value::str).unwrap_or(""))
        .collect();
    assert_eq!(cells.len(), 2);
    assert!(cells[0].ends_with("(InChIKey)"));
    assert!(cells[1].contains("first block: stereo"));
    let member =
        r#"[{"name":"n1","inchikey":"K1","memberships":["Act A, 5, version of 2000-01-01"]}]"#;
    assert_eq!(
        got[0].get("candidates"),
        Some(&parse(member.as_bytes()).unwrap())
    );
}
