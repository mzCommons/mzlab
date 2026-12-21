//! `flow_match_set`: `table.match` against several libraries (`mzlab_lib::flowmatch::match_json_set`, the function `flow run` calls), next to `flow_match` of `lib.rs`.
use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;

/// `library_names[k]` and `libraries[k]` are the k-th file. The same spectrum found in more than one file is one candidate that names the others (`also_in`).
/// The error is the JSON `{"error_key", "params"}` text.
#[wasm_bindgen]
pub fn flow_match_set(
    step: &str,
    algorithm: &str,
    params_json: &str,
    query_name: &str,
    query: &[u8],
    library_names: Vec<String>,
    libraries: Vec<Uint8Array>,
) -> std::result::Result<String, JsValue> {
    let bytes: Vec<Vec<u8>> = libraries.iter().map(Uint8Array::to_vec).collect();
    let files: Vec<(&str, &[u8])> = library_names
        .iter()
        .map(String::as_str)
        .zip(bytes.iter().map(Vec::as_slice))
        .collect();
    mzlab_lib::flowmatch::match_json_set(step, algorithm, params_json, (query_name, query), &files)
        .map_err(|e| JsValue::from_str(&e))
}
