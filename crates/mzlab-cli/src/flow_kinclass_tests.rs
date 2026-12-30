//! `table.kinetic_class@1` in a plan (the CLI route of the step: `flow run`): a `.mzfeat` written by the real store on invented rows and a samples file give the same
//! bytes as the engine called by hand (the text the browser module writes), a given threshold reaches the engine, a second run writes the same bytes, and an input without
//! a treated sample fails with the key of the engine.

use std::path::Path;

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::flow_kinetic_class::kinetic_class_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

/// name, kind, series, time in minutes
const FILES: [(&str, &str, &str, Option<f64>); 8] = [
    ("T0", "t0", "", Some(0.0)),
    ("BLK", "blank", "", None),
    ("A_10", "sample", "A", Some(10.0)),
    ("A_30", "sample", "A", Some(30.0)),
    ("A_60", "sample", "A", Some(60.0)),
    ("A_120", "sample", "A", Some(120.0)),
    ("A_240", "sample", "A", Some(240.0)),
    ("A_x", "sample", "A", None),
];

/// Areas in the order of `FILES`: a feature that rises and falls, one that decays from T0, one that stays flat (A_x has no time: its 9e9 is never a point).
const ROWS: [[f64; 8]; 3] = [
    [0.0, 1e3, 1e5, 6e5, 9e5, 4e5, 5e4, 9e9],
    [1e6, 1e3, 8e5, 5e5, 2e5, 5e4, 1e4, 9e9],
    [5e5, 1e3, 5e5, 5e5, 5e5, 5e5, 5e5, 9e9],
];

fn table() -> Vec<u8> {
    let mut t = Aligned::with_capacity(FILES.len(), ROWS.len());
    for (i, areas) in ROWS.iter().enumerate() {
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
        .map(|(i, (name, kind, series, time))| {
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
    let d = std::env::temp_dir().join(format!("mzlab_cli_kinclass_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("table.mzfeat"), table()).unwrap();
    std::fs::write(d.join("samples.json"), samples()).unwrap();
    d
}

fn plan(params: &str, with_samples: bool) -> String {
    let (input, wire) = if with_samples {
        (
            r#",{"name":"samples.json","type":"samples"}"#,
            r#","samples":"file:samples.json""#,
        )
    } else {
        ("", "")
    };
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}}{input}],"steps":[
        {{"id":"k","step":"table.kinetic_class@1","in":{{"table":"file:table.mzfeat"{wire}}},"params":{params}}}]}}"#
    )
}

fn run(d: &Path, params: &str) -> String {
    let (run, prov) =
        crate::flow::run_plan(plan(params, true).as_bytes(), d, &d.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    std::fs::read_to_string(d.join("work").join("k.json")).unwrap()
}

fn by_hand(params: &[(String, Value)]) -> String {
    kinetic_class_text(params, "table.mzfeat", &table(), Some(&samples())).unwrap()
}

#[test]
fn the_plan_gives_the_engine_text_and_the_same_bytes_twice() {
    let d = dir("default");
    let got = run(&d, "{}");
    assert_eq!(got, by_hand(&[]));
    assert_eq!(got, run(&d, "{}"));
    let doc = parse(got.as_bytes()).unwrap();
    assert_eq!(
        doc.get("schema").and_then(Value::str),
        Some("kinetic-class/1")
    );
    let classes: Vec<&str> = doc
        .get("rows")
        .unwrap()
        .arr()
        .iter()
        .map(|r| r.get("class").and_then(Value::str).unwrap())
        .collect();
    assert_eq!(classes, ["bell", "decreasing", "background"]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_given_threshold_reaches_the_engine() {
    let d = dir("factor");
    let got = run(&d, r#"{"factor":1000000}"#);
    assert_eq!(got, by_hand(&[("factor".to_string(), Value::Num(1e6))]));
    assert!(!got.contains("\"class\":\"bell\""), "{got}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_input_with_no_treated_sample_fails_with_the_key_of_the_engine() {
    let d = dir("none");
    // a samples file that lists no sample: nothing is treated
    std::fs::write(d.join("samples.json"), to_json(&[]).into_bytes()).unwrap();
    let r = crate::flow::run_plan(plan("{}", true).as_bytes(), &d, &d.join("work"), 1, None);
    let text = match r {
        Ok((_, prov)) => prov,
        Err(e) => format!("{e:?} {}", e.key),
    };
    assert!(text.contains("err.kinclass.noTreated"), "{text}");
    let _ = std::fs::remove_dir_all(&d);
}

fn plan_cols(d: &Path, on: &str) -> (String, std::path::PathBuf) {
    let p = format!(r#"{{"columns":"{on}"}}"#);
    let (_, prov) =
        crate::flow::run_plan(plan(&p, true).as_bytes(), d, &d.join("work"), 1, None).unwrap();
    (prov, d.join("work").join("k.features.mzfeat"))
}

#[test]
fn columns_off_writes_no_table_and_the_report_does_not_change() {
    let d = dir("coloff");
    let (_, table) = plan_cols(&d, "off");
    assert!(!table.exists());
    assert_eq!(
        std::fs::read_to_string(d.join("work").join("k.json")).unwrap(),
        by_hand(&[])
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn columns_on_writes_the_same_rows_with_the_class_and_na_is_never_zero() {
    use mzlab_feat::kin_block::KIN_CLASSES;
    let d = dir("colon");
    let (prov, path) = plan_cols(&d, "on");
    assert!(!prov.contains("\"error\""), "{prov}");
    let bytes = std::fs::read(&path).unwrap();
    // the same bytes the engine function gives (the function the .wasm calls)
    let params = [("columns".to_string(), Value::Str("on".into()))];
    let by = mzlab_feat::flow_kinetic_cols::kinetic_class_table(
        &params,
        "table.mzfeat",
        &table(),
        Some(&samples()),
        None,
    )
    .unwrap();
    assert_eq!(bytes, by);
    let k = mzlab_feat::store::read_kin(&bytes).unwrap();
    let (t, _) = mzlab_feat::store::read_table(&bytes).unwrap();
    let (t0, _) = mzlab_feat::store::read_table(&table()).unwrap();
    assert_eq!((t.mz.clone(), t.area.clone()), (t0.mz, t0.area));
    let report = parse(by_hand(&[]).as_bytes()).unwrap();
    let want: Vec<&str> = report
        .get("rows")
        .unwrap()
        .arr()
        .iter()
        .map(|r| r.get("class").and_then(Value::str).unwrap())
        .collect();
    let got: Vec<&str> = k.class.iter().map(|&c| KIN_CLASSES[c as usize]).collect();
    assert_eq!(got, want);
    // a background row has no t1/2: NaN, not 0
    assert!(k
        .t_half
        .iter()
        .zip(&k.class)
        .any(|(h, &c)| c == 3 && h.is_nan()));
    assert!(k.t_half.iter().all(|h| h.is_nan() || *h > 0.0));
    let _ = std::fs::remove_dir_all(&d);
}
