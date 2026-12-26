//! A sample of a SCIEX `.wiff` the app holds (registered with its members, as the page does) runs in the live run even when the conversion
//! queue knows nothing of it, as after a restart of the app: the sample is queued again and the run takes its mzML, not the bare `.wiff` without its `.wiff.scan`.
//! Synthetic pair `daddelay` of `tools/wiff_dad_mrm.py`.
#[path = "shared/answer.rs"]
mod answer;

use answer::text;
use mzlab_desktop::State;
use serde_json::{json, Value};
use std::path::Path;

const PLAN: &str = r#"{"format":"mzflow/2","inputs":[{"name":"daddelay.wiff","type":"raw"}],"steps":[
    {"id":"c","step":"convert.mzml@1","in":{"raw":"file:daddelay.wiff"}}]}"#;

fn app(dir: &Path) -> (State, Vec<Value>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let src = dir.join("src");
    let ok = std::process::Command::new("python3")
        .arg("-I")
        .arg(root.join("tools/wiff_dad_mrm.py"))
        .arg(&src)
        .output()
        .expect("python3 writes the synthetic pair");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let st = State::new();
    st.set_data_folder(dir.join("app"));
    st.set_flow_folder(dir.join("flow"));
    st.set_convert_folder(dir.join("mzml"));
    let members = ["daddelay.wiff", "daddelay.wiff.scan"]
        .iter()
        .map(|n| json!({"name": n, "fid": st.pick(src.join(n)).unwrap().0}))
        .collect();
    (st, members)
}

#[test]
fn a_wiff_sample_the_queue_does_not_know_still_runs_in_the_live_flow() {
    runs_in_the_live_flow("daddelay.wiff");
}

/// The page lists the run as `daddelay.mzML`, the plan names it as on the disk.
#[test]
fn a_wiff_the_plan_names_as_on_the_disk_runs_in_the_live_flow() {
    runs_in_the_live_flow("daddelay.mzML");
}

/// One at a time: the reading of a run has a time limit.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn runs_in_the_live_flow(listed: &str) {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let (st, members) = app(dir.path());
    let nat = json!({"key": "k", "c": 0, "id": 0, "centroid": false, "members": members});
    st.rpc("lr_put", &json!({"name": listed, "nat": nat}), &[])
        .unwrap();
    // nothing was queued: this is the state of the app after a restart
    assert!(text(st.rpc("conv_list", &json!({}), &[]).unwrap()).contains("\"jobs\":[]"));
    let call = |op: &str, p: Value| text(st.rpc(&format!("flow/live/{op}"), &p, &[]).unwrap());
    call("start", json!({"plan": PLAN}));
    let mut state = String::new();
    for _ in 0..300 {
        state = call("nodes", json!({}));
        if state.contains("\"done\"") || state.contains("\"error\"") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(state.contains("\"done\""), "{state}");
    let out: Value = serde_json::from_str(&call("finish", json!({}))).unwrap();
    let prov = out["prov"].as_str().unwrap();
    assert!(!prov.contains("\"error\""), "{prov}");
    assert!(prov.contains("\"type\":\"mzml\""), "{prov}");
}
