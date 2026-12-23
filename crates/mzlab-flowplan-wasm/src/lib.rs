//! wasm-bindgen bridge of the Flow plan compiler: `flow_auto` calls `mzlab_core::flow::auto_from_json`, the function `mzlab-cli flow auto` calls, so the page and
//! the CLI write the same `flowauto/1` bytes; `FlowBatch` (`batch.rs`) is the batch of `mzlab-cli flow batch` (`flowbatch/1`). A `.wasm` of its own (`flowplan`). Errors are JSON `{"error_key","params"}` strings.
#![forbid(unsafe_code)]
use mzlab_core::error::Error;
mod batch;
mod input;
pub use batch::FlowBatch;
use input::{auto_from_json, facts_list, facts_of_info, options};
use mzlab_core::json::Out;
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with (`flowtp/1` is the module with the TP chain).
#[cfg(not(feature = "tp"))]
const BRIDGE: &str = "flowplan/2";
#[cfg(feature = "tp")]
const BRIDGE: &str = "flowtp/1";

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
    o.raw("]");
    if !f.polarity_from.is_empty() {
        o.raw(",\"polarity_from\":").str(&f.polarity_from);
    }
    o.raw(",\"lc\":").str(&f.lc);
    o.raw(",\"windows_ok\":")
        .raw(if f.windows_ok { "true" } else { "false" });
    if f.mixed {
        o.raw(",\"mixed\":true");
    }
    o.raw(",\"samples\":").int(i64::from(f.samples));
    // only when the user corrected a reading: the facts of any other file keep their bytes
    if !f.functions.is_empty() {
        o.raw(",\"functions\":").str(&f.functions);
    }
    o.raw("}");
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
    let files = facts_list(facts_json).map_err(js_err)?;
    let opts = options(preset, libraries_json, sets).map_err(js_err)?;
    auto_from_json(&files, &opts, steps_json).map_err(js_err)
}

/// As `flow_auto`, with the TP option of the dialog: `tp_json` is `{"query","candidates":[{"id","name","formula","smiles","synonyms"}],"adduct","max","confirmed"}`
/// (the page looks the molecule up and passes the records it found, as `mzlab-cli flow auto --tp` does). Only in the module `flowtp`.
#[cfg(feature = "tp")]
#[wasm_bindgen]
pub fn flow_auto_tp(
    facts_json: &str,
    preset: &str,
    libraries_json: &str,
    sets: &str,
    steps_json: &str,
    tp_json: &str,
) -> std::result::Result<String, JsValue> {
    let files = facts_list(facts_json).map_err(js_err)?;
    let mut opts = options(preset, libraries_json, sets).map_err(js_err)?;
    opts.tp = Some(input::tp_request(tp_json).map_err(js_err)?);
    auto_from_json(&files, &opts, steps_json).map_err(js_err)
}
