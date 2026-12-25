//! The cascade figure (`api/cascade_figure`, op `lr_cascade_figure`) in the app and in the site: the same answers of `api/mapcascade` go to the app, to the core
//! function and, when `MZLAB_WASM_PKG` names the built `.wasm` (see `parity_routes.rs`), to the lazy module `cascadefig`; the texts must be the same bytes.
#[path = "shared/on_app.rs"]
mod on_app;

use mzlab_desktop::State;
use on_app::on_app;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

/// Answers: two channels with the sampled rows, one channel without them, a high-resolution one, no channel, a broken request.
fn bodies() -> Vec<(&'static str, String)> {
    let ch = |mz: f64, h: f64, d: &str| json!({"mz": mz, "height": h, "rt_apex": 1.5, "col": 3, "data": d});
    let two = json!({"rt0": 0.0, "rt1": 4.0, "hr": false, "sampled": "AQEAAQ==",
        "channels": [ch(150.5, 8.0, "AAAAAAAAAEAAAABBAACAPw=="), ch(201.25, 5.0, "AACAPwAAoEAAAABAAAAAAA==")]});
    let one = json!({"rt0": 1.0, "rt1": 9.0, "hr": true, "channels": [ch(300.1234, 8.0, "AAAAAAAAAEAAAABBAACAPw==")]});
    vec![
        ("lr_cascade_figure", two.to_string()),
        ("lr_cascade_figure", one.to_string()),
        (
            "lr_cascade_figure",
            json!({"rt0": 0.0, "rt1": 4.0, "channels": []}).to_string(),
        ),
        ("lr_cascade_figure", "{}".into()),
        ("lr_cascade_figure", "[".into()),
    ]
}

fn core(_op: &str, body: &str) -> mzlab_core::error::Result<String> {
    mzlab_core::mapcascade::figure_json::from_answer(body)
}

#[test]
fn the_app_gives_the_text_of_the_core_and_the_same_error_keys() {
    let st = State::new();
    for (op, body) in bodies() {
        let core = core(op, &body).map_err(|e| e.key.to_string());
        assert_eq!(on_app(&st, op, &body), core, "{op} {body}");
    }
}

#[test]
fn the_app_gives_the_same_bytes_as_the_wasm() {
    let Ok(pkg) = std::env::var("MZLAB_WASM_PKG") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let plan: Vec<Value> = bodies()
        .iter()
        .map(|(op, b)| json!({"op": op, "body": b}))
        .collect();
    let file = dir.path().join("plan.json");
    std::fs::write(&file, serde_json::to_string(&plan).unwrap()).unwrap();
    let empty = dir.path().join("empty");
    std::fs::write(&empty, b"").unwrap();
    let out = Command::new("node")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/rotte_wasm_node.js"))
        .arg(&pkg)
        .arg(&empty)
        .arg(&empty)
        .arg(&file)
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wasm: Vec<Value> = serde_json::from_slice(&out.stdout).unwrap();
    let st = State::new();
    for ((op, body), w) in bodies().iter().zip(&wasm) {
        let site = match w["s"].as_str() {
            Some(s) => Ok(s.to_string()),
            None => {
                let e = w["e"].as_str().unwrap_or("");
                Err(serde_json::from_str::<Value>(e)
                    .ok()
                    .and_then(|j| j["error_key"].as_str().map(String::from))
                    .unwrap_or_else(|| e.to_string()))
            }
        };
        assert_eq!(on_app(&st, op, body), site, "{op} {body}");
    }
}
