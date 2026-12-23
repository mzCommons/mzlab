use wasm_bindgen::prelude::*;

/// Add optional analytical results to the readiness JSON returned by flowtab.
#[wasm_bindgen]
pub fn flow_report_payloads(readiness: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::with_payloads(readiness).map_err(crate::js_err)
}
