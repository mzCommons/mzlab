//! The search box commands (`api/cmd_fuzzy`, op `lr_cmd_fuzzy`) in the app and in the site: the same bodies go to the app, to the core function
//! and, when `MZLAB_WASM_PKG` names the built `.wasm` (see `parity_routes.rs`), to the module of the site; the answers must be the same bytes.
#[path = "shared/on_app.rs"]
mod on_app;

use mzlab_desktop::State;
use on_app::on_app;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

/// Bodies: exact words, letters in order, a swap, a lost letter, two words, a recent id, accents already removed, nothing found, a broken request.
fn bodies() -> Vec<(&'static str, String)> {
    let items = json!([
        {"id": "integrate", "name": "Integrate peaks", "label": "Integrate", "kw": "area peak integration", "group": 0},
        {"id": "xic", "name": "XIC", "label": "XIC", "kw": "extracted ion chromatogram", "group": 0},
        {"id": "smooth", "name": "Smoothing", "label": "Smooth", "kw": "filter noise savitzky", "group": 1},
        {"id": "export", "name": "Export table", "label": "Export", "kw": "csv save", "group": 2},
        {"id": "calc", "name": "Calculator", "group": 4}
    ]);
    let mut v: Vec<(&str, String)> = [
        "peak",
        "intgr",
        "xci",
        "smothing",
        "export csv",
        "c",
        "zzzz",
        "",
    ]
    .iter()
    .map(|q| {
        (
            "lr_cmd_fuzzy",
            json!({"q": q, "items": items, "recent": ["calc", "xic"]}).to_string(),
        )
    })
    .collect();
    v.push((
        "lr_cmd_fuzzy",
        json!({"q": "e", "items": items}).to_string(),
    ));
    v.push(("lr_cmd_fuzzy", "{}".into()));
    v.push((
        "lr_cmd_fuzzy",
        json!({"q": "a", "items": [{"label": "x"}]}).to_string(),
    ));
    v
}

fn core(_op: &str, body: &str) -> mzlab_core::error::Result<String> {
    mzlab_core::cmdfuzzy::route(body)
}

#[test]
fn the_app_gives_the_answer_of_the_core_and_the_same_error_keys() {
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
