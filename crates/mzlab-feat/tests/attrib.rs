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

/// Invented result tables of SIRIUS 6 and GNPS2, with the dirt of real exports: a BOM, Windows line ends, `-Infinity`, an empty score, a row id the table has not.
fn structures() -> String {
    "\u{feff}mappingFeatureId\tname\tmolecularFormula\tsmiles\tInChIkey2D\tConfidenceScoreExact\tConfidenceScoreApproximate\r\n\
     2\tBeta acid\tC9H8O4\tCC(=O)Oc1ccccc1C(=O)O\tAAAAAAAAAAAAAA\t-Infinity\t0.61\r\n\
     1\tAlpha ine\tC8H10N4O2\tCn1cnc2c1c(=O)n(C)c(=O)n2C\tBBBBBBBBBBBBBB\t0.4\t\r\n\
     99\tNobody\tC1\tC\tCCCCCCCCCCCCCC\t0.1\t0.2\r\n"
        .to_string()
}

fn spectral() -> &'static str {
    "mappingFeatureId\treferenceName\tsimilarity\tsharedPeaks\tInChIkey2D\n\
     1\tAlpha ine ref\t0.70\t6\tBBBBBBBBBBBBBB\n\
     1\tAlpha ine ref better\t0.91\t9\tBBBBBBBBBBBBBB\n"
}

fn gnps2() -> &'static str {
    "#Scan#\tCompound_Name\tMQScore\tSharedPeaks\tMassDiff\tSpecMZ\tInChIKey-Planar\tSmiles\n\
     2\tMassbank:Beta acid_CE20\t0.88\t7\t0.0002\t300.2\tAAAAAAAAAAAAAA\tCC\n\
     2\tAnalogue of beta\t0.95\t8\t14.0157\t300.2\tDDDDDDDDDDDDDD\tCCC\n"
}

fn hits_of(v: &Value) -> Vec<(String, String, String)> {
    v.get("hits")
        .unwrap()
        .arr()
        .iter()
        .map(|h| {
            let s = |k: &str| h.get(k).unwrap().str().unwrap().to_string();
            (s("query"), s("name"), s("source"))
        })
        .collect()
}

#[test]
fn result_tables_of_other_programs_come_back_on_the_right_rows() {
    let t = two_rows();
    let files = [structures(), spectral().to_string(), gnps2().to_string()];
    let q = |f: &[String]| {
        let j: Vec<String> = f
            .iter()
            .map(|x| {
                format!(
                    "\"{}\"",
                    x.replace('\\', "\\\\")
                        .replace('\r', "\\r")
                        .replace('\n', "\\n")
                        .replace('\t', "\\t")
                        .replace('"', "\\\"")
                )
            })
            .collect();
        format!("{{\"op\":\"return\",\"files\":[{}]}}", j.join(","))
    };
    let out = attrib::route(&t, &samples(&FILES), &q(&files)).unwrap();
    let v = parse(out.as_bytes()).unwrap();
    assert_eq!(v.get("format").unwrap().str(), Some("candidates/1"));
    let hits = hits_of(&v);
    // one structure per row of the table, the unknown id 99 is not a hit
    assert!(hits.contains(&("2".into(), "Beta acid".into(), "insilico".into())));
    assert!(hits.contains(&("1".into(), "Alpha ine".into(), "insilico".into())));
    assert!(!hits.iter().any(|h| h.0 == "99"));
    // SIRIUS keeps the best similarity per feature
    let sp: Vec<_> = hits.iter().filter(|h| h.2 == "sirius_library").collect();
    assert_eq!(sp.len(), 1);
    assert_eq!(sp[0].1, "Alpha ine ref better");
    // GNPS2: the compound itself (prefix and energy tag taken off) before the analogue with a higher score
    let g: Vec<_> = hits.iter().filter(|h| h.2 == "gnps2").collect();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].1, "Beta acid");
    // what is not a row is counted and named, never dropped in silence
    let rep = v.get("report").unwrap().arr();
    assert_eq!(rep[0].get("unknown").unwrap().f64(), Some(1.0));
    assert_eq!(
        rep[0].get("unknown_ids").unwrap().arr()[0].f64(),
        Some(99.0)
    );
    // -Infinity and an empty score are no score
    let b = v
        .get("hits")
        .unwrap()
        .arr()
        .iter()
        .find(|h| {
            h.get("query").unwrap().str() == Some("2")
                && h.get("source").unwrap().str() == Some("insilico")
        })
        .unwrap();
    assert_eq!(b.get("score_exact").unwrap().f64(), None);
    // the answer is the `hits` of the table: the names reach their rows, a structure of another program is an alternative with its source kept
    let build = format!(
        "{{\"op\":\"build\",\"hits\":\"{}\"}}",
        out.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let d = doc(&t, &FILES, &build);
    let r = d.get("rows").unwrap().arr();
    let alt = |i: usize| -> Vec<String> {
        r[i].get("alternatives")
            .unwrap()
            .arr()
            .iter()
            .map(|a| a.str().unwrap().to_string())
            .collect()
    };
    assert!(alt(0).contains(&"Alpha ine".to_string()));
    assert!(alt(1).contains(&"Beta acid".to_string()));
    assert!(!alt(0).contains(&"Beta acid".to_string()));
}

#[test]
fn a_file_that_is_not_a_result_table_is_refused_and_the_row_order_does_not_matter() {
    let t = two_rows();
    let bad = attrib::route(
        &t,
        &samples(&FILES),
        r#"{"op":"return","files":["a,b\n1,2\n"]}"#,
    );
    assert_eq!(bad.unwrap_err().key, "err.attrib.return");
    let empty = attrib::route(&t, &samples(&FILES), r#"{"op":"return","files":[""]}"#);
    assert_eq!(empty.unwrap_err().key, "err.attrib.return");
    // the same table sorted the other way gives the same hits for each feature
    let (a, b) = (
        "mappingFeatureId\treferenceName\tsimilarity\tsharedPeaks\n1\tOne\t0.5\t3\n2\tTwo\t0.6\t4\n",
        "mappingFeatureId\treferenceName\tsimilarity\tsharedPeaks\n2\tTwo\t0.6\t4\n1\tOne\t0.5\t3\n",
    );
    let run = |x: &str| {
        let req = format!(
            "{{\"op\":\"return\",\"files\":[\"{}\"]}}",
            x.replace('\t', "\\t").replace('\n', "\\n")
        );
        let v = parse(
            attrib::route(&t, &samples(&FILES), &req)
                .unwrap()
                .as_bytes(),
        )
        .unwrap();
        let mut h = hits_of(&v);
        h.sort();
        h
    };
    assert_eq!(run(a), run(b));
}

fn history_of(old: &Aligned, new: &Aligned) -> Value {
    let kept = decide(old, "", 1, "L2");
    let req = format!("{{\"op\":\"build\",\"decisions\":{}}}", Value_str(&kept));
    let out = attrib::route(new, &samples(&FILES), &req).unwrap();
    parse(out.as_bytes()).unwrap()
}

fn one(mz: f64, a: (u8, f32), b: (u8, f32)) -> Row {
    (mz, 7.0, vec![(a.0, 1e6, a.1), (b.0, 1e6, b.1)])
}

#[test]
fn a_new_alignment_says_where_the_peaks_of_a_decided_row_went_and_moves_nothing() {
    let (det, abs) = (CELL_DETECTED, CELL_ABSENT);
    let old = table(&[one(400.0, (det, 7.0), (det, 7.01))]);
    let kind = |v: &Value| {
        let h = v.get("history").unwrap().arr();
        assert_eq!(h.len(), 1, "one decision, one entry");
        h[0].get("kind").and_then(Value::str).unwrap().to_string()
    };
    // the same row: nothing to say
    let same = history_of(&old, &old);
    assert!(same.get("history").unwrap().arr().is_empty());
    // the same peaks under another m/z: the link is the peaks, not the closeness
    let moved = history_of(&old, &table(&[one(400.5, (det, 7.0), (det, 7.01))]));
    assert_eq!(kind(&moved), "same_peaks");
    // the peaks went to two rows: a split, asked for review, and the decision is not moved
    let split = history_of(
        &old,
        &table(&[
            one(400.0, (det, 7.0), (abs, f32::NAN)),
            one(400.0, (abs, f32::NAN), (det, 7.01)),
        ]),
    );
    assert_eq!(kind(&split), "split");
    let h = &split.get("history").unwrap().arr()[0];
    assert_eq!(h.get("rows").unwrap().arr().len(), 2);
    let n = split.get("notices").unwrap().arr();
    assert!(n
        .iter()
        .any(|x| x.get("code").and_then(Value::str) == Some("decision.review")));
    assert!(split.get("review").unwrap().arr().is_empty());
    // the peaks joined other peaks: a merge; a part of them: partial; none: lost
    let one_peak = table(&[one(400.0, (det, 7.0), (abs, f32::NAN))]);
    let merged = history_of(&one_peak, &table(&[one(400.0, (det, 7.0), (det, 7.5))]));
    assert_eq!(kind(&merged), "merged");
    let partial = history_of(&old, &table(&[one(400.0, (det, 7.0), (abs, f32::NAN))]));
    assert_eq!(kind(&partial), "partial");
    let lost = history_of(&old, &table(&[one(400.0, (det, 9.0), (det, 9.1))]));
    assert_eq!(kind(&lost), "lost");
}

#[test]
fn a_table_of_the_other_polarity_is_not_put_on_the_rows() {
    let t = two_rows();
    // the same ids, but the precursor is 2.0 Da away from the row's: the other polarity of the same run
    let other = "#Scan#\tCompound_Name\tMQScore\tSharedPeaks\tMassDiff\tSpecMZ\n\
                 1\tWrong one\t0.9\t6\t0.0001\t198.1\n\
                 2\tRight one\t0.9\t6\t0.0001\t300.2\n";
    let req = format!(
        "{{\"op\":\"return\",\"files\":[\"{}\"]}}",
        other.replace('\n', "\\n").replace('\t', "\\t")
    );
    let out = attrib::route(&t, &samples(&FILES), &req).unwrap();
    let v = parse(out.as_bytes()).unwrap();
    let hits = hits_of(&v);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].1, "Right one");
    let rep = &v.get("report").unwrap().arr()[0];
    assert_eq!(rep.get("matched").unwrap().f64(), Some(1.0));
    assert_eq!(rep.get("mismatch").unwrap().f64(), Some(1.0));
    assert_eq!(rep.get("mismatch_ids").unwrap().arr()[0].f64(), Some(1.0));
}

/// `"order":"evidence"`: a row seen in two files goes before a higher row seen in one, in all the views; ids and keys stay with their row.
#[test]
fn the_rows_come_with_the_best_evidence_first_when_asked() {
    let mut t = table(&[
        (
            200.1,
            5.0,
            vec![(CELL_DETECTED, 9e6, 5.0), (CELL_ABSENT, 0.0, f32::NAN)],
        ),
        (
            300.2,
            6.0,
            vec![(CELL_DETECTED, 1e6, 6.0), (CELL_DETECTED, 1e6, 6.0)],
        ),
        (
            400.3,
            7.0,
            vec![(CELL_DETECTED, 2e6, 7.0), (CELL_DETECTED, 2e6, 7.0)],
        ),
    ]);
    t.height = vec![9e5, 0.0, 1e4, 1e4, 1e4, 2e4];
    let ids = |v: &Value, k: &str| -> Vec<f64> {
        let rows = v.get(k).unwrap().arr().iter();
        rows.map(|r| r.get("id").and_then(Value::f64).unwrap())
            .collect()
    };
    let (plain, best) = (
        doc(&t, &FILES, "{}"),
        doc(&t, &FILES, r#"{"order":"evidence"}"#),
    );
    for view in ["rows", "measures", "evidence"] {
        assert_eq!(ids(&plain, view), [1.0, 2.0, 3.0], "{view}");
        assert_eq!(ids(&best, view), [3.0, 2.0, 1.0], "{view}");
    }
    let at = best.get("order").unwrap().arr().iter();
    assert_eq!(
        at.filter_map(Value::f64).collect::<Vec<_>>(),
        [2.0, 1.0, 0.0]
    );
    assert!(plain.get("order").is_none());
    let uid = |v: &Value, i: usize| v.get("rows").unwrap().arr()[i].get("row_uid").cloned();
    assert_eq!(uid(&plain, 2), uid(&best, 0));
    let table = doc(&t, &FILES, r#"{"order":"table"}"#);
    assert_eq!(ids(&table, "rows"), ids(&plain, "rows"));
    assert!(attrib::route(&t, &samples(&FILES), r#"{"order":"mz"}"#).is_err());
}
