//! The batch of the Flow page in the app (`flow/batch/*`) writes what `mzlab-cli flow batch` writes, byte for byte: the document and every file of the run
//! folder, but for `prov.json` and `report.json`, which hold the times. A second run takes everything from the cache; a file the app does not hold is left out.
use std::collections::BTreeMap;
use std::path::Path;

use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::{json, Value};

#[path = "flow_batch/kept.rs"]
mod kept;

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
        "polarity": f.polarity, "lc": f.lc, "windows_ok": f.windows_ok, "acquired": f.acquired, "samples": f.samples, "sample": f.sample, "functions": f.functions })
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
    let (st, mut list) = held(root, &FILES);
    list[1]["role"] = json!("blank");
    let q = json!({ "files": list, "preset": "auto", "sets": ["det.min_height=20000"], "libraries": [], "unreadable": [], "tp": null });
    (st, q)
}

/// The app that holds these example files, and their facts.
fn held(root: &Path, files: &[(&str, &str)]) -> (State, Value) {
    let st = State::new();
    st.set_data_folder(root.join("app"));
    st.set_flow_folder(root.join("flow"));
    let ex = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mzlab/web/esempi");
    let mut list = Vec::new();
    for (name, src) in files {
        std::fs::copy(ex.join(src), root.join(name)).unwrap();
        let disk = root.join("disk").join(src);
        std::fs::create_dir_all(disk.parent().unwrap()).unwrap();
        std::fs::copy(ex.join(src), &disk).unwrap();
        let (id, _) = st.pick(disk).unwrap();
        st.rpc("lr_put", &json!({ "name": name, "fid": id }), &[])
            .unwrap();
        list.push(facts(root, name));
    }
    (st, json!(list))
}

/// The signals the page draws during the run are those of `mzlab-cli flow signals`; a file the run does not know has none.
fn signals_as_the_command(st: &State, root: &Path) {
    let asked = json!({ "group": "g1", "files": [FILES[0].0, "gone.mzML"], "most": 9 });
    let got: Value = serde_json::from_str(&call(st, "signals", &asked)).unwrap();
    assert!(got[1].is_null());
    assert_eq!(got[0]["file"], FILES[0].0);
    let run = root.join("flow/batch/g1/run");
    let same = std::fs::read_dir(run).unwrap().flatten().any(|f| {
        let at = f.path().display().to_string();
        at.ends_with(".mzfeatf") && {
            let out = cli(&["flow", "signals", &at, "--top", "9", "--json"]);
            serde_json::from_slice::<Value>(&out).unwrap() == got[0]
        }
    });
    assert!(same && !got[0]["mz"].as_array().unwrap().is_empty());
    let out = json!({ "group": "../in", "files": [], "most": 9 });
    assert!(st.rpc("flow/batch/signals", &out, &[]).is_err());
}

/// Why an ion is missing, asked by the page over the files of the run: the answer of `mzlab-cli flow missing`, for the ions the detections decide too.
fn why_as_the_command(st: &State, root: &Path) {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let run = root.join("flow/batch/g1/run");
    let text = |n: &str| std::fs::read_to_string(run.join(n)).unwrap();
    let table = std::fs::read(run.join("gap.mzfeat")).unwrap();
    let sha = mzlab_core::budget::sha256_hex(&table);
    let ask = |p: Value| match st.rpc("feat/table", &p, &[]).unwrap() {
        Answer::Text(t) => t,
        Answer::Bytes(_) => panic!("bytes"),
    };
    ask(json!({ "kind": "hold", "sha256": sha, "base64": STANDARD.encode(&table) }));
    let names = FILES.map(|(name, _)| name);
    for name in names {
        st.rpc("lr_index", &json!({ "name": name }), &[]).unwrap();
    }
    let stems = names.map(|n| n.trim_end_matches(".mzML"));
    let estimates = stems.map(|s| text(&format!("est-{s}.json")));
    let dets = stems
        .map(|s| STANDARD.encode(std::fs::read(run.join(format!("det-{s}.mzfeatf"))).unwrap()));
    for (mz, case) in [
        (101.1, "no_signal"),
        (276.1, "below_floor"),
        (234.1, "not_a_peak"),
        (199.1, "other_group"),
        (122.1, "present"),
    ] {
        let request = json!({ "mz": mz, "da": 0.5, "estimates": estimates }).to_string();
        let got = ask(
            json!({ "kind": "why", "sha256": sha, "request": request, "names": names,
            "samples": text("../samples.json"), "dets": dets }),
        );
        let (mz, at) = (mz.to_string(), run.display().to_string());
        let out = cli(&["flow", "missing", &at, "--mz", &mz, "--da", "0.5", "--json"]);
        assert_eq!(got, String::from_utf8(out).unwrap().trim_end(), "{mz}");
        assert!(got.contains(&format!("\"case\":\"{case}\"")), "{got}");
    }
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
        "--file-role",
        &format!("{}=blank", FILES[1].0),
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
    signals_as_the_command(&st, root);
    why_as_the_command(&st, root);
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

/// A molecule with its roles and times confirmed, and the two switches of the result table: the class of each signal over time, the evidence of each link, the trend and the values to check.
#[test]
fn the_course_of_the_products_is_the_one_of_the_command() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let files = [
        ("a_0min.mzML", "HRMS-0min.mzML"),
        ("a_10min.mzML", "HRMS-10min.mzML"),
    ];
    let (st, list) = held(root, &files);
    let (molecule, sets) = ("C13H24N4O3S", ["trd.min_fold=2", "pls.width_max=30"]);
    let tp =
        json!({ "query": molecule, "candidates": [], "adduct": "", "max": 0, "confirmed": true });
    let q = json!({ "files": list, "preset": "auto", "sets": sets, "libraries": [], "unreadable": [], "tp": tp });
    call(&st, "start", &q);
    let at = |n: &str| root.join(n).display().to_string();
    let (a, b, out) = (at(files[0].0), at(files[1].0), at("cli"));
    let mut args = vec!["flow", "batch", &a, &b, "--tp", molecule, "--tp-confirmed"];
    args.extend(sets.iter().flat_map(|v| ["--set", v]));
    args.extend(["--out", &out]);
    cli(&args);
    let (app, want) = (tree(&root.join("flow/batch")), tree(&root.join("cli")));
    for (id, schema) in [
        ("tpo", "kinetic-class/1"),
        ("tpe", "pillars/1"),
        ("trd", "trend/1"),
        ("pls", "plausible/1"),
    ] {
        let name = format!("g1/run/{id}.json");
        assert!(
            want[&name].starts_with(format!("{{\"schema\":\"{schema}\"").as_bytes()),
            "{name}"
        );
        assert!(app[&name] == want[&name], "{name} differs");
    }
}

/// Every file or folder under `at`, as the page names the members of a dataset (`RUN.D/AcqData/MSScan.bin`).
fn members(st: &State, top: &Path, at: &Path, out: &mut Vec<Value>) {
    if at.is_dir() {
        for e in std::fs::read_dir(at).unwrap() {
            members(st, top, &e.unwrap().path(), out);
        }
        return;
    }
    let name = at.strip_prefix(top).unwrap().display().to_string();
    let (fid, _) = st.pick(at.to_path_buf()).unwrap();
    out.push(json!({ "name": name.replace('\\', "/"), "fid": fid }));
}

/// Runs of a maker, which Data lists as `RUN.mzML` and the plan names as they are on the disk (`RUN.D`): the page's batch is the command's on those files.
fn makers_runs_as_the_command(root: &Path, disk: &Path, runs: &[&str]) {
    let st = State::new();
    st.set_data_folder(root.join("app"));
    st.set_flow_folder(root.join("flow"));
    st.set_convert_folder(root.join("mzml"));
    let mut list = Vec::new();
    for run in runs {
        let mut all = Vec::new();
        members(&st, disk, &disk.join(run), &mut all);
        if run.ends_with(".wiff") {
            members(&st, disk, &disk.join(format!("{run}.scan")), &mut all);
        }
        let nat = json!({ "key": run, "c": 0, "id": 0, "centroid": false, "members": all });
        let page = Path::new(run).with_extension("mzML").display().to_string();
        st.rpc("lr_put", &json!({ "name": page, "nat": nat }), &[])
            .unwrap();
        let mut f = facts(disk, run);
        f["kind"] = "raw".into();
        list.push(f);
    }
    let q = json!({ "files": list, "preset": "auto", "sets": [], "libraries": [], "unreadable": [], "tp": null });
    let got = call(&st, "start", &q);
    let doc: Value = serde_json::from_str(&got).unwrap();
    assert_eq!(doc["left_out"], json!([]), "{got}");
    assert_eq!(doc["groups"][0]["state"], "complete", "{got}");
    let room: Value = serde_json::from_str(&call(&st, "room", &json!({}))).unwrap();
    let mut args = vec!["flow".to_string(), "batch".into()];
    args.extend(runs.iter().map(|r| disk.join(r).display().to_string()));
    for (k, v) in [
        ("--budget-mb", &room["mb"]),
        ("--workers", &room["workers"]),
    ] {
        args.extend([k.to_string(), v.to_string()]);
    }
    let out = root.join("cli").display().to_string();
    args.extend(["--out".into(), out, "--json".into()]);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    assert_eq!(got, String::from_utf8(cli(&args)).unwrap());
    let (app, want) = (tree(&root.join("flow/batch")), tree(&root.join("cli")));
    for (n, bytes) in &want {
        let timed = n.ends_with("prov.json") || n.ends_with("report.json");
        assert!(timed || app[n] == *bytes, "{n} differs");
    }
}

#[test]
fn the_runs_of_a_maker_are_found_by_their_name_on_the_disk() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let disk = dir.path().join("disk");
    let tool = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/agilent_sintetico.py");
    let runs = ["river_0min.D", "river_10min.D"];
    for (run, scans) in runs.iter().zip(["120", "110"]) {
        let mut c = std::process::Command::new("python3");
        c.arg("-I").arg(&tool).arg(&disk).args([run, scans]);
        assert!(c.output().unwrap().status.success());
    }
    makers_runs_as_the_command(dir.path(), &disk, &runs);
}

/// The same with real files: `MZLAB_FLOW_RUNS=/folder/A.raw,B.raw`.
#[test]
fn real_runs_of_a_maker_as_the_command() {
    let Ok(given) = std::env::var("MZLAB_FLOW_RUNS") else {
        return;
    };
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let (disk, runs) = given.rsplit_once('/').unwrap();
    let dir = tempfile::tempdir().unwrap();
    makers_runs_as_the_command(
        dir.path(),
        Path::new(disk),
        &runs.split(',').collect::<Vec<_>>(),
    );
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
    // held by the app, but moved on the disk since it was opened: the other file still gives its table
    let (st, q) = opened(dir.path());
    std::fs::remove_file(dir.path().join("disk").join(FILES[1].1)).unwrap();
    let d: Value = serde_json::from_str(&call(&st, "start", &q)).unwrap();
    assert_eq!(d["groups"][0]["state"], "complete");
    assert_eq!(d["left_out"][0]["file"], FILES[1].0);
    assert_eq!(d["left_out"][0]["reason"], "unreadable");
}

/// A plan the user made in Advanced runs as `flow batch --plan` runs it; what SIRIUS or GNPS2 said of its table is kept beside it until the next start.
#[test]
fn the_plan_of_the_user_and_the_results_beside_a_table_are_those_of_the_command() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (st, mut q) = opened(root);
    let at = |n: &str| root.join(n).display().to_string();
    let files = [at(FILES[0].0), at(FILES[1].0)];
    let mine = at("mine");
    cli(&[
        "flow",
        "auto",
        &files[0],
        &files[1],
        "--set",
        "det.min_height=90000",
        "--out",
        &mine,
    ]);
    let (name, plan) = tree(&root.join("mine"))
        .into_iter()
        .find(|(n, _)| n.ends_with("mzflow.json"))
        .unwrap();
    let plan_file = root.join("mine").join(&name);
    let samples = std::fs::read_to_string(plan_file.with_file_name("samples.json")).unwrap();
    let samples = samples.replacen("\"sample\"", "\"qc\"", 1);
    std::fs::write(plan_file.with_file_name("samples.json"), &samples).unwrap();
    q["sets"] = json!([]);
    q["plans"] = json!([{ "group": "g1", "plan": String::from_utf8(plan).unwrap(), "texts": { "samples.json": samples } }]);
    let room: Value = serde_json::from_str(&call(&st, "room", &json!({}))).unwrap();
    let got = call(&st, "start", &q);
    let (mb, workers) = (room["mb"].to_string(), room["workers"].to_string());
    let pick = format!("g1={}", plan_file.display());
    let args = [
        "flow",
        "batch",
        &files[0],
        &files[1],
        "--plan",
        &pick,
        "--budget-mb",
        &mb,
        "--workers",
        &workers,
        "--out",
        &at("cli"),
        "--json",
    ];
    assert_eq!(got, String::from_utf8(cli(&args)).unwrap());
    assert!(got.contains("\"own_plan\":true"), "{got}");
    let (app, want) = (tree(&root.join("flow/batch")), tree(&root.join("cli")));
    assert_eq!(app["g1/run/csv.csv"], want["g1/run/csv.csv"]);
    assert_eq!(app["g1/samples.json"], samples.as_bytes());

    let table = app.keys().find(|n| n.ends_with(".mzfeat")).unwrap();
    let hits = table.replace(".mzfeat", ".hits.json");
    let keep = |p: &str, t: Value| st.rpc("flow/batch/keep", &json!({ "path": p, "text": t }), &[]);
    let there = || root.join("flow/batch").join(&hits).exists();
    keep(&hits, json!("{}\n")).unwrap();
    assert!(there());
    keep(&hits, Value::Null).unwrap();
    assert!(!there());
    keep(&hits, Value::Null).unwrap();
    for bad in [
        table.as_str(),
        "g1/run/none.hits.json",
        "../batch/g1/run/x.hits.json",
        "",
    ] {
        assert!(keep(bad, json!("x")).is_err(), "{bad}");
    }
    keep(&hits, json!("{}\n")).unwrap();
    call(&st, "start", &q);
    assert!(!there(), "the rows can be others after a new run");
}

/// `installed:ID` is the file of the Libraries folder, and it must be the one the page named by its SHA-256.
#[test]
fn an_installed_library_is_searched_from_its_folder() {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let (st, mut q) = opened(dir.path());
    let libs = dir.path().join("libs");
    std::fs::create_dir_all(&libs).unwrap();
    st.libs.set_root(libs.clone());
    // full scans have no MS2, so no step reads the library: only its place and its hash count here
    std::fs::write(libs.join("own.mzlib"), "a package").unwrap();
    let sha = mzlab_core::budget::sha256_hex(&std::fs::read(libs.join("own.mzlib")).unwrap());
    q["libraries"] =
        json!([{ "name": "own.mzlib", "sha256": sha, "text": "installed:f:own.mzlib" }]);
    let d: Value = serde_json::from_str(&call(&st, "start", &q)).unwrap();
    assert_eq!(d["groups"][0]["state"], "complete", "{d}");
    q["libraries"][0]["sha256"] = "00".into();
    let e = st.rpc("flow/batch/start", &q, &[]).err().unwrap();
    assert_eq!(e.key, "err.flow.library.changed");
    q["libraries"][0]["text"] = "installed:f:gone.mzlib".into();
    let e = st.rpc("flow/batch/start", &q, &[]).err().unwrap();
    assert_eq!(e.key, "err.flow.library.missing");
}

/// The batch of these files in the app and with the command, and the files of the group that must have the same bytes.
fn same_as_the_command(files: &[(&str, &str)], names: &[&str]) {
    let _one = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let (st, list) = held(root, files);
    let q = json!({ "files": list, "preset": "auto", "sets": [], "libraries": [], "unreadable": [], "tp": null });
    call(&st, "start", &q);
    let at = |name: &str| root.join(name).display().to_string();
    let paths: Vec<String> = files.iter().map(|(name, _)| at(name)).collect();
    let out = at("cli");
    let mut args = vec!["flow", "batch", "--out", &out];
    args.extend(paths.iter().map(String::as_str));
    cli(&args);
    for n in names {
        let read = |top: &str| std::fs::read(root.join(top).join("g1").join(n)).unwrap();
        assert_eq!(read("flow/batch"), read("cli"), "{n}");
    }
}

#[test]
fn control_and_dose_names_give_the_same_samples_as_the_command() {
    let files = [
        ("SolventBlank01.mzML", "FullScan-0min.mzML"),
        ("C0__run.mzML", "FullScan-5min.mzML"),
        ("40ppm_5min.mzML", "FullScan-10min.mzML"),
        ("std_40ppm_10min.mzML", "FullScan-15min.mzML"),
    ];
    same_as_the_command(&files, &["samples.json"]);
}

#[test]
fn the_conditions_of_a_study_without_times_are_those_of_the_command() {
    let files = [
        ("XA_dark_1.mzML", "FullScan-0min.mzML"),
        ("XA_acid_1.mzML", "FullScan-10min.mzML"),
        ("XA_base_1.mzML", "FullScan-30min.mzML"),
    ];
    same_as_the_command(&files, &["run/cnd.json", "run/cnd.csv"]);
}
