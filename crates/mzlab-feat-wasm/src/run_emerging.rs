//! The tracks of the emerging-signals report in the browser (`.wasm` `flowemerging`): `mzlab_feat::flow_reports::emerging_map`, the function the CLI
//! (`flow report --inputs --map`) and the app route (`flow/reports`, `op: map`) call. A module of its own so that `flowreports` does not grow.

use wasm_bindgen::prelude::*;

/// The tracks (`emerging-map/1`) from one request of the report inputs with `settings`. Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_report_map(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::emerging_map(request.as_bytes()).map_err(crate::js_err)
}
