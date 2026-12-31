//! The runs the page keeps side by side (`flow_runs.rs`).
use super::*;

/// Runs kept side by side: each has the files of the command, takes the steps it shares from the others and stays when another one starts.
#[test]
fn kept_runs_stay_and_share_their_steps() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (st, q) = opened(root);
    let with = |run: &str, sets: Value| {
        let mut q = q.clone();
        (q["run"], q["label"], q["made"]) = (json!(run), json!("Low noise"), json!(run));
        q["sets"] = sets;
        q
    };
    let value = |op: &str, p: Value| serde_json::from_str::<Value>(&call(&st, op, &p)).unwrap();
    let set = |h: u32| json!([format!("det.min_height={h}")]);
    let csv = |run: &str| match st.rpc(
        "flow/batch/read",
        &json!({ "run": run, "path": "g1/run/csv.csv" }),
        &[],
    ) {
        Ok(Answer::Bytes(b)) => b,
        _ => panic!("{run}"),
    };
    assert_eq!(value("runs", json!({})), json!([]));
    call(&st, "start", &with("b-20000", set(20000)));
    call(&st, "start", &with("a_40000", set(40000)));
    let first = tree(&root.join("flow/runs/b-20000/out"));
    // the same values once more, as the last batch: the document and the files are the same, and nothing is computed
    call(&st, "start", &q);
    let last = tree(&root.join("flow/batch"));
    assert_eq!(first.len(), last.len());
    for (n, bytes) in &last {
        let timed = n.ends_with("prov.json") || n.ends_with("report.json");
        assert!(timed || first[n] == *bytes, "{n} differs");
    }
    let prov: Value = serde_json::from_slice(&last["g1/run/prov.json"]).unwrap();
    let steps = prov["activity"].as_object().unwrap();
    assert!(!steps.is_empty() && steps.values().all(|a| a["cached"] == true));
    assert_eq!(tree(&root.join("flow/runs/b-20000/out")), first);
    assert!(csv("b-20000") == csv("") && csv("a_40000") != csv(""));

    std::fs::write(root.join("flow/runs/b-20000/run.json"), "{").unwrap();
    std::fs::remove_file(root.join("flow/runs/a_40000/out/batch.json")).unwrap();
    let want = json!([
        { "run": "a_40000", "label": "Low noise", "made": "a_40000", "done": false },
        { "run": "b-20000", "label": "", "made": "", "done": true },
    ]);
    assert_eq!(value("runs", json!({})), want);
    // the comparison of several runs stays in the folder of the first one, and no other file can be written there
    let keep = |path: &str| {
        let p = json!({ "run": "b-20000", "path": path, "text": "{}" });
        st.rpc("flow/batch/keep", &p, &[]).is_ok()
    };
    assert!(keep("comparison.json") && !keep("g1/comparison.json") && !keep("other.json"));
    let p = json!({ "run": "b-20000", "path": "comparison.json", "at": 0 });
    assert!(st.rpc("flow/batch/read", &p, &[]).is_ok());

    // a run goes away alone: the files it shared are still there for the others
    call(&st, "forget", &json!({ "run": "b-20000" }));
    assert_eq!(value("runs", json!({})).as_array().unwrap().len(), 1);
    assert_eq!(tree(&root.join("flow/batch")), last);
    for run in ["../batch", "A", "a/b", "-a", ".", &"a".repeat(65)] {
        for op in ["read", "forget", "start"] {
            let p = json!({ "run": run, "path": "batch.json" });
            assert!(
                st.rpc(&format!("flow/batch/{op}"), &p, &[]).is_err(),
                "{op} {run}"
            );
        }
    }
    assert!(st.rpc("flow/batch/forget", &json!({}), &[]).is_err());
}
