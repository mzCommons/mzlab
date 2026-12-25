//! The default library pick in the app (`rpc.rs` op `libpick`) and in the site (`lib_pick` of the library `.wasm`) give the bytes of `mzlab_lib::pick::pick_json`. The `.wasm` leg runs
//! when `MZLAB_LIBPICK_WASM_PKG` names its package (`tests/test_libpick_wasm.py`). The CLI side is compared with the same function in `lib_default_cmd_tests.rs`.
use mzlab_desktop::rpc::Answer;
use mzlab_desktop::State;
use serde_json::json;
use std::path::Path;
use std::process::Command;

const CATALOG: &str = r#"{"format":"libraries/2","piece":4194304,"libraries":[
 {"id":"x-pos","name":"X ESI+","polarity":1,"size":20000000},
 {"id":"x-neg","name":"X ESI-","polarity":-1,"size":8000000},
 {"id":"std","name":"Standards","polarity":0,"size":40000},
 {"id":"gc","name":"GC-EI","polarity":1,"size":3000000,"optional":true}],"sources":[{"id":"gc","tech":"gc_ei"}]}"#;

fn wasm(catalog: &Path, counts: &Path) -> Option<serde_json::Value> {
    let pkg = std::env::var("MZLAB_LIBPICK_WASM_PKG").ok()?;
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/libpick_wasm_node.js"))
        .arg(&pkg)
        .arg(catalog)
        .arg(counts)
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
fn library_pick_is_the_same_in_the_app_and_the_wasm_as_in_the_native_rule() {
    let dir = tempfile::tempdir().unwrap();
    let cat = dir.path().join("catalogo.json");
    std::fs::write(&cat, CATALOG).unwrap();
    let st = State::new();
    // positive only, both polarities, no file, and the GC-EI case: every branch of the rule
    for counts in [
        r#"{"files":1,"pos":40,"neg":0,"unknown":0,"gc_ei":false}"#,
        r#"{"files":2,"pos":10,"neg":25,"unknown":0,"gc_ei":false}"#,
        r#"{"files":0,"pos":0,"neg":0,"unknown":0,"gc_ei":false}"#,
        r#"{"files":1,"pos":0,"neg":0,"unknown":3,"gc_ei":true}"#,
    ] {
        let want = mzlab_lib::pick::pick_json(CATALOG, counts).unwrap();
        let app = match st
            .rpc(
                "libpick",
                &json!({"catalog": CATALOG, "counts": counts}),
                &[],
            )
            .unwrap()
        {
            Answer::Text(t) => t,
            Answer::Bytes(_) => panic!("bytes"),
        };
        assert_eq!(app, want, "app, counts {counts}");
        let file = dir.path().join("counts.json");
        std::fs::write(&file, counts).unwrap();
        if let Some(w) = wasm(&cat, &file) {
            assert_eq!(
                w["s"].as_str(),
                Some(want.as_str()),
                "wasm, counts {counts}: {w}"
            );
        }
    }
}
