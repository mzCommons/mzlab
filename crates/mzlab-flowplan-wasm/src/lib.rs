//! wasm-bindgen bridge of the Flow plan compiler: `flow_auto` calls `mzlab_core::flow::auto_from_json`, the function `mzlab-cli flow auto` calls, so the page and
//! the CLI write the same `flowauto/1` bytes. A `.wasm` of its own (`flowplan`). Errors are JSON `{"error_key","params"}` strings.
#![forbid(unsafe_code)]
use mzlab_core::error::Error;
mod input;
use input::{auto_from_json, facts_of_info};
use mzlab_core::json::{parse, Out, Value};
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "flowplan/1";

fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The facts of one file as JSON, from its `file info` document (`kind` is `mzml` or `raw`; `bytes` is the size, -1 when unknown).
#[wasm_bindgen]
pub fn flow_facts(
    name: &str,
    kind: &str,
    bytes: f64,
    info_json: &[u8],
) -> std::result::Result<String, JsValue> {
    let size = (bytes >= 0.0).then_some(bytes as u64);
    let f = facts_of_info(name, kind, size, info_json).map_err(js_err)?;
    let mut o = Out::default();
    o.raw("{\"name\":").str(&f.name);
    o.raw(",\"sha256\":").str(&f.sha256);
    o.raw(",\"bytes\":").num(f.bytes.map_or(-1.0, |b| b as f64));
    o.raw(",\"kind\":").str(&f.kind);
    o.raw(",\"acquisition\":").str(&f.acquisition);
    o.raw(",\"resolution\":").str(&f.resolution);
    o.raw(",\"polarity\":[");
    for (k, p) in f.polarity.iter().enumerate() {
        if k > 0 {
            o.raw(",");
        }
        o.int(i64::from(*p));
    }
    o.raw("],\"lc\":").str(&f.lc);
    o.raw(",\"windows_ok\":")
        .raw(if f.windows_ok { "true" } else { "false" });
    o.raw(",\"samples\":").int(i64::from(f.samples)).raw("}");
    Ok(o.0)
}

/// `flowauto/1` for the facts of the files (`[flow_facts, ...]`), the preset (`auto` or an id), the libraries (`[{"name","sha256","bytes"}]`), the
/// `INSTANCE.NAME=VALUE` edits (`sets`, one per line) and the step registry of the page.
#[wasm_bindgen]
pub fn flow_auto(
    facts_json: &str,
    preset: &str,
    libraries_json: &str,
    sets: &str,
    steps_json: &str,
) -> std::result::Result<String, JsValue> {
    let doc = parse(facts_json.as_bytes()).map_err(js_err)?;
    let mut files = Vec::new();
    for v in doc.arr() {
        let s = |k: &str| v.get(k).and_then(Value::str).unwrap_or("").to_string();
        files.push(mzlab_core::flow::auto::Facts {
            name: s("name"),
            sha256: s("sha256"),
            bytes: v
                .get("bytes")
                .and_then(Value::f64)
                .filter(|b| *b >= 0.0)
                .map(|b| b as u64),
            kind: s("kind"),
            acquisition: s("acquisition"),
            resolution: s("resolution"),
            polarity: v.get("polarity").map_or(vec![], |p| {
                p.arr()
                    .iter()
                    .filter_map(|x| x.f64())
                    .map(|x| x as i8)
                    .collect()
            }),
            lc: s("lc"),
            windows_ok: v.get("windows_ok").and_then(Value::bool).unwrap_or(false),
            samples: v
                .get("samples")
                .and_then(Value::f64)
                .map_or(1, |n| n as u32),
        });
    }
    let sets: Vec<String> = sets
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    let preset = if preset.is_empty() { "auto" } else { preset };
    auto_from_json(&files, preset, libraries_json, &sets, steps_json).map_err(js_err)
}
