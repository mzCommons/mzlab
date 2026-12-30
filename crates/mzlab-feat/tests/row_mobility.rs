//! The mobility and the CCS of the rows of a table (`row-mobility/1`): the ions asked of each file, the document made from the answers, and the columns of the
//! exports, written only when the view carries them. Invented values.

use mzlab_core::json::Out;
use mzlab_feat::export::{csv_full, csv_semicolon, Ctx};
use mzlab_feat::row_mobility::route;
use mzlab_feat::samples::{propose, Sample};
use mzlab_feat::table::{Aligned, RowQ, CELL_ABSENT, CELL_DETECTED, CELL_FILLED};
use mzlab_feat::view;

/// Row 1: tallest in the second file. Row 2: the tallest area was filled in, the first file detected it. Row 3: no charge. Row 4: no peak.
fn table() -> Aligned {
    let mut t = Aligned::with_capacity(2, 4);
    let (d, f, no) = (CELL_DETECTED, CELL_FILLED, CELL_ABSENT);
    for (mz, rt, z, cells) in [
        (200.0, 5.0, 1, [(1e6, d), (2e6, d)]),
        (250.0, 6.0, 2, [(1e6, d), (3e6, f)]),
        (300.0, 7.0, 0, [(1e6, d), (0.0, no)]),
        (350.0, 8.0, 1, [(0.0, no), (0.0, no)]),
    ] {
        t.mz.push(mz);
        t.rt.push(rt);
        for (a, state) in cells {
            t.area.push(a);
            t.height.push(1e5);
            let seen = state == CELL_DETECTED;
            t.apex_rt.push(if seen { rt as f32 } else { f32::NAN });
            t.width.push(if seen { 0.5 } else { f32::NAN });
            t.state.push(state);
        }
        t.meta.push(&RowQ {
            rt_lo: rt as f32 - 0.5,
            rt_hi: rt as f32 + 0.5,
            charge: z,
            ..RowQ::NONE
        });
    }
    t
}

fn samples() -> Vec<Sample> {
    let f = ["s1.mzML", "s2.mzML"].map(|n| (n.to_string(), "00".repeat(32)));
    propose(&f)
}

fn quoted(s: &str) -> String {
    Out::default().str(s).0.clone()
}

/// The request with the answers of the two files; `second` is the whole entry of the second one.
fn joined(z: u32, second: &str) -> String {
    let first = r#"{"schema":"mobility-rows/1","unit":"k0","ppm":20,"gas":28.0134,"temp":305,"rows":[[2,0.9,0.02,380.5],[3,1.1,null,null]]}"#;
    let req = format!(
        r#"{{"op":"join","z":{z},"answers":[{{"file":0,"answer":{}}},{second}]}}"#,
        quoted(first)
    );
    route(&table(), &samples(), &req).unwrap()
}

#[test]
fn each_row_is_read_in_the_file_where_it_is_tallest() {
    let ask = |z: u32| route(&table(), &samples(), &format!(r#"{{"op":"ask","z":{z}}}"#)).unwrap();
    assert_eq!(
        ask(0),
        r#"{"files":[{"file":0,"ions":[[2,250,5.75,6.25,2],[3,300,6.75,7.25,0]],"name":"s1.mzML"},{"file":1,"ions":[[1,200,4.75,5.25,1]],"name":"s2.mzML"}]}"#
    );
    // the charge the user gives is only for the rows that have none
    assert_eq!(ask(1), ask(0).replace("7.25,0]", "7.25,1]"));
}

#[test]
fn the_document_says_what_is_missing_and_why() {
    let doc = joined(0, r#"{"file":1,"error":"err.mobility.none"}"#);
    let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["schema"], "row-mobility/1");
    assert_eq!(v["missing"]["1"], "err.mobility.none");
    assert_eq!(v["empty"], 2);
    assert_eq!(v["rows"]["2"]["ccs"], 380.5);
    assert_eq!(v["rows"]["3"]["why"], "charge");
    assert!(v["rows"]["2"].get("why").is_none());
    // a file can answer in parts, in any order
    let part = quoted(r#"{"schema":"mobility-rows/1","unit":"k0","rows":[[1,1.2,null,300]]}"#);
    let two = format!(r#"{{"file":1,"error":"err.mobility.none"}},{{"file":1,"answer":{part}}}"#);
    let v: serde_json::Value = serde_json::from_str(&joined(0, &two)).unwrap();
    assert_eq!(
        (&v["missing"], &v["empty"]),
        (&serde_json::json!({}), &1.into())
    );
    // a file with drift times is not mixed with one in 1/K0
    let ms = quoted(r#"{"schema":"mobility-rows/1","unit":"ms","rows":[[1,20.5,1,null]]}"#);
    let doc = joined(0, &format!(r#"{{"file":1,"answer":{ms}}}"#));
    let v: serde_json::Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(
        (&v["missing"]["1"], &v["empty"]),
        (&"unit".into(), &2.into())
    );
}

#[test]
fn a_drift_time_has_the_ccs_of_the_calibration_of_its_file() {
    let of = |rows: &str, more: &str| {
        quoted(&format!(
            r#"{{"schema":"mobility-rows/1","unit":"ms","ppm":20,"gas":28.0134,"temp":305{more},"rows":[{rows}]}}"#
        ))
    };
    let cal = r#"{"coefficient":300,"exponent":0.5,"t0":-1.5}"#;
    let with = of("[1,5.5,0.5,120.25]", &format!(r#","calibration":{cal}"#));
    let without = of("[2,6.5,0.5,null],[3,7.5,null,null]", "");
    let doc = |a: &str| {
        let req = format!(
            r#"{{"op":"join","z":0,"answers":[{{"file":0,"answer":{without}}},{{"file":1,"answer":{a}}}]}}"#
        );
        let text = route(&table(), &samples(), &req).unwrap();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };
    let v = doc(&with);
    let want: serde_json::Value = serde_json::from_str(&format!(r#"{{"1":{cal}}}"#)).unwrap();
    assert_eq!(v["calibrations"], want);
    assert_eq!(v["rows"]["1"]["ccs"], 120.25);
    // no calibration, and no charge
    assert_eq!(
        (&v["rows"]["2"]["why"], &v["rows"]["3"]["why"]),
        (&"unit".into(), &"charge".into())
    );
    let v = doc(&of("[1,5.5,0.5,null]", ""));
    assert!(v.get("calibrations").is_none());
}

#[test]
fn the_exports_get_the_columns_and_a_plain_view_keeps_its_bytes() {
    let (t, s) = (table(), samples());
    let doc = joined(0, r#"{"file":1,"error":"err.mobility.none"}"#);
    let ctx = |view| Ctx {
        table: &t,
        samples: &s,
        view: Some(view),
        table_sha256: "",
        polarity: 1,
    };
    let plain = view::from_spec(&t, &s, b"{}").unwrap();
    let with = view::from_spec(&t, &s, format!(r#"{{"mobility":{doc}}}"#).as_bytes()).unwrap();
    assert!(!plain.spec_json().contains("mobility"));
    let again = view::from_spec(&t, &s, with.spec_json().as_bytes()).unwrap();
    assert_eq!(with.digest(&t), again.digest(&t));
    assert_ne!(with.digest(&t), plain.digest(&t));
    for (a, b, sep) in [
        (
            csv_full(&ctx(&with), false),
            csv_full(&ctx(&plain), false),
            ",",
        ),
        (csv_semicolon(&ctx(&with)), csv_semicolon(&ctx(&plain)), ";"),
    ] {
        let ends = [
            "mobility_k0,mobility_width,ccs",
            ",,",
            "0.9,0.02,380.5",
            "1.1,,",
            ",,",
        ];
        for ((x, y), end) in a.lines().zip(b.lines()).zip(ends) {
            assert_eq!(x, format!("{y}{sep}{}", end.replace(',', sep)));
        }
    }
    let odd = view::from_spec(&t, &s, br#"{"mobility":{"unit":"cm","rows":{}}}"#);
    assert_eq!(odd.err().unwrap().key, "error.badView");
}

#[test]
fn a_request_that_is_not_one_is_refused() {
    for (req, key) in [
        (r#"{"op":"zap"}"#, "err.request.badValue"),
        (r#"{"op":"ask","z":1.5}"#, "err.request.badValue"),
        (
            r#"{"op":"join","answers":[{"file":9,"error":"x"}]}"#,
            "err.request.badValue",
        ),
        (
            r#"{"op":"join","answers":[{"file":0,"error":"x"}]}"#,
            "err.mobility.none",
        ),
    ] {
        assert_eq!(
            route(&table(), &samples(), req).unwrap_err().key,
            key,
            "{req}"
        );
    }
}
