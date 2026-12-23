use wasm_bindgen::prelude::*;

/// Add optional analytical results to the readiness JSON returned by flowtab.
#[wasm_bindgen]
pub fn flow_report_payloads(readiness: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::flow_reports::with_payloads(readiness).map_err(crate::js_err)
}

/// Optional worker-local cache. The legacy one-shot export stays available.
#[wasm_bindgen]
#[derive(Default)]
pub struct PayloadSession(mzlab_feat::flow_reports::PayloadCache);

#[wasm_bindgen]
impl PayloadSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn run(&mut self, readiness: &str) -> std::result::Result<String, JsValue> {
        self.0.run(readiness).map_err(crate::js_err)
    }
}
