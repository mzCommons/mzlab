//! `flow report --facts` and `--check` on a run of the synthetic identification fixture: the facts pass their own check, an invented number is exit 3.

use mzlab_core::json::{parse, Value};

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"q.mgf","type":"spectra"},{"name":"lib.msp","type":"library"}],"steps":[
{"id":"m","step":"spectra.match@1","in":{"query":"file:q.mgf","library":"file:lib.msp"}}]}"#;

#[test]
fn the_facts_pass_and_an_invented_number_is_refused() {
    let dir = crate::flow_ident_tests::fixture("facts");
    let work = dir.join("work");
    let (_, prov) = crate::flow::run_plan(PLAN.as_bytes(), &dir, &work, 1, None).unwrap();
    std::fs::write(work.join("prov.json"), prov).unwrap();
    let (w, md) = (work.to_str().unwrap(), dir.join("m.md"));
    let md = md.to_str().unwrap();
    let run = |a: &[&str]| {
        let all = [&["flow", "report", w], a].concat();
        crate::execute(&all.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    };
    let facts = run(&["--facts"]);
    assert_eq!(facts.code, 0, "{}", facts.stderr);
    std::fs::write(md, &facts.stdout).unwrap();
    let o = run(&["--check", md]);
    assert_eq!(o.code, 0, "{}", String::from_utf8_lossy(&o.stdout));
    std::fs::write(md, "The tolerance was 0.7391 Da.").unwrap();
    let o = run(&["--check", md]);
    assert_eq!(o.code, 3);
    let v = parse(&o.stdout).unwrap();
    assert_eq!(
        v.get("error_key").and_then(Value::str),
        Some("err.methods.numbers")
    );
    let v = v.get("report").unwrap();
    let first = v.get("unknown").unwrap().at(0).unwrap();
    assert_eq!(first.get("value").and_then(Value::str), Some("0.7391"));
    for wrong in [
        &["--facts", "--check", md][..],
        &["--facts", w],
        &["--check"],
    ] {
        assert_eq!(run(wrong).code, 2, "{wrong:?}");
    }
    assert_eq!(run(&["--check", "/nonexistent.md"]).code, 4);
    let _ = std::fs::remove_dir_all(&dir);
}
