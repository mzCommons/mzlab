//! `attrib/1`: stable keys, cell states and decisions tied to a row. Synthetic values only.

use mzlab_core::json::{parse, Value};
use mzlab_feat::attrib::{self, keys};
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED, CELL_FILLED, CELL_NA};

fn samples(names: &[&str]) -> Vec<Sample> {
    let f: Vec<(String, String)> = names
        .iter()
        .map(|n| (n.to_string(), format!("hash-{n}")))
        .collect();
    propose(&f)
}

/// Rows `(mz, rt, [(state, area, apex)])`, one cell per file.
type Row = (f64, f64, Vec<(u8, f64, f32)>);

fn table(rows: &[Row]) -> Aligned {
    let n = rows[0].2.len();
    let mut t = Aligned::with_capacity(n, rows.len());
    for (mz, rt, cells) in rows {
        t.mz.push(*mz);
        t.rt.push(*rt);
        for (s, a, apex) in cells {
            t.area.push(*a);
            t.height.push(1e4);
            t.apex_rt.push(*apex);
            t.width.push(0.1);
            t.state.push(*s);
        }
    }
    t
}

fn two_rows() -> Aligned {
    table(&[
        (
            200.1,
            5.0,
            vec![(CELL_DETECTED, 1e6, 5.0), (CELL_DETECTED, 2e6, 5.01)],
        ),
        (
            300.2,
            6.0,
            vec![(CELL_DETECTED, 3e6, 6.0), (CELL_ABSENT, 0.0, f32::NAN)],
        ),
    ])
}

fn uids(t: &Aligned, names: &[&str]) -> Vec<String> {
    let u: Vec<String> = samples(names).iter().map(keys::file_uid).collect();
    keys::row_uids(t, &u).0
}

fn doc(t: &Aligned, names: &[&str], req: &str) -> Value {
    parse(attrib::route(t, &samples(names), req).unwrap().as_bytes()).unwrap()
}

const FILES: [&str; 2] = ["a.mzML", "b.mzML"];

#[test]
fn keys_do_not_depend_on_names_areas_or_gap_fill() {
    let t = two_rows();
    let base = uids(&t, &FILES);
    assert_ne!(base[0], base[1]);
    // a renamed file keeps its key: the content hash names it
    let mut renamed: Vec<Sample> = samples(&FILES);
    for s in &mut renamed {
        s.file = format!("new-{}", s.file);
    }
    let u: Vec<String> = renamed.iter().map(keys::file_uid).collect();
    assert_eq!(keys::row_uids(&t, &u).0, base);
    // an area correction and a gap fill leave the keys alone
    let mut c = t.clone();
    c.area[0] *= 1.7;
    c.state[3] = CELL_FILLED;
    c.area[3] = 12.0;
    assert_eq!(uids(&c, &FILES), base);
}

#[test]
fn two_isomers_and_new_members_get_other_keys() {
    let iso = table(&[
        (
            200.1,
            5.0,
            vec![(CELL_DETECTED, 1e6, 5.0), (CELL_DETECTED, 2e6, 5.0)],
        ),
        (
            200.1,
            7.0,
            vec![(CELL_DETECTED, 1e6, 7.0), (CELL_DETECTED, 2e6, 7.0)],
        ),
    ]);
    let k = uids(&iso, &FILES);
    assert_ne!(k[0], k[1]);
    // the same row with another founding peak is another row
    let mut moved = iso.clone();
    moved.apex_rt[1] = 5.2;
    assert_ne!(uids(&moved, &FILES)[0], k[0]);
}

#[test]
fn identical_rows_are_told_apart_and_counted() {
    let cells = vec![(CELL_DETECTED, 1e6, 5.0), (CELL_DETECTED, 2e6, 5.0)];
    let t = table(&[(200.1, 5.0, cells.clone()), (200.1, 5.0, cells)]);
    let u: Vec<String> = samples(&FILES).iter().map(keys::file_uid).collect();
    let (k, n) = keys::row_uids(&t, &u);
    assert_eq!(n, 1);
    assert_eq!(k[1], format!("{}-2", k[0]));
}

#[test]
fn states_stay_apart_and_zero_stays_zero() {
    let t = table(&[(
        200.1,
        5.0,
        vec![
            (CELL_DETECTED, 0.0, 5.0),
            (CELL_FILLED, 40.0, 5.0),
            (CELL_ABSENT, 0.0, f32::NAN),
            (CELL_NA, f64::NAN, f32::NAN),
        ],
    )]);
    let v = doc(&t, &["a", "b", "c", "d"], "{\"op\":\"build\"}");
    let cells = v.get("measures").unwrap().arr()[0]
        .get("cells")
        .unwrap()
        .arr();
    let words: Vec<&str> = cells
        .iter()
        .map(|c| c.get("state").and_then(Value::str).unwrap())
        .collect();
    assert_eq!(words, ["detected", "filled", "absent", "not acquired"]);
    assert_eq!(cells[0].get("area").and_then(Value::f64), Some(0.0));
    assert_eq!(cells[2].get("area"), Some(&Value::Null));
    let row = &v.get("rows").unwrap().arr()[0];
    assert_eq!(row.get("detected").and_then(Value::f64), Some(1.0));
    assert_eq!(row.get("filled").and_then(Value::f64), Some(1.0));
    assert_eq!(row.get("name").and_then(Value::str), Some("Unknown"));
}

fn decide(t: &Aligned, prev: &str, id: u32, level: &str) -> String {
    let req = format!(
        "{{\"op\":\"decide\",\"id\":{id},\"level\":\"{level}\",\"reason\":\"RT matches\",\"date\":\"2026-12-21\",\"decisions\":{},\"identities\":[{{\"id\":{id},\"level\":\"L3\",\"name\":\"X\"}}]}}",
        Value_str(prev)
    );
    let v = parse(attrib::route(t, &samples(&FILES), &req).unwrap().as_bytes()).unwrap();
    mzlab_core::json::Out::default();
    let mut o = mzlab_core::json::Out::default();
    mzlab_core::json::write_value(&mut o, v.get("decisions").unwrap());
    o.0
}

#[allow(non_snake_case)]
fn Value_str(s: &str) -> String {
    let mut o = mzlab_core::json::Out::default();
    o.str(s);
    o.0
}

#[test]
fn a_decision_follows_its_row_through_a_sort_and_drops_when_evidence_changes() {
    let t = two_rows();
    let kept = decide(&t, "", 2, "L2");
    // sort the rows the other way: the row that was 2 is now 1, and the decision is still on it
    let mut s = table(&[
        (
            300.2,
            6.0,
            vec![(CELL_DETECTED, 3e6, 6.0), (CELL_ABSENT, 0.0, f32::NAN)],
        ),
        (
            200.1,
            5.0,
            vec![(CELL_DETECTED, 1e6, 5.0), (CELL_DETECTED, 2e6, 5.01)],
        ),
    ]);
    s.n_files = 2;
    let req = format!("{{\"op\":\"build\",\"decisions\":{},\"identities\":[{{\"id\":1,\"level\":\"L3\",\"name\":\"X\"}}]}}", Value_str(&kept));
    let v = parse(
        attrib::route(&s, &samples(&FILES), &req)
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let review = v.get("review").unwrap().arr();
    assert_eq!(review.len(), 1);
    assert_eq!(review[0].get("id").and_then(Value::f64), Some(1.0));
    assert_eq!(review[0].get("decided").and_then(Value::str), Some("L2"));
    assert_eq!(review[0].get("proposed").and_then(Value::str), Some("L3"));
    // the identification changes: the decision is dropped with a notice, never moved
    let req = format!("{{\"op\":\"build\",\"decisions\":{},\"identities\":[{{\"id\":1,\"level\":\"L3\",\"name\":\"Y\"}}]}}", Value_str(&kept));
    let v = parse(
        attrib::route(&s, &samples(&FILES), &req)
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    assert!(v.get("review").unwrap().arr().is_empty());
    assert_eq!(v.get("notices").unwrap().arr().len(), 1);
    // a later decision replaces the first; clear removes it
    let again = decide(&t, &kept, 2, "L1");
    assert_eq!(again.matches("row_uid").count(), 1);
}

#[test]
fn errors_are_named() {
    let t = two_rows();
    let s = samples(&FILES);
    assert_eq!(
        attrib::route(&t, &s, "{\"op\":\"decide\",\"id\":9,\"level\":\"L2\"}")
            .unwrap_err()
            .key,
        "error.rowNotFound"
    );
    assert_eq!(
        attrib::route(&t, &s, "{\"op\":\"decide\",\"id\":1,\"level\":\"L9\"}")
            .unwrap_err()
            .key,
        "err.attrib.level"
    );
    assert_eq!(
        attrib::route(&t, &s, "{\"op\":\"zap\"}").unwrap_err().key,
        "err.attrib.read"
    );
    assert_eq!(
        attrib::route(&t, &s, "{\"op\":\"build\",\"decisions\":\"nope\"}")
            .unwrap_err()
            .key,
        "err.attrib.read"
    );
}

#[test]
fn an_old_table_without_summaries_still_opens() {
    let t = two_rows();
    assert!(t.meta.is_empty() && t.ident.is_empty());
    let v = doc(&t, &FILES, "{}");
    assert_eq!(v.get("schema").and_then(Value::str), Some("attrib/1"));
    assert_eq!(v.get("rows").unwrap().arr().len(), 2);
    assert_eq!(
        attrib::route(&t, &samples(&FILES), "{}").unwrap(),
        attrib::route(&t, &samples(&FILES), "{\"op\":\"build\"}").unwrap()
    );
}

#[test]
fn the_names_come_from_the_annotation_and_the_hits_and_a_given_identity_wins() {
    let t = two_rows();
    let annot = r#"{"format":"annot/1","rows":[{"id":"1","level":"L2a","name":"Alpha","rivals":[{"name":"Beta","score":0.4,"failed":["mass"],"why":"gates"}]},{"id":"2","level":"L5"}]}"#;
    let hits = r#"{"hits":[{"query":"1","name":"Alpha"},{"query":"1","name":"Beta"}]}"#;
    let req = request_with(annot, hits, "");
    let d = doc(&t, &FILES, &req);
    let r = d.get("rows").unwrap().arr();
    assert_eq!(r[0].get("name").unwrap().str(), Some("Alpha"));
    assert_eq!(r[0].get("level").unwrap().str(), Some("L2a"));
    assert_eq!(r[0].get("alternatives").unwrap().arr().len(), 1);
    assert_eq!(r[1].get("name").unwrap().str(), Some("Unknown"));
    // why the rival lost is in the Evidence view
    let rv = &d.get("evidence").unwrap().arr()[0]
        .get("rivals")
        .unwrap()
        .arr()[0];
    assert_eq!(rv.get("name").unwrap().str(), Some("Beta"));
    assert_eq!(rv.get("why").unwrap().str(), Some("gates"));
    // an identity of the request replaces the annotation for its row
    let given = r#"{"id":1,"level":"L1","name":"Gamma"}"#;
    let d = doc(&t, &FILES, &request_with(annot, hits, given));
    let r = d.get("rows").unwrap().arr();
    assert_eq!(r[0].get("name").unwrap().str(), Some("Gamma"));
    assert_eq!(r[0].get("level").unwrap().str(), Some("L1"));
}

/// The request text with the two documents as JSON strings.
fn request_with(annot: &str, hits: &str, identity: &str) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    format!(
        "{{\"op\":\"build\",\"annot\":{},\"hits\":{},\"identities\":[{identity}]}}",
        q(annot),
        q(hits)
    )
}
