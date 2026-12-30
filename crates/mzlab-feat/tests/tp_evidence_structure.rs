//! `structure` of the rows of `tp-evidence/1` (#8984): the same bytes as the base evidence plus one key per row; a run written before the MS2 of the parent
//! was kept in the meta still reads, and says that nothing was compared with the parent. Invented spectra of a textbook amine (`-CH2`).

use mzlab_core::json::{parse, Out, Value};
use mzlab_feat::flow_scheme::{evidence_json, evidence_json_structures};
use mzlab_feat::interp::store::append;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_DETECTED};
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};

const SMILES: &str = "CN(C)CCc1ccccc1";

/// An interpreted row: the parent, a change of `-CH2` and the consensus MS2 `mz` (all at 100 %), or none.
fn row(id: u32, formula: &str, mz: &[f64]) -> (u32, String) {
    let list = |v: &[f64]| {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let rel: Vec<f64> = mz.iter().map(|_| 100.0).collect();
    let mut o = Out::default();
    o.raw(&format!(
        r#"{{"schema":"interp/1","id":{id},"parent":{{"smiles":"{SMILES}","atom_count":11}},"change":{{"delta":"-CH2","neutral_formula":"{formula}","ion_formula":"C9H14N","ppm":0.1,"source":"rule","alternatives":[]}},"site":null,"ms2":{{"consensus":{{"mz":[{}],"rel":[{}]}}}},"drawing":null,"hidden":null}}"#,
        list(mz),
        list(&rel)
    ));
    (id, o.0)
}

/// A `.mzfeat` with the parent and the products given, and the meta of the block with or without the MS2 of the parent.
fn file(products: &[(u32, String)], parent_ms2: bool) -> Vec<u8> {
    let n = products.len() + 1;
    let mut t = Aligned::with_capacity(1, n);
    for r in 0..n {
        t.mz.push(150.0 - r as f64);
        t.rt.push(1.0);
        t.area.push(1e5);
        t.height.push(1e4);
        t.apex_rt.push(1.0);
        t.width.push(0.1);
        t.state.push(CELL_DETECTED);
    }
    let mut status = vec![ST_TP; n];
    status[0] = ST_PARENT;
    t.tp = TpBlock {
        status,
        notes: vec![0; n],
        via: vec![0; n],
        kinship: vec![0; n],
        parent_row: 0,
        ..TpBlock::default()
    };
    let bytes = write_table(&t, &Recipe::default(), &Origin::default());
    let ms2 = if parent_ms2 {
        r#","ms2":{"mz":[58.0651,91.0542,105.0699],"rel":[100,40,25]}"#
    } else {
        ""
    };
    let meta =
        format!(r#"{{"version":1,"parent":{{"ion_formula":"C10H16N","mz":150.1277{ms2}}}}}"#);
    let mut out = Vec::new();
    append(
        &mut Slice(&bytes),
        bytes.len() as u64,
        &mut out,
        &meta,
        products,
    )
    .unwrap();
    out
}

fn rows(text: &str) -> Vec<Value> {
    parse(text.as_bytes())
        .unwrap()
        .get("rows")
        .unwrap()
        .arr()
        .to_vec()
}

fn without_structure(v: &Value) -> Vec<(String, String)> {
    let Value::Obj(fields) = v else {
        panic!("object")
    };
    fields
        .iter()
        .filter(|(k, _)| k != "structure")
        .map(|(k, v)| {
            let mut o = Out::default();
            mzlab_core::json::write_value(&mut o, v);
            (k.clone(), o.0)
        })
        .collect()
}

#[test]
fn the_rows_keep_every_base_key_and_gain_structure() {
    let products = [
        row(2, "C9H13N", &[58.0651, 91.0542]),
        row(3, "", &[58.0651]),
    ];
    let tp = file(&products, true);
    let (base, full) = (
        evidence_json(&tp).unwrap(),
        evidence_json_structures(&tp).unwrap(),
    );
    let (b, f) = (rows(&base), rows(&full));
    assert_eq!(b.len(), 2);
    assert!(b.iter().all(|r| r.get("structure").is_none()));
    for (b, f) in b.iter().zip(&f) {
        assert_eq!(without_structure(b), without_structure(f));
    }
    let s = f[0].get("structure").unwrap();
    assert_eq!(s.get("status").unwrap().str(), Some("computed"));
    assert_eq!(s.get("parent_ms2").unwrap().bool(), Some(true));
    assert!(s.get("detail").unwrap().get("level").is_some() && s.get("where").is_some());
    // a row with no formula says why, with the words of the page
    let none = f[1].get("structure").unwrap();
    assert_eq!(none.get("status").unwrap().str(), Some("not_computed"));
    assert_eq!(none.get("why").unwrap().str(), Some("formula"));
}

#[test]
fn a_result_written_before_the_parent_ms2_was_kept_reads_and_says_so() {
    let products = [row(2, "C9H13N", &[58.0651, 91.0542])];
    let old = evidence_json_structures(&file(&products, false)).unwrap();
    let s = rows(&old)[0].get("structure").unwrap().clone();
    assert_eq!(s.get("status").unwrap().str(), Some("computed"));
    assert_eq!(s.get("parent_ms2").unwrap().bool(), Some(false));
    // the same row of the base evidence is untouched by the MS2 of the parent
    let (a, b) = (
        evidence_json(&file(&products, false)).unwrap(),
        evidence_json(&file(&products, true)).unwrap(),
    );
    assert_eq!(a, b);
}
