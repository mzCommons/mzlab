//! The Preview of Flow (`flowpreview/1`, `mzlab_core::flowpreview`) gives the same text in the app (`rpc.rs` op `flowpreview`) and in the `.wasm` engine
//! (`tests/rotte_wasm_node.js`, `MZLAB_WASM_PKG`), for two different synthetic runs: the signal, the changes both ways and a group.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

const QUERIES: [&str; 4] = [
    "?kind=signal&k=0,1",
    "?kind=changes&k=0,1",
    "?kind=changes&k=1,0",
    "?kind=parent&k=0,1&mz=198&da=0.5",
];

#[test]
fn the_preview_is_the_same_in_the_app_and_in_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let st = State::new();
    st.set_data_folder(dir.path().join("app"));
    st.set_index_folder(dir.path().join("idx")).unwrap();
    let mut plan = Vec::new();
    let mut fids = Vec::new();
    for (k, (name, seed, blank)) in [("a.mzML", 1u64, false), ("b.mzML", 2u64, true)]
        .into_iter()
        .enumerate()
    {
        let file = dir.path().join(name);
        std::fs::write(&file, mzlab_core::ticbg_synth::mzml(600, seed, blank)).unwrap();
        let (fid, _) = st.pick(file.clone()).unwrap();
        for op in ["lr_put", "lr_index"] {
            st.rpc(op, &json!({"name": name, "fid": fid}), &[]).unwrap();
        }
        fids.push(fid);
        let idx = dir.path().join("idx").join(format!("{name}.mzidx"));
        plan.push(json!({"op": "idxopen", "slot": k, "name": name, "idx": idx}));
    }
    for q in QUERIES {
        plan.push(json!({"op": "flowpreview", "query": q}));
    }
    let plan_file = dir.path().join("plan.json");
    std::fs::write(&plan_file, serde_json::to_string(&plan).unwrap()).unwrap();
    let first = dir.path().join("idx").join("a.mzML.mzidx");
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
        .args([
            Path::new(&pkg),
            &first,
            &dir.path().join("a.mzML"),
            &plan_file,
        ])
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    // the app opens the same two slots over the files it holds
    for (k, fid) in fids.iter().enumerate() {
        let step = &plan[k];
        let p = json!({"op": "idxopen", "slot": k, "name": step["name"], "fid": fid});
        st.rpc("idxopen", &p, &[]).unwrap();
    }
    for (k, q) in QUERIES.iter().enumerate() {
        let Ok(Answer::Text(app)) = st.rpc("flowpreview", &json!({"query": q}), &[]) else {
            panic!("{q}")
        };
        assert_eq!(wasm[2 + k]["s"].as_str(), Some(app.as_str()), "{q}");
        assert!(app.starts_with("{\"schema\":\"flowpreview/1\""), "{app}");
    }
}
