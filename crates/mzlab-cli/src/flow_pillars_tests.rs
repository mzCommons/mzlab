//! `tp.pillars@1` in a plan (its CLI route: `flow run`): a `.mzfeat` with the blocks `tp/2` and `interp/1` written by the real store on invented rows gives
//! the bytes of the engine called by hand (the function the `.wasm` `flowtab` calls), the same bytes twice, a given threshold reaches the engine, and a
//! table without the blocks fails with the key of the engine.

use std::path::Path;

use mzlab_core::json::Value;
use mzlab_core::samples::{propose, to_json};
use mzlab_feat::flow_pillars::pillars_text;
use mzlab_feat::interp::store::append;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin, Slice};
use mzlab_feat::table::{Aligned, CELL_ABSENT, CELL_DETECTED};
use mzlab_feat::tp::{TpBlock, ST_PARENT, ST_TP};

const NAMES: [&str; 5] = [
    "X_blank",
    "X_TiO2_t000min",
    "X_TiO2_t010min",
    "X_TiO2_t020min",
    "X_TiO2_t040min",
];
const RULES: &[u8] = include_bytes!("../../../TP_Mine/data/regole_tp_3.json");

/// The parent (decays) and a +O product that elutes earlier and rises.
const ROWS: [(f64, f64, [f64; 5]); 2] = [
    (317.1642, 5.0, [1e3, 1e7, 6e6, 3e6, 1e6]),
    (333.1591, 4.5, [1e3, 0.0, 3e5, 7e5, 9e5]),
];

pub(crate) fn tp_file(with_interp: bool) -> Vec<u8> {
    let mut t = Aligned::with_capacity(NAMES.len(), ROWS.len());
    for (mz, rt, a) in ROWS {
        t.mz.push(mz);
        t.rt.push(rt);
        for v in a {
            t.area.push(v);
            t.height.push((v / 10.0) as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state
                .push(if v > 0.0 { CELL_DETECTED } else { CELL_ABSENT });
        }
    }
    t.tp = TpBlock {
        status: vec![ST_PARENT, ST_TP],
        notes: vec![0; 2],
        via: vec![0; 2],
        kinship: vec![0; 2],
        parent_row: 0,
        ..TpBlock::default()
    };
    let inputs = NAMES
        .iter()
        .map(|n| (format!("{n}.mzML"), String::new()))
        .collect();
    let bytes = write_table(
        &t,
        &Recipe::default(),
        &Origin {
            inputs,
            ..Origin::default()
        },
    );
    if !with_interp {
        return bytes;
    }
    let row = "{\"id\":2,\"change\":{\"delta\":\"+O\",\"neutral_formula\":\"C13H24N4O4S\",\"ion_formula\":\"C13H25N4O4S\",\"ppm\":0.3,\"source\":\"rule\",\"alternatives\":[]},\"ms2\":{\"scans\":[{}]},\"vs_parent\":{\"ref\":\"dda\",\"cos_mod\":0.62,\"entropy\":0.5,\"equal\":[100.1],\"shifted\":[132.2],\"losses\":[18.0]},\"hidden\":null}";
    let meta = "{\"version\":1,\"parent\":{\"ion_formula\":\"C13H25N4O3S\",\"mz\":317.1642}}";
    let mut out = Vec::new();
    append(
        &mut Slice(&bytes),
        bytes.len() as u64,
        &mut out,
        meta,
        &[(2, row.to_string())],
    )
    .unwrap();
    out
}

fn samples() -> Vec<u8> {
    let files: Vec<_> = NAMES
        .iter()
        .map(|n| (n.to_string(), String::new(), String::new()))
        .collect();
    to_json(&propose(&files)).into_bytes()
}

fn dir(tag: &str, with_interp: bool) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_pillars_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("lnk.mzfeat"), tp_file(with_interp)).unwrap();
    std::fs::write(d.join("samples.json"), samples()).unwrap();
    d
}

fn plan(params: &str) -> String {
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"lnk.mzfeat","type":"tp"}},{{"name":"samples.json","type":"samples"}}],"steps":[
        {{"id":"p","step":"tp.pillars@1","in":{{"tp":"file:lnk.mzfeat","samples":"file:samples.json"}},"params":{params}}}]}}"#
    )
}

fn run(d: &Path, params: &str) -> String {
    let (run, prov) =
        crate::flow::run_plan(plan(params).as_bytes(), d, &d.join("work"), 1, None).unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    std::fs::read_to_string(d.join("work").join("p.json")).unwrap()
}

fn by_hand(params: &[(String, Value)]) -> String {
    pillars_text(
        params,
        "lnk.mzfeat",
        &tp_file(true),
        Some(&samples()),
        RULES,
    )
    .unwrap()
}

#[test]
fn the_plan_gives_the_engine_text_and_the_same_bytes_twice() {
    let d = dir("default", true);
    // the phase is said, so the RT pillar judges the rows (with nothing said it judges none)
    let reversed = r#"{"phase":"reversed"}"#;
    let got = run(&d, reversed);
    assert_eq!(
        got,
        by_hand(&[("phase".into(), Value::Str("reversed".into()))])
    );
    assert_eq!(got, run(&d, reversed));
    assert!(got.contains("\"schema\":\"pillars/1\""), "{got}");
    assert!(got.contains("\"n_supports\":3"), "{got}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_given_threshold_reaches_the_engine() {
    let d = dir("cos", true);
    let got = run(&d, r#"{"cos_min":0.9,"shared_min":5}"#);
    let want = by_hand(&[
        ("cos_min".into(), Value::Num(0.9)),
        ("shared_min".into(), Value::Num(5.0)),
    ]);
    assert_eq!(got, want);
    assert!(got.contains("\"little_in_common\""), "{got}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_table_without_the_interpretation_fails_with_the_key_of_the_engine() {
    let d = dir("none", false);
    let text = match crate::flow::run_plan(plan("{}").as_bytes(), &d, &d.join("work"), 1, None) {
        Ok((_, prov)) => prov,
        Err(e) => format!("{e:?} {}", e.key),
    };
    assert!(text.contains("error.rete.noInterp"), "{text}");
    let _ = std::fs::remove_dir_all(&d);
}
