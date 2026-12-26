//! The MSP library editor in the app (`rpc.rs` op `mspedit`), in the CLI (`lib edit`) and in the site (`MspEditor` of the library `.wasm`) give the bytes of `mzlab_lib::mspedit`, document and
//! file. The `.wasm` leg runs when `MZLAB_MSPEDIT_WASM_PKG` names its package (`tests/test_mspedit_wasm.py`).
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use mzlab_lib::mspedit::MspDoc;
use serde_json::json;
use std::path::Path;
use std::process::Command;

// Invented records, not from any real library.
const LIB: &str = "Name: Alpha\nPrecursorMZ: 177.1022\nPrecursor_type: [M+H]+\nIon_mode: P\nLab_code: 7\nNum Peaks: 3\n60.51 100 \"a\"; 70.52 4\n80.53 33.3\n\nName: ALPHA\nPrecursorMZ: 177.1023\nPrecursor_type: [M+H]+\nIon_mode: P\nNum Peaks: 3\n60.51 90\n70.52 5\n80.53 31\n\nName: Beta\nPrecursor_type: [M-H]-\nFormula: C10H12N2O\nNum Peaks: 2\n80.5 9\n50.5 100\n";

fn wasm(plan: &Path, lib: &str) -> Option<serde_json::Value> {
    let pkg = std::env::var("MZLAB_MSPEDIT_WASM_PKG").ok()?;
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/mspedit_wasm_node.js"))
        .arg(&pkg)
        .arg(plan)
        .arg(lib)
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn an_edit_is_the_same_in_the_app_the_cli_and_the_wasm() {
    let dir = tempfile::tempdir().unwrap();
    let path = |n: &str| dir.path().join(n).to_string_lossy().into_owned();
    let (lib, plan_file, out) = (path("a.msp"), path("plan.json"), path("out.msp"));
    std::fs::write(&lib, LIB).unwrap();
    let st = State::new();
    for plan in [
        "{}",
        r#"{"fix": true, "duplicates": true, "peaks": {"min_rel": 5}}"#,
        r#"{"set": [{"record": 1, "field": "name", "value": "Caffè"}], "drop": [2], "filter": {"min_peaks": 1}, "rows": {"show": "changed"}}"#,
        r#"{"colour": 1}"#,
    ] {
        std::fs::write(&plan_file, plan).unwrap();
        let want = MspDoc::read(&lib, LIB.as_bytes()).unwrap().run(plan);
        let app = |file: bool| match st.rpc(
            "mspedit",
            &json!({"path": lib, "plan": plan, "file": file}),
            &[],
        ) {
            Ok(Answer::Text(t)) => Some(t),
            Ok(Answer::Bytes(_)) => panic!("bytes"),
            Err(_) => None,
        };
        let cli = mzlab_cli::run(
            ["lib", "edit", &lib, "--plan", &plan_file, "--out", &out]
                .map(String::from)
                .to_vec(),
        );
        let site = wasm(Path::new(&plan_file), &lib);
        match want {
            Ok(w) => {
                assert_eq!(app(false).as_ref(), Some(&w.json), "app, {plan}");
                assert_eq!(app(true).as_ref(), Some(&w.msp), "app, {plan}");
                assert_eq!(String::from_utf8(cli.stdout).unwrap(), w.json + "\n");
                assert_eq!(std::fs::read_to_string(&out).unwrap(), w.msp, "CLI, {plan}");
                if let Some(s) = site {
                    assert_eq!(s["s"].as_str(), app(false).as_deref(), "wasm, {plan}: {s}");
                    assert_eq!(s["msp"].as_str(), Some(w.msp.as_str()), "wasm, {plan}");
                }
            }
            Err(e) => {
                assert!(app(false).is_none() && cli.code == 2, "{plan}");
                if let Some(s) = site {
                    assert!(
                        s["e"].as_str().unwrap().contains(e.key),
                        "wasm, {plan}: {s}"
                    );
                }
            }
        }
    }
}
