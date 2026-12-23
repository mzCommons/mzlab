use wasm_bindgen::prelude::*;

/// Add optional analytical results to the readiness JSON returned by flowtab.
#[wasm_bindgen]
pub fn flow_report_payloads(readiness: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::with_payloads(readiness).map_err(crate::js_err)
}

/// Propose the tracks of the emerging-signals report (`emerging-map/1`) from one request of the report inputs.
#[wasm_bindgen]
pub fn flow_report_map(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::emerging_map(request.as_bytes()).map_err(crate::js_err)
}
