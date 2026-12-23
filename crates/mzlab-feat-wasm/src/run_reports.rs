use wasm_bindgen::prelude::*;

/// Add optional analytical results to the readiness JSON returned by flowtab.
#[wasm_bindgen]
pub fn flow_report_payloads(readiness: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::with_payloads(readiness).map_err(crate::js_err)
}

/// The inclusion list (CSV) of the MS2 action `id` of a follow-up report: `report` is the enriched document or the payload of that report.
#[wasm_bindgen]
pub fn flow_follow_inclusion(report: &str, id: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::inclusion(report, id).map_err(crate::js_err)
}
