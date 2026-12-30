//! Compare the shared synthetic spectrum with the site's wasm-bindgen export.
//! The Python harness supplies the Node package built for the isotope tests.
use serde_json::{json, Value};
use std::process::Command;

fn site(request: &str) -> Option<Value> {
    let pkg = std::env::var_os("MZLAB_ISOFIT_WASM_PKG")?;
    let script = r#"
        const wasm = require(require('path').resolve(process.argv[1], 'mzlab_spectrum_wasm.js'));
        let answer;
        try { answer = {text: wasm.iso_simulate(process.argv[2])}; }
        catch (e) { answer = {error: JSON.parse(String(e))}; }
        process.stdout.write(JSON.stringify(answer));
    "#;
    let out = Command::new("node")
        .arg("-e")
        .arg(script)
        .arg(pkg)
        .arg(request)
        .output()
        .expect("run the site module");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn synthetic_centroids_and_profiles_match_the_engine() {
    let mut input = json!({
        "formula": "C6H12O6",
        "adducts": [{"name": "[M+H]+"}, {"name": "[M+Na]+", "percent": 35}],
        "width_da": 0.01,
        "scale": 420
    });
    for mode in ["centroid", "profile"] {
        if mode == "profile" {
            input["profile_points"] = json!(10);
        }
        let request = input.to_string();
        let native = mzlab_core::isosim::simulate_text(&request).unwrap();
        let doc: Value = serde_json::from_str(&native).unwrap();
        assert_eq!(doc["schema"], "isotope-simulation/1");
        assert_eq!(doc["mode"], mode);
        assert!(!doc["y"].as_array().unwrap().is_empty());
        assert_eq!(doc.get("py").is_some(), mode == "profile");
        if let Some(answer) = site(&request) {
            assert_eq!(answer["text"].as_str(), Some(native.as_str()));
        }
    }
    input["observed"] = json!([]);
    let request = input.to_string();
    let error = mzlab_core::isosim::simulate_text(&request).unwrap_err();
    if let Some(answer) = site(&request) {
        assert_eq!(answer["error"]["error_key"], error.key);
    }
}
