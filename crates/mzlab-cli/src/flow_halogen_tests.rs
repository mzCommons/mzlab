//! `table.halogen@1` in a plan: a `.mzfeat` written by the real store on invented rows (a Cl2 compound with its M+2 and M+4, a CF2 series) gives the
//! same text as the engine called by hand, the parameters reach the engine, a text that is no unit is refused by the plan check, and a second run writes the same bytes.

use std::path::Path;

use mzlab_core::json::Value;
use mzlab_feat::halogen::halogen_text;
use mzlab_feat::recipe::Recipe;
use mzlab_feat::store::{write_table, Origin};
use mzlab_feat::table::{Aligned, CELL_DETECTED};

const CL: f64 = 1.99705;
const CF2: f64 = 49.996806;

/// (m/z, RT, share, profile): M, M+2, M+4 of a Cl2 compound over four files, then five members of a CF2 series.
fn rows() -> Vec<(f64, f64, f64, usize)> {
    let mut v = vec![
        (301.0123, 5.0, 1.0, 0),
        (301.0123 + CL, 5.0, 0.64, 0),
        (301.0123 + 2.0 * CL, 5.0, 0.102, 0),
    ];
    v.extend((0..5).map(|k| (613.0 + CF2 * k as f64, 2.0 + 0.6 * k as f64, 0.5, 1)));
    v
}

fn table() -> Vec<u8> {
    let profile = [[1.0, 2.0, 3.0, 4.0], [4.0, 1.0, 3.0, 2.0]];
    let mut t = Aligned::with_capacity(4, rows().len());
    for (mz, rt, share, p) in rows() {
        t.mz.push(mz);
        t.rt.push(rt);
        for level in profile[p] {
            let h = 1e5 * level * share;
            t.area.push(h * 6.0);
            t.height.push(h as f32);
            t.apex_rt.push(rt as f32);
            t.width.push(0.1);
            t.state.push(CELL_DETECTED);
        }
    }
    let origin = Origin {
        inputs: (0..4)
            .map(|k| (format!("a{k}.mzML"), String::new()))
            .collect(),
        ..Origin::default()
    };
    write_table(&t, &Recipe::default(), &origin)
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mzlab_cli_halogen_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    std::fs::write(d.join("table.mzfeat"), table()).unwrap();
    d
}

fn plan(params: &str) -> String {
    format!(
        r#"{{"format":"mzflow/2","inputs":[{{"name":"table.mzfeat","type":"table"}}],"steps":[
        {{"id":"h","step":"table.halogen@1","in":{{"table":"file:table.mzfeat"}},"params":{params}}}]}}"#
    )
}

fn run(d: &Path, params: &str) -> Result<String, String> {
    let (run, prov) = crate::flow::run_plan(plan(params).as_bytes(), d, &d.join("work"), 1, None)
        .map_err(|e| e.key.to_string())?;
    if !run.skipped.is_empty() || prov.contains("\"error\"") {
        return Err(prov);
    }
    Ok(std::fs::read_to_string(d.join("work").join("h.json")).unwrap())
}

fn by_hand(params: &[(&str, Value)]) -> String {
    let p: Vec<(String, Value)> = params
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    halogen_text(&p, &table()).unwrap()
}

#[test]
fn the_plan_gives_the_engine_text_and_the_same_bytes_twice() {
    let d = dir("default");
    let got = run(&d, "{}").unwrap();
    assert_eq!(got, by_hand(&[]));
    assert!(got.contains("\"call\":\"Cl2\""), "{got}");
    assert!(got.contains("\"unit\":\"CF2\""), "{got}");
    assert_eq!(got, run(&d, "{}").unwrap());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_parameter_reaches_the_engine() {
    let d = dir("params");
    let only = run(&d, r#"{"series":"CH2","groups":false}"#).unwrap();
    assert_eq!(
        only,
        by_hand(&[
            ("series", Value::Str("CH2".into())),
            ("groups", Value::Bool(false))
        ])
    );
    assert!(
        only.contains("\"groups\":[]") && only.contains("\"series\":[]"),
        "{only}"
    );
    let members = run(&d, r#"{"min_members":6}"#).unwrap();
    assert_eq!(members, by_hand(&[("min_members", Value::Num(6.0))]));
    assert!(members.contains("\"short_chains\":1"), "{members}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_unit_is_any_formula_and_another_text_is_refused_by_the_check() {
    let d = dir("unit");
    let got = run(&d, r#"{"series":"C2F4"}"#).unwrap();
    assert_eq!(got, by_hand(&[("series", Value::Str("C2F4".into()))]));
    assert!(got.contains("\"unit\":\"C2F4\""), "{got}");
    // refused before the engine runs
    let err = run(&d, r#"{"series":"PEG"}"#).unwrap_err();
    assert_eq!(err, "err.flow.check");
    let _ = std::fs::remove_dir_all(&d);
}
