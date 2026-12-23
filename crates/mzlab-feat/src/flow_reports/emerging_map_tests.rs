//! Tracks proposed from synthetic tables: joins, ambiguity, order independence and the report that reads them.
use super::super::input;
use super::*;
use mzlab_core::json::Out;
use mzlab_core::samples::{self, Cell, Sample, Table};

/// A row: (uid, mz, adduct, [(state, apex) per campaign]).
type Row = (&'static str, f64, &'static str, [(&'static str, f64); 3]);

/// One sample per campaign.
fn request(rows: &[Row], reverse: bool) -> String {
    let mut samples = Vec::new();
    for (i, c) in ["a", "b", "c"].iter().enumerate() {
        let mut s = Sample::new(&format!("{c}.mzML"), "", i as u32 + 1);
        s.kind = "sample".into();
        s.sample_id = format!("s{c}");
        s.matrix = "water".into();
        s.set_extra("camp", Cell::Text((*c).into()));
        samples.push(s);
    }
    let uids: Vec<String> = samples.iter().map(input::file_uid).collect();
    let files: Vec<String> = samples
        .iter()
        .zip(&uids)
        .map(|(s, u)| format!(r#"{{"file":"{}","file_uid":"{u}"}}"#, s.file))
        .collect();
    let mut list: Vec<_> = rows.iter().enumerate().collect();
    if reverse {
        list.reverse();
    }
    let r: Vec<String> = list
        .iter()
        .map(|(i, x)| {
            format!(
                r#"{{"id":{},"row_uid":"{}","evidence":"e","level":null,"name":"Signal {}","blank_ratio":0.1,"mz":{},"rt":5,"polarity":"+","adduct":{}}}"#,
                i + 1,
                x.0,
                x.0,
                x.1,
                if x.2.is_empty() { "null".into() } else { format!("\"{}\"", x.2) }
            )
        })
        .collect();
    let m: Vec<String> = list
        .iter()
        .map(|(i, x)| {
            let c: Vec<String> =
                x.3.iter()
                    .map(|(st, a)| {
                        format!(
                            r#"{{"state":"{st}","area":{},"apex":{a}}}"#,
                            if *st == "detected" { "10" } else { "null" }
                        )
                    })
                    .collect();
            format!(r#"{{"id":{},"cells":[{}]}}"#, i + 1, c.join(","))
        })
        .collect();
    let table = samples::table_to_json(&Table {
        samples,
        columns: vec![],
    });
    format!(
        r#"{{"schema":"flow-report-input/1","provenance":{{"schema":"prov/1","plan_sha256":"t"}},
 "columns":{{"campaign":"camp"}},"samples":{table},"settings":{{"campaigns":["a","b","c"]}},
 "attrib":{{"schema":"attrib/1","files":[{}],"rows":[{}],"measures":[{}]}}}}"#,
        files.join(","),
        r.join(","),
        m.join(",")
    )
}

const D: &str = "detected";
const A: &str = "absent";
fn table() -> Vec<Row> {
    vec![
        // the same ion in two rows because the retention time moved: joined, with evidence from the adduct
        ("x1", 300.1000, "[M+H]+", [(D, 5.0), (A, 0.), (A, 0.)]),
        ("x2", 300.1001, "[M+H]+", [(A, 0.), (D, 5.1), (D, 5.1)]),
        // one row, three campaigns: its own track, nothing to join
        ("y", 410.2, "", [(D, 6.0), (D, 6.1), (D, 6.0)]),
        // two rows fit one: ambiguous, both kept
        ("z1", 500.3, "", [(D, 7.0), (A, 0.), (A, 0.)]),
        ("z2", 500.3, "", [(A, 0.), (D, 7.1), (A, 0.)]),
        ("z3", 500.3, "", [(A, 0.), (D, 7.0), (A, 0.)]),
    ]
}

/// The request of the map: the attrib table and the files of the readiness document, as a caller of the CLI builds it.
fn map_request(rev: bool) -> String {
    let req = parse(request(&table(), rev).as_bytes()).unwrap();
    let ready = parse(input::prepare(&req).unwrap().json.as_bytes()).unwrap();
    let mut o = Out::default();
    write_value(
        &mut o,
        &Obj::new()
            .put("attrib", field(&req, "attrib").unwrap().clone())
            .put("files", field(&ready, "files").unwrap().clone())
            .put("settings", field(&req, "settings").unwrap().clone())
            .done(),
    );
    o.0
}
fn out(rev: bool) -> Value {
    parse(run(map_request(rev).as_bytes()).unwrap().as_bytes()).unwrap()
}
fn track_of<'a>(v: &'a Value, row: &str) -> &'a Value {
    array(v, "tracks")
        .unwrap()
        .iter()
        .find(|t| {
            array(t, "rows")
                .unwrap()
                .iter()
                .any(|r| r.str() == Some(row))
        })
        .unwrap()
}

#[test]
fn same_ion_in_rows_that_never_share_a_campaign_is_one_track() {
    let v = out(false);
    let t = track_of(&v, "x1");
    assert_eq!(array(t, "rows").unwrap().len(), 2);
    assert_eq!(t.get("match").unwrap().str(), Some("unique"));
    assert_eq!(t.get("track_id").unwrap().str(), Some("t:x1"));
    assert_eq!(array(track_of(&v, "y"), "rows").unwrap().len(), 1);
    let maps = array(&v, "mappings").unwrap();
    let x: Vec<_> = maps
        .iter()
        .filter(|m| m.get("track_id").unwrap().str() == Some("t:x1"))
        .collect();
    assert_eq!(x.len(), 3, "one mapping per campaign");
    assert!(x.iter().all(|m| array(m, "evidence")
        .unwrap()
        .iter()
        .any(|e| e.str() == Some("adduct"))));
}

#[test]
fn two_rows_that_both_fit_stay_together_as_alternatives() {
    let v = out(false);
    let t = track_of(&v, "z1");
    assert_eq!(t.get("match").unwrap().str(), Some("ambiguous"));
    assert_eq!(array(t, "rows").unwrap().len(), 3);
    let maps = array(&v, "mappings").unwrap();
    let z: Vec<_> = maps
        .iter()
        .filter(|m| m.get("track_id").unwrap().str() == Some("t:z1"))
        .collect();
    assert!(z
        .iter()
        .all(|m| m.get("match").unwrap().str() == Some("ambiguous")
            && !array(m, "alternatives").unwrap().is_empty()));
}

#[test]
fn track_ids_and_mappings_do_not_depend_on_row_order() {
    assert_eq!(out(false), out(true));
}

#[test]
fn the_report_reads_the_proposed_mappings() {
    let v = out(false);
    let req = parse(request(&table(), false).as_bytes()).unwrap();
    let inputs = parse(input::prepare(&req).unwrap().json.as_bytes()).unwrap();
    let settings = Obj::new()
        .put(
            "campaigns",
            Value::Arr(["a", "b", "c"].iter().map(|c| text(c)).collect()),
        )
        .put("mappings", field(&v, "mappings").unwrap().clone())
        .put("sources", Obj::new().put("history", text("test")).done())
        .done();
    let r = super::super::emerging::evaluate(&inputs, &settings).unwrap();
    assert_eq!(array(&r, "tracks").unwrap().len(), 3);
}

/// The answers the browser test of the page draws (invented values): `MZLAB_UPDATE_FIXTURES=1` writes them again.
#[test]
fn the_fixtures_of_the_page_are_the_answers_of_the_engine() {
    let version = |c: &str| {
        Obj::new()
            .put("method", text("m1"))
            .put("sensitivity", text(&format!("s-{c}")))
            .done()
    };
    let campaigns = Value::Arr(["a", "b", "c"].iter().map(|c| text(c)).collect());
    let versions = Obj::new()
        .put("a", version("1"))
        .put("b", version("1"))
        .put("c", version("1"))
        .done();
    let settings = Obj::new()
        .put("campaigns", campaigns.clone())
        .put("drift", Value::Bool(false))
        .put("versions", versions)
        .done();
    let req = parse(request(&table(), false).as_bytes()).unwrap();
    let ready = parse(input::prepare(&req).unwrap().json.as_bytes()).unwrap();
    let ask = Obj::new()
        .put("attrib", field(&req, "attrib").unwrap().clone())
        .put("files", field(&ready, "files").unwrap().clone())
        .put("settings", settings)
        .done();
    let text_of = |v: &Value| {
        let mut o = Out::default();
        write_value(&mut o, v);
        o.0
    };
    let map = run(text_of(&ask).as_bytes()).unwrap();
    let emerging = Obj::new()
        .put("campaigns", campaigns)
        .put(
            "mappings",
            field(&parse(map.as_bytes()).unwrap(), "mappings")
                .unwrap()
                .clone(),
        )
        .put(
            "sources",
            Obj::new().put("history", text("proposed")).done(),
        )
        .done();
    let mut report = Obj::new()
        .put("schema", text("flow-report-input/1"))
        .put("reports", Obj::new().put("emerging", emerging).done());
    for k in ["provenance", "columns", "samples", "attrib"] {
        report = report.put(k, field(&req, k).unwrap().clone());
    }
    let report = text_of(&report.done());
    let result =
        super::super::with_payloads(&super::super::run(report.as_bytes()).unwrap()).unwrap();
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/flow_reports");
    for (name, fresh) in [
        ("emerging_request", report.as_str()),
        ("emerging_map", map.as_str()),
        ("emerging_result", result.as_str()),
    ] {
        let path = dir.join(format!("{name}.json"));
        if std::env::var_os("MZLAB_UPDATE_FIXTURES").is_some() {
            std::fs::write(&path, format!("{}\n", fresh.trim_end())).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap().trim_end(),
            fresh.trim_end(),
            "{name}"
        );
    }
}

fn spectra_of(a: &str, b: &str) -> Value {
    let peaks = |p: &str| format!(r#"{{"spectrum":{{"peaks":{p}}}}}"#);
    let text = format!(r#"{{"spectra":{{"x1":{},"x2":{}}}}}"#, peaks(a), peaks(b));
    parse(text.as_bytes()).unwrap()
}

#[test]
fn spectra_that_agree_count_and_spectra_that_differ_do_not() {
    use super::super::emerging_spectra::check;
    let same = "[[100.0,50.0],[150.05,100.0],[200.1,20.0]]";
    let other = "[[77.0,100.0],[120.3,40.0],[260.9,10.0]]";
    let ok = check(&spectra_of(same, same), &["x1", "x2"]).unwrap();
    assert_eq!(ok.verdict, "agree");
    assert!(ok.similarity.unwrap() > 0.99);
    let no = check(&spectra_of(same, other), &["x1", "x2"]).unwrap();
    assert_eq!(no.verdict, "differ");
    assert_eq!(
        check(&spectra_of(same, same), &["x1"]).unwrap().verdict,
        "single"
    );
    assert_eq!(
        check(&spectra_of(same, same), &["y"]).unwrap().verdict,
        "none"
    );
}
