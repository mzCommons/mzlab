//! The batch of the Flow page in the app (`flow/batch/*`) writes what `mzlab-cli flow batch` writes, byte for byte: the document and every file of the run
//! folder, but for `prov.json` and `report.json`, which hold the times. A second run takes everything from the cache; a file the app does not hold is left out.
use std::collections::BTreeMap;
use std::path::Path;

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

const FILES: [(&str, &str); 2] = [
    ("q_0.mzML", "FullScan-0min.mzML"),
    ("q_30.mzML", "FullScan-30min.mzML"),
];

/// The batch of the app is one for the whole process: the tests go one after the other.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn call(st: &State, op: &str, p: &Value) -> String {
    match st.rpc(&format!("flow/batch/{op}"), p, &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    }
}

fn cli(args: &[&str]) -> Vec<u8> {
    let o = mzlab_cli::execute(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
    assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
    o.stdout
}

/// The facts as the page keeps them: the engine reads them from `file info`.
fn facts(dir: &Path, name: &str) -> Value {
    let path = dir.join(name).display().to_string();
    let info = cli(&["file", "info", &path, "--json"]);
    let f = mzlab_core::flow::facts_of_info(name, "mzml", None, &info).unwrap();
    json!({ "name": f.name, "sha256": "", "bytes": -1, "kind": f.kind, "acquisition": f.acquisition, "resolution": f.resolution,
        "polarity": f.polarity, "lc": f.lc, "windows_ok": f.windows_ok, "samples": f.samples, "sample": f.sample, "functions": f.functions })
}

fn tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()) {
            let name = e.strip_prefix(root).unwrap().display().to_string();
            match e.is_dir() {
                true if name.ends_with("cache") => {}
                true => todo.push(e),
                false => {
                    out.insert(name.replace('\\', "/"), std::fs::read(&e).unwrap());
                }
            }
        }
    }
    out
}

/// The app with the two files open, both with another name on disk than in the page (a sample of a `.wiff`, one of two files with one name), and the request of the page for them.
fn opened(root: &Path) -> (State, Value) {
    let st = State::new();
    st.set_data_folder(root.join("app"));
    st.set_flow_folder(root.join("flow"));
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let mut list = Vec::new();
    for (name, src) in FILES {
        std::fs::copy(ex.join(src), root.join(name)).unwrap();
        let disk = root.join("disk").join(src);
        std::fs::create_dir_all(disk.parent().unwrap()).unwrap();
        std::fs::copy(ex.join(src), &disk).unwrap();
        let (id, _) = st.pick(disk).unwrap();
        st.rpc("lr_put", &json!({ "name": name, "fid": id }), &[])
            .unwrap();
        list.push(facts(root, name));
    }
    let q = json!({ "files": list, "preset": "auto", "sets": ["det.min_height=20000"], "libraries": [], "unreadable": [], "tp": null });
    (st, q)
}

#[test]
fn the_batch_of_the_page_is_the_one_of_the_command() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (st, q) = opened(root);
    let room: Value = serde_json::from_str(&call(&st, "room", &json!({}))).unwrap();
    let got = call(&st, "start", &q);
    let (mb, workers) = (room["mb"].to_string(), room["workers"].to_string());
    let at = |n: &str| root.join(n).display().to_string();
    let args = [
        "flow",
        "batch",
        &at(FILES[0].0),
        &at(FILES[1].0),
        "--set",
        "det.min_height=20000",
        "--budget-mb",
        &mb,
        "--workers",
        &workers,
        "--out",
        &at("cli"),
        "--json",
    ];
    assert_eq!(got, String::from_utf8(cli(&args)).unwrap());
    let (app, want) = (tree(&root.join("flow/batch")), tree(&root.join("cli")));
    let names = |t: &BTreeMap<String, Vec<u8>>| t.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&app), names(&want));
    for (n, bytes) in &want {
        let timed = n.ends_with("prov.json") || n.ends_with("report.json");
        assert!(timed || app[n] == *bytes, "{n} differs");
    }

    // the page follows the steps, and reads the outputs in pieces that begin with the size
    let events: Value = serde_json::from_str(&call(&st, "events", &json!({ "since": 0 }))).unwrap();
    let events = events.as_array().unwrap();
    let done = |e: &&Value| e["event"]["instance"] == "csv" && e["event"]["state"] == "done";
    assert!(events.iter().any(|e| done(&e)) && events.iter().all(|e| e["group"] == "g1"));
    let since = json!({ "since": events.len() });
    assert_eq!(call(&st, "events", &since), "[]");
    let csv = &want["g1/run/csv.csv"];
    let read = |p: Value| st.rpc("flow/batch/read", &p, &[]);
    let Answer::Bytes(b) = read(json!({ "path": "g1/run/csv.csv", "at": 10 })).unwrap() else {
        panic!("bytes")
    };
    assert_eq!(b[..8], (csv.len() as u64).to_le_bytes());
    assert_eq!(b[8..], csv[10..]);
    for path in ["../in/x", "/etc/hosts", ""] {
        assert!(read(json!({ "path": path })).is_err(), "{path}");
    }

    // again: the same document, every job from the cache
    assert_eq!(call(&st, "start", &q), got);
    let prov = std::fs::read(root.join("flow/batch/g1/run/prov.json")).unwrap();
    let prov: Value = serde_json::from_slice(&prov).unwrap();
    let steps = prov["activity"].as_object().unwrap();
    assert!(!steps.is_empty() && steps.values().all(|a| a["cached"] == true));
}

#[test]
fn a_file_the_app_does_not_hold_is_left_out_with_the_reason() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let (st, mut q) = opened(dir.path());
    q["files"][1]["name"] = "gone.mzML".into();
    let d: Value = serde_json::from_str(&call(&st, "start", &q)).unwrap();
    assert_eq!(d["groups"][0]["state"], "complete");
    assert_eq!(d["groups"][0]["files"].as_array().unwrap().len(), 1);
    assert_eq!(d["left_out"][0]["file"], "gone.mzML");
    assert_eq!(d["left_out"][0]["reason"], "unreadable");
}
