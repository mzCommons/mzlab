use wasm_bindgen::prelude::*;

/// Add optional analytical results to the readiness JSON returned by flowtab.
#[cfg(not(feature = "flow_emerging"))]
#[wasm_bindgen]
pub fn flow_report_payloads(readiness: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::with_payloads(readiness).map_err(crate::js_err)
}

/// The tracks (`emerging-map/1`) of the emerging-signals report from `{attrib, files, settings}`: the `.wasm` `flowemerging`, a module of its own
/// so that `flowreports` (near its cap) does not grow. Errors are JSON `{"error_key","params"}` texts.
#[cfg(feature = "flow_emerging")]
#[wasm_bindgen]
pub fn flow_report_map(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::emerging_map(request.as_bytes()).map_err(crate::js_err)
}

/// The inclusion list (CSV) of the MS2 action `id` of a follow-up report: `report` is the enriched document or the payload of that report.
#[wasm_bindgen]
pub fn flow_follow_inclusion(report: &str, id: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::inclusion(report, id).map_err(crate::js_err)
}
