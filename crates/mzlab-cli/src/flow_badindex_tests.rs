//! A damaged `.mzidx` read by a flow step: the step error `error.badIndex` names the file in `params.file` and the run says the next call.
use mzlab_core::json::{parse, Value};

use crate::flow_run_tests::{flow_run, p};

#[test]
fn a_damaged_index_names_its_file_and_the_next_call() {
    let dir = std::env::temp_dir().join(format!("mzlab_cli_badidx_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let src = format!(
        "{}/../../tests/golden/ref/msntree_rotta/msn.mzidx",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut b = std::fs::read(src).unwrap();
    // a peak position past the last scan of its section
    let at = b.len() - 97;
    b[at..at + 4].copy_from_slice(&[0xff; 4]);
    std::fs::write(dir.join("data/index.mzidx"), b).unwrap();
    let plan = r#"{"format":"mzflow/2","inputs":[{"name":"index.mzidx","type":"mzidx"}],"steps":[{"id":"detect","step":"features.detect@3","in":{"index":"file:index.mzidx"}}]}"#;
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    let out = dir.join("out");
    let o = flow_run(&[
        p(&dir.join("plan.json")),
        "--in",
        p(&dir.join("data")),
        "--out",
        p(&out),
        "--json",
    ]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    let v = parse(&o.stdout).unwrap();
    let e = v.get("report").unwrap().get("steps").unwrap().arr()[0]
        .get("error")
        .unwrap();
    assert_eq!(
        e.get("error_key").and_then(Value::str),
        Some("error.badIndex")
    );
    assert_eq!(
        e.get("params").unwrap().get("file").and_then(Value::str),
        Some("index.mzidx")
    );
    assert!(o.stderr.contains("hint: delete the .mzidx"), "{}", o.stderr);
}
