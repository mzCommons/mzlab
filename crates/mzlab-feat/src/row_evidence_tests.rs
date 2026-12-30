//! The join on an invented study: the product table and the library agree, disagree, or only one of them has the row; what is missing is null; every row
//! left out has a reason and comes back with `keep`.

use super::*;

/// A line of `tptab/1`.
fn line(id: u32, mz: f64, status: u8, more: &str) -> String {
    let kin = if status == ST_TP { 3 } else { 0 };
    format!(
        r#"{{"row":{id},"id":{id},"mz":{mz},"rt":{id}.5,"status":{status},"kinship":{kin},"via":1,"n_det":3,"max_area":{id}000,"tmax":20,"in_t0":false,"in_blank":null,"t0_ratio":0,"blank_ratio":null{more}}}"#
    )
}

fn change(formula: &str) -> String {
    format!(
        r#","notes":0,"change":{{"delta":"+O","neutral_formula":"{formula}","ion_formula":"X","ppm":1.2,"source":"rule","smiles":"C"}}"#
    )
}

fn study() -> Value {
    let far = r#","notes":0,"change":null"#;
    let rows = [
        line(1, 201.1, ST_PARENT, far),
        line(2, 217.1, ST_TP, &change("C10H12N2O3")),
        line(3, 217.1001, ST_TP, &change("C10H12N2O3")),
        line(4, 233.1, ST_TP, &change("C10H12N2O4")),
        line(5, 185.1, ST_CONTROL, r#","notes":16"#),
        line(6, 157.1, ST_ISF, r#","notes":2"#),
        line(7, 300.2, ST_UNEXPLAINED, far),
        line(8, 310.2, ST_UNEXPLAINED, far),
        line(9, 249.1, ST_TP, &change("C10H12N2O5")),
        line(10, 263.1, ST_CONTROL, r#","notes":32"#),
    ];
    let text = format!(r#"{{"schema":"tptab/1","rows":[{}]}}"#, rows.join(","));
    parse(text.as_bytes()).unwrap()
}

const HITS: &str = r#"[{"name":"lib","doc":{"format":"candidates/1","libraries":["own.mzlib"],"hits":[
 {"query":"2","name":"Beta","formula":"C10H12N2O3","score":0.7,"shared":5,"mass_ppm":1.234,"precursor_delta":0,"source":"library"},
 {"query":"2","name":"Alpha","formula":"C10H12N2O3","score":0.9,"shared":8,"mass_ppm":-0.5,"precursor_delta":0,"source":"library"},
 {"query":"4","name":"Gamma","formula":"C12H16O5","score":0.8,"source":"library"},
 {"query":"8","name":"Delta","formula":"C2F6O9S2","score":0.8,"source":"library"},
 {"query":"9","name":"Guess","formula":"C10H12N2O5","score":1,"source":"insilico"},
 {"query":"1","name":"Parent","formula":"C10H12N2O2","score":0.95,"source":"library"},
 {"query":"spectrum 3","name":"Other","formula":"CH4","score":1}]}}]"#;

fn ask(rest: &str) -> Value {
    let formulas = r#"[{"name":"f","doc":{"format":"formulas/1","features":[{"id":"9","result":{"candidates":[{"neutral":"C10H12N2O5","error_ppm":0.44},{"neutral":"C11"}]}}]}}]"#;
    let asked = Asked::from_json(&format!(
        r#"{{"candidates":{HITS},"formulas":{formulas},{rest}}}"#
    ));
    let table = Table {
        products: &study(),
        parent_ion: Some("C10H13N2O2+".into()),
        mz_tol_da: 0.005,
    };
    parse(to_json(&table, &asked.unwrap()).unwrap().as_bytes()).unwrap()
}

fn row(v: &Value, i: usize) -> &Value {
    &v.get("rows").unwrap().arr()[i]
}

#[test]
fn the_table_and_the_library_agree_disagree_or_only_one_has_the_row() {
    let v = ask(r#""ids":[1]"#);
    let of = |i: usize| text(row(&v, i), "agreement").to_string();
    let got: Vec<String> = (0..10).map(of).collect();
    let want = [
        "agree",
        "agree",
        "product_only",
        "disagree",
        "",
        "",
        "",
        "library_only",
        "product_only",
        "",
    ];
    assert_eq!(got, want);
    let best = row(&v, 1).get("library").unwrap();
    assert_eq!(
        (text(best, "name"), num(best, "candidates")),
        ("Alpha", Some(2.0))
    );
    assert_eq!(
        (text(best, "library"), text(best, "link")),
        ("own.mzlib", "lib#/hits/1")
    );
}

#[test]
fn missing_evidence_is_null_and_a_record_is_short() {
    let v = ask(r#""ids":[1]"#);
    let r = row(&v, 8);
    assert!(
        r.get("library").unwrap().is_null(),
        "a prediction is no library match"
    );
    assert_eq!(num(r.get("formula").unwrap(), "ppm"), Some(0.44));
    let c = r.get("controls").unwrap();
    assert!(c.get("in_blank").unwrap().is_null() && c.get("blank_ratio").unwrap().is_null());
    assert_eq!(num(c, "t0_ratio"), Some(0.0), "a measured zero stays");
    let hit = row(&v, 3).get("library").unwrap();
    assert!(
        hit.get("shared_peaks").unwrap().is_null() && hit.get("mass_error_ppm").unwrap().is_null()
    );
    for i in 0..10 {
        let mut o = Out::default();
        write_value(&mut o, row(&v, i));
        assert!(o.0.len() < 1500, "{}", o.0);
    }
}

#[test]
fn a_table_without_products_has_no_product_and_no_area_of_zero() {
    let bare = r#"{"rows":[{"id":4,"mz":200.1,"rt":1,"status":null,"kinship":null,"n_det":0,"max_area":0,"tmax":null,"in_t0":null,"in_blank":null}]}"#;
    let products = parse(bare.as_bytes()).unwrap();
    let table = Table {
        products: &products,
        parent_ion: None,
        mz_tol_da: 0.005,
    };
    let v = to_json(&table, &Asked::from_json(r#"{"ids":[4]}"#).unwrap()).unwrap();
    for part in [
        r#""products":false"#,
        r#""agreement":null,"product":null,"library":null,"formula":null"#,
        r#""max_area":null"#,
        r#""in_source":null"#,
    ] {
        assert!(v.contains(part), "{part} {v}");
    }
}

fn groups(v: &Value) -> Vec<(String, Vec<u32>)> {
    let all = v.get("shortlist").unwrap().get("left_out").unwrap().arr();
    let id = |r: &Value| num(r, "id").unwrap() as u32;
    let of = |g: &Value| g.get("rows").unwrap().arr().iter().map(id).collect();
    all.iter()
        .map(|g| (text(g, "reason").to_string(), of(g)))
        .collect()
}

fn kept(v: &Value) -> Vec<(u32, String)> {
    let all = v.get("shortlist").unwrap().get("kept").unwrap().arr();
    let one = |r: &Value| {
        (
            num(r, "id").unwrap() as u32,
            text(r, "put_back").to_string(),
        )
    };
    all.iter().map(one).collect()
}

#[test]
fn every_row_left_out_has_a_reason_and_can_come_back() {
    let v = ask(r#""shortlist":true"#);
    let want = [
        ("in_source", vec![6]),
        ("blank", vec![5]),
        ("t0", vec![10]),
        ("no_evidence", vec![7]),
        ("formula_far", vec![8]),
        ("same_ion", vec![3]),
    ];
    let want: Vec<_> = want.map(|(r, l)| (r.to_string(), l)).into();
    assert_eq!(groups(&v), want);
    let ids = |v: &Value| kept(v).into_iter().map(|x| x.0).collect::<Vec<_>>();
    assert_eq!(ids(&v), [1, 2, 4, 9]);
    assert_eq!(num(v.get("shortlist").unwrap(), "considered"), Some(10.0));
    let mut o = Out::default();
    write_value(&mut o, &v);
    assert!(
        o.0.contains(r#""kept_id":2"#) && o.0.contains(r#""formula":"C2F6O9S2","share":"#),
        "{}",
        o.0
    );

    let v = ask(r#""shortlist":true,"keep":[3,5,6,7,8,10]"#);
    assert!(groups(&v).is_empty());
    assert_eq!(kept(&v)[2], (3, "same_ion".to_string()));
    assert_eq!(kept(&v)[0], (1, String::new()));
}

#[test]
fn isomers_the_library_names_apart_both_stay() {
    let rows = [
        line(2, 217.1, ST_TP, &change("C10H12N2O3")),
        line(3, 217.1, ST_TP, &change("C10H12N2O3")),
    ];
    let products = parse(format!(r#"{{"rows":[{}]}}"#, rows.join(",")).as_bytes()).unwrap();
    let hits = r#"{"shortlist":true,"candidates":[{"name":"c","doc":{"format":"candidates/1","hits":[{"query":"2","name":"A","score":1},{"query":"3","name":"B","score":1}]}}]}"#;
    let table = Table {
        products: &products,
        parent_ion: None,
        mz_tol_da: 0.005,
    };
    let v = to_json(&table, &Asked::from_json(hits).unwrap()).unwrap();
    assert!(v.contains(r#""left_out":[]"#), "{v}");
}

#[test]
fn a_document_of_another_format_and_a_bad_id_are_refused() {
    let key = |t: &str| Asked::from_json(t).err().map(|e| e.key);
    assert_eq!(
        key(r#"{"candidates":[{"name":"x","doc":{"format":"formulas/1"}}]}"#),
        Some("err.flow.format")
    );
    assert_eq!(key(r#"{"ids":[1.5]}"#), Some("err.row_evidence.ids"));
}
