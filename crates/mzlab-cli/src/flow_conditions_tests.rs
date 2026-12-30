//! `table.conditions@1` in a plan (its CLI route: `flow run`, `flow auto`, `flow batch`): a `.mzfeat` of invented rows and a samples file without times give the
//! same bytes as the engine called by hand (the text the browser module writes), on both ports, and the parameters of the plan reach the engine.

use std::path::Path;

use mzlab_core::json::{parse, Value};
use mzlab_core::samples::{to_json, Sample};
use mzlab_feat::flow_conditions::{conditions_csv, conditions_text};
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};

/// name, kind, series
const FILES: [(&str, &str, &str); 5] = [
    ("ctrl", "dark", ""),
    ("blk", "blank", ""),
    ("acid_1", "sample", "acid"),
    ("base_1", "sample", "base"),
    ("heat_1", "sample", "heat"),
];

/// Areas in the order of `FILES`: a row of one condition, one of three, one the control has too.
const ROWS: [[f64; 5]; 3] = [
    [0.0, 0.0, 9e4, 0.0, 0.0],
    [0.0, 0.0, 5e4, 6e4, 7e4],
    [4e4, 0.0, 5e4, 0.0, 4e5],
];

fn table() -> Vec<u8> {
    let mut t = Aligned::with_capacity(FILES.len(), ROWS.len());
    for (i, areas) in ROWS.iter().enumerate() {
        t.mz.push(250.0 + i as f64);
        t.rt.push(4.0 + i as f64 * 0.2);
        for &a in areas {
            t.area.push(a);
            t.height.push((a / 10.0) as f32);
            t.apex_rt.push(4.0);
            t.width.push(0.1);
            t.state
                .push(if a > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    let inputs = FILES
        .iter()
        .map(|f| (f.0.to_string(), String::new()))
        .collect();
    write_table(
        &t,
        &Recipe::default(),
        &Origin {
            inputs,
            ..Origin::default()
        },
    )
}

fn samples(files: &[(&str, &str, &str)]) -> Vec<u8> {
    let all: Vec<Sample> = files
        .iter()
        .enumerate()
        .map(|(i, (name, kind, series))| {
            let mut s = Sample::new(name, "", i as u32 + 1);
            s.kind = kind.to_string();
            s.series = series.to_string();
            s
        })
        .collect();
    to_json(&all).into_bytes()
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_conditions_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("table.mzfeat"), table()).unwrap();
    std::fs::write(d.join("samples.json"), samples(&FILES)).unwrap();
    d
}

fn plan(params: &str) -> String {
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}},{{"name":"samples.json","type":"samples"}}],"steps":[
        {{"id":"c","step":"table.conditions@1","in":{{"table":"file:table.mzfeat","samples":"file:samples.json"}},"params":{params}}}]}}"#
    )
}

/// The report and the sheet of one run.
fn run(d: &Path, params: &str) -> (String, String) {
    let (run, prov) =
        crate::flow::run_plan(plan(params).as_bytes(), d, &d.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let read = |n: &str| std::fs::read_to_string(d.join("work").join(n)).unwrap();
    (read("c.json"), read("c.csv"))
}

fn by_hand(params: &[(String, Value)]) -> (String, String) {
    let s = samples(&FILES);
    let text = conditions_text(params, "table.mzfeat", &table(), Some(&s)).unwrap();
    let sheet = conditions_csv(&text).unwrap();
    (text, sheet)
}

#[test]
fn the_plan_gives_the_engine_text_and_the_same_bytes_twice() {
    let d = dir("default");
    let got = run(&d, "{}");
    assert_eq!(got, by_hand(&[]));
    assert_eq!(got, run(&d, "{}"));
    let doc = parse(got.0.as_bytes()).unwrap();
    assert_eq!(doc.get("schema").and_then(Value::str), Some("conditions/1"));
    let rows = doc.get("rows").unwrap().arr();
    let n: Vec<f64> = rows
        .iter()
        .map(|r| r.get("n_present").and_then(Value::f64).unwrap())
        .collect();
    assert_eq!(n, [1.0, 3.0, 2.0]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_conditions_of_the_plan_reach_the_engine() {
    let d = dir("given");
    let got = run(&d, r#"{"conditions":"warm=heat*,ctrl;wet=acid*,base*"}"#);
    let given = Value::Str("warm=heat*,ctrl;wet=acid*,base*".into());
    assert_eq!(got, by_hand(&[("conditions".to_string(), given)]));
    assert!(got
        .1
        .starts_with("id,mz,rt_min,treated_only,n_present,warm:state"));
    let _ = std::fs::remove_dir_all(&d);
}
