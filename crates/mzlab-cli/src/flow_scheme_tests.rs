//! `tp.scheme@1` in a plan (its CLI route: `flow run`): after a `tp.network` of the same table it writes the table and the figure of the engine called by hand (the
//! function the `.wasm` `flowscheme` calls), the figure as its second output, and `arcs` reaches the engine.

use crate::flow_tablecmp::pillars_tests::tp_file;
use mzlab_feat::flow_scheme::scheme_texts;

#[test]
fn a_plan_writes_the_table_and_the_figure_of_the_engine() {
    let d = std::env::temp_dir().join(format!("mzlab_cli_scheme_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let work = d.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(d.join("lnk.mzfeat"), tp_file(true)).unwrap();
    let levels = r#"{"format":"annot/1","rows":[{"id":"2","level":"2b"}]}"#;
    std::fs::write(d.join("levels.json"), levels).unwrap();
    let plan = |arcs: &str| {
        format!(
            r#"{{"format":"mzflow/2","inputs":[{{"name":"lnk.mzfeat","type":"tp"}},{{"name":"levels.json","type":"annot"}}],"steps":[
            {{"id":"n","step":"tp.network@1","in":{{"tp":"file:lnk.mzfeat","table":"file:lnk.mzfeat"}}}},
            {{"id":"s","step":"tp.scheme@1","in":{{"tp":"file:lnk.mzfeat","network":"n.network","levels":"file:levels.json"}},"params":{{"arcs":"{arcs}"}}}}]}}"#
        )
    };
    let run = |arcs: &str| crate::flow::run_plan(plan(arcs).as_bytes(), &d, &work, 1, None);
    let (r, prov) = run("main").unwrap();
    assert!(
        r.skipped.is_empty() && !prov.contains("\"error\""),
        "{prov}"
    );
    let read = |n: &str| std::fs::read_to_string(work.join(n)).unwrap();
    let made = scheme_texts(
        &[],
        &tp_file(true),
        Some(read("n.json").as_bytes()),
        Some(levels.as_bytes()),
        super::RULES,
    )
    .unwrap();
    assert_eq!((read("s.csv"), read("s.svg")), (made.csv, made.svg));
    assert!(read("s.csv").contains("Parent,TP 333,1,2,hydroxylation"));
    assert!(read("s.csv").contains(",rule+network,") && read("s.svg").contains("Level 2b"));
    assert!(prov.contains("s.figure"), "{prov}");
    let refused = run("some").err().map(|e| e.to_json()).unwrap();
    assert!(refused.contains("s:err.flow.param.range"), "{refused}");
    let _ = std::fs::remove_dir_all(&d);
}
