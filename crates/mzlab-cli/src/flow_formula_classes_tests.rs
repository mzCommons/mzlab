//! `formula.classes@1` in a plan: the three files `flow run` writes are those of the engine called by hand.

use mzlab_core::json::Value;
use mzlab_feat::flow_formula_ms1::classes::classes_texts;
use mzlab_feat::flow_formula_ms1::ms1_join;

const TABLE: &str = "id,mz,rt,datafile:one:area\n1,61,1,4\n2,93,2,6\n";
const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"t.csv","type":"table"},{"name":"f.json","type":"formulas"}],"steps":[{"id":"x","step":"formula.classes@1","params":{"oc_max":0.9},"in":{"table":"file:t.csv","formulas":"file:f.json"}}]}"#;

#[test]
fn the_plan_writes_the_files_of_the_engine() {
    let d = std::env::temp_dir().join(format!("mzlab_cli_classes_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("work")).unwrap();
    let hit = |id: &str, f: &str| {
        format!(
            r#"{{"id":"{id}","result":{{"chosen":0,"candidates":[{{"formula":"{f}","rdb":0}}]}}}}"#
        )
    };
    let formulas = ms1_join(&[hit("1", "C2H6O"), hit("2", "CH2O")]);
    std::fs::write(d.join("t.csv"), TABLE).unwrap();
    std::fs::write(d.join("f.json"), &formulas).unwrap();
    let (run, prov) =
        crate::flow::run_plan_cached(PLAN.as_bytes(), &d, &d.join("work"), 1, None, Some(false))
            .unwrap();
    assert!(
        run.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let params = [("oc_max".to_string(), Value::Num(0.9))];
    let by_hand = classes_texts(&params, TABLE.as_bytes(), formulas.as_bytes()).unwrap();
    let w = |n: &str| std::fs::read(d.join("work").join(n)).unwrap();
    assert_eq!(w("x.classes.samples.csv"), by_hand.samples.as_bytes());
    assert_eq!(w("x.classes.features.csv"), by_hand.features.as_bytes());
    assert_eq!(w("x.classes.xlsx"), by_hand.workbook);
    assert!(by_hand.features.contains("outside_limits"));
    let _ = std::fs::remove_dir_all(&d);
}
