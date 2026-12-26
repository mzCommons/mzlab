//! `MspEditor`: the `.wasm` side of `msp-edit/1` (`mzlab_lib::mspedit`, also `mzlab-cli lib edit` and the app's `mspedit` op). The worker keeps the file open and runs a plan at every choice of the user.
use crate::js_err;
use mzlab_lib::mspedit::MspDoc;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct MspEditor {
    doc: MspDoc,
    msp: String,
}

#[wasm_bindgen]
impl MspEditor {
    /// The library of a file. Errors as `{"error_key", "params"}`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str, bytes: &[u8]) -> std::result::Result<MspEditor, JsValue> {
        let doc = MspDoc::read(name, bytes).map_err(js_err)?;
        Ok(MspEditor {
            doc,
            msp: String::new(),
        })
    }

    /// The `msp-edit/1` document of a plan; the file it describes is then in `text`.
    pub fn run(&mut self, plan_json: &str) -> std::result::Result<String, JsValue> {
        let done = self.doc.run(plan_json).map_err(js_err)?;
        self.msp = done.msp;
        Ok(done.json)
    }

    /// The library written by the last `run`.
    pub fn text(&self) -> String {
        self.msp.clone()
    }
}
