//! The response of each file (FILE-RESPONSE-EVIDENCE) in the plans of `table.compare@1` and `table.kinetic_class@1` (`flow run`): a series of invented rows with
//! one file injected at 0.4 of the others. The engine text is the one the browser module writes, the file is named in `warnings`, and no row or class changes.

use std::path::Path;

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::flow_compare::compare_text;
use mzlab_feat::flow_kinetic_class::kinetic_class_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

/// name, kind, series, time in minutes, response of the file against the series
const FILES: [(&str, &str, &str, Option<f64>, f64); 7] = [
    ("T0", "t0", "", Some(0.0), 1.0),
    ("BLK", "blank", "", None, 0.0),
    ("A_10", "sample", "A", Some(10.0), 1.0),
    ("A_30", "sample", "A", Some(30.0), 1.0),
    ("A_60", "sample", "A", Some(60.0), 0.4),
    ("A_120", "sample", "A", Some(120.0), 1.0),
    ("A_240", "sample", "A", Some(240.0), 1.0),
];

/// Areas of the ten background ions (steady, one level each) and of a product that grows with time.
fn table() -> Vec<u8> {
    let mut t = Aligned::with_capacity(FILES.len(), 11);
    let mut rows: Vec<Vec<f64>> = (0..10)
        .map(|i| {
            let level = 2e5 * (1.0 + i as f64);
            FILES.iter().map(|f| level * f.4).collect()
        })
        .collect();
    rows.push(vec![0.0, 0.0, 1e4, 4e4, 2e5, 6e5, 9e5]);
    for (i, areas) in rows.iter().enumerate() {
        t.mz.push(300.0 + i as f64);
        t.rt.push(5.0 + i as f64 * 0.1);
        for &a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(5.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let origin = Origin {
        inputs: FILES
            .iter()
            .map(|f| (f.0.to_string(), String::new()))
            .collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn samples() -> Vec<u8> {
    let all: Vec<Sample> = FILES
        .iter()
        .enumerate()
        .map(|(i, (name, kind, series, time, _))| {
            let mut s = Sample::new(name, "", i as u32 + 1);
            s.kind = kind.to_string();
            s.series = series.to_string();
            s.set_time(*time, "min");
            s
        })
        .collect();
    to_json(&all).into_bytes()
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_fileresp_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("table.mzfeat"), table()).unwrap();
    std::fs::write(d.join("samples.json"), samples()).unwrap();
    d
}

fn run(d: &Path, step: &str, params: &str) -> String {
    let plan = format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}},{{"name":"samples.json","type":"samples"}}],"steps":[
        {{"id":"k","step":"{step}","in":{{"table":"file:table.mzfeat","samples":"file:samples.json"}},"params":{params}}}]}}"#
    );
    let (run, prov) = crate::flow::run_plan(plan.as_bytes(), d, &d.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    std::fs::read_to_string(d.join("work").join("k.json")).unwrap()
}

fn evidence(doc: &Value) -> &Value {
    doc.get("choices")
        .unwrap()
        .arr()
        .iter()
        .find(|c| c.get("key").and_then(Value::str) == Some("file_response"))
        .and_then(|c| c.get("value"))
        .expect("file_response in choices")
}

/// The file named in the only warning, and the response of every file of the series by name.
fn check(doc: &Value) {
    let files = evidence(doc).get("files").unwrap().arr();
    // the series is the T0 file and the five treated files, never the blank
    let got: Vec<(&str, f64)> = files
        .iter()
        .map(|f| {
            (
                f.get("file").and_then(Value::str).unwrap(),
                f.get("response").and_then(Value::f64).unwrap(),
            )
        })
        .collect();
    assert_eq!(got.len(), 6, "{got:?}");
    assert!(got.iter().all(|(n, _)| *n != "BLK"));
    for (name, r) in got {
        let want = if name == "A_60" { 0.4 } else { 1.0 };
        assert!((r - want).abs() < 1e-9, "{name}: {r}");
    }
    let warnings = doc.get("warnings").unwrap().arr();
    assert_eq!(warnings.len(), 1);
    let p = warnings[0].get("params").unwrap();
    assert_eq!(p.get("file").and_then(Value::str), Some("A_60"));
    assert_eq!(p.get("state").and_then(Value::str), Some("low"));
}

#[test]
fn the_kinetic_class_plan_names_the_low_file_and_keeps_the_classes() {
    let d = dir("kin");
    let got = run(&d, "table.kinetic_class@1", "{}");
    let by_hand = kinetic_class_text(&[], "table.mzfeat", &table(), Some(&samples())).unwrap();
    assert_eq!(got, by_hand);
    let doc = parse(got.as_bytes()).unwrap();
    check(&doc);
    // a band of 0.3 leaves the file alone and changes no row
    let wide = run(&d, "table.kinetic_class@1", r#"{"response_band":0.3}"#);
    let wide = parse(wide.as_bytes()).unwrap();
    assert!(wide.get("warnings").unwrap().arr().is_empty());
    assert_eq!(doc.get("rows"), wide.get("rows"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_compare_plan_names_the_low_file_and_keeps_the_rows() {
    let d = dir("cmp");
    let params = r#"{"ref":"role:t0","blank":"role:blank"}"#;
    let got = run(&d, "table.compare@1", params);
    let p: Vec<(String, Value)> = vec![
        ("ref".into(), Value::Str("role:t0".into())),
        ("blank".into(), Value::Str("role:blank".into())),
    ];
    let by_hand = compare_text(&p, "table.mzfeat", &table(), Some(&samples())).unwrap();
    assert_eq!(got, by_hand);
    let doc = parse(got.as_bytes()).unwrap();
    check(&doc);
    let wide = run(
        &d,
        "table.compare@1",
        r#"{"ref":"role:t0","blank":"role:blank","response_band":0.3}"#,
    );
    let wide = parse(wide.as_bytes()).unwrap();
    assert!(wide.get("warnings").unwrap().arr().is_empty());
    assert_eq!(doc.get("rows"), wide.get("rows"));
    let _ = std::fs::remove_dir_all(&d);
}
