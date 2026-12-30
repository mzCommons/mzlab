//! The peptide panel (`lr_peptide_panel`, `peptide-panel/1`) on the invented runs of tests/data/peptide_panel: the app answers with the bytes of `mzlab-cli quant
//! peptides` for SRM and PRM runs, with a calibration and as CSV; the engine and the module `peptide` of the site give them too (`tests/rotte_wasm_node.js`,
//! `MZLAB_WASM_PKG`, run by `tests/test_parita_rotte_app.py`).
#[path = "shared/on_app.rs"]
mod on_app;

use mzlab_desktop::State;
use on_app::on_app;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const RUNS: [&str; 4] = ["level-10.mzML", "level-40.mzML", "sample.mzML", "prm.mzML"];

fn data(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.join("tests/data/peptide_panel").join(name)
}

fn text(name: &str) -> String {
    std::fs::read_to_string(data(name)).unwrap()
}

fn app(dir: &Path) -> State {
    let st = State::new();
    st.set_data_folder(dir.join("app"));
    st.set_index_folder(dir.join("idx")).unwrap();
    for name in RUNS {
        let (fid, _) = st.pick(data(name)).unwrap();
        for op in ["lr_put", "lr_index"] {
            let p = json!({"name": name, "fid": fid});
            st.rpc(op, &p, &[]).unwrap();
        }
    }
    st
}

fn cli(more: &[&str]) -> String {
    let mut a = vec!["quant".to_string(), "peptides".into(), "--targets".into()];
    a.push(data("list.csv").display().to_string());
    a.extend(more.iter().map(|s| s.to_string()));
    a.extend(RUNS.map(|n| data(n).display().to_string()));
    let o = mzlab_cli::execute(&a);
    assert_eq!(o.code, 0, "{}", o.stderr);
    String::from_utf8(o.stdout).unwrap()
}

#[test]
fn the_app_gives_the_bytes_of_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let st = app(dir.path());
    let ask = |more: Value| {
        let mut b = json!({"panel": text("list.csv"), "files": RUNS});
        b.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        on_app(&st, "lr_peptide_panel", &b.to_string()).unwrap()
    };
    let levels = data("standards.csv").display().to_string();
    assert_eq!(ask(json!({})) + "\n", cli(&[]));
    assert_eq!(
        ask(json!({"standards": text("standards.csv"), "set": {"min_sn": "8", "weight": "1"}}))
            + "\n",
        cli(&[
            "--standards",
            &levels,
            "--set",
            "min_sn=8",
            "--set",
            "weight=1"
        ])
    );
    assert_eq!(ask(json!({"format": "csv"})), cli(&["--format", "csv"]));
    let bad = json!({"panel": "", "files": RUNS}).to_string();
    let e = on_app(&st, "lr_peptide_panel", &bad).unwrap_err();
    assert_eq!(e, "err.peptidePanel.empty");
}

#[test]
fn the_site_gives_the_bytes_of_the_app() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let st = app(dir.path());
    for name in ["sample.mzML", "prm.mzML"] {
        let body = json!({"panel": text("list.csv"), "files": [name]}).to_string();
        let plan = json!([
            {"op": "idxopen", "slot": 0, "name": name},
            {"op": "peptide_panel", "slot": 0, "name": name, "body": body},
        ]);
        let plan_file = dir.path().join("plan.json");
        std::fs::write(&plan_file, plan.to_string()).unwrap();
        let idx = dir.path().join("idx").join(format!("{name}.mzidx"));
        let out = Command::new("node")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
            .args([Path::new(&pkg), &idx, &data(name), &plan_file])
            .output()
            .expect("node runs");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{said}");
        let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
        let app = on_app(&st, "lr_peptide_panel", &body).unwrap();
        assert_eq!(wasm[1]["s"].as_str(), Some(app.as_str()), "{}", wasm[1]);
    }
}
