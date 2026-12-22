//! `features.mrm` of the Flow in the browser (`mzlab_feat::mrm::mrm_table`), in the `.wasm` `flowstat`: the table engine it needs is +13 % on `flowtab`, over its cap, and `flowstat`
//! has the room and serves the statistics that follow. Loaded by the page only when the step runs.

use mzlab_feat::flow_ms2::{json_params, manifest_of, Data, Source};
use wasm_bindgen::prelude::*;

/// The `.mzfeat` of `features.mrm` and its warnings over the mzML files of `manifest` (JSON `[{"name","len"}]`, in the order of the plan) that `read(k, offset, length)` gives, each read in
/// blocks after its estimate, within `budget_mb` (0 = the default of the page). Errors are JSON `{"error_key","params"}` texts (`error.memoryBudget`, phase `read`).
#[wasm_bindgen]
pub fn flow_mrm(
    params_json: &str,
    manifest: &str,
    read: js_sys::Function,
    budget_mb: f64,
) -> std::result::Result<Tabled, JsValue> {
    let cap = mzlab_core::budget::MemBudget::from_request(budget_mb).cap();
    let params = json_params(params_json).map_err(crate::js_err)?;
    let list = manifest_of(manifest, "err.transitions.manifest").map_err(crate::js_err)?;
    let mut srcs: Vec<_> = (0..list.len())
        .map(|k| crate::run_read::blocks(&read, k as u32, list[k].1))
        .collect();
    let mut files: Vec<Source> = list
        .iter()
        .zip(&mut srcs)
        .map(|(f, r)| (f.0.as_str(), Data::Blocks(&mut **r, f.1)))
        .collect();
    let made = mzlab_feat::mrm::mrm_table(&params, &mut files, cap).map_err(crate::js_err)?;
    Ok(Tabled(made))
}

/// What `flow_mrm` made: the table (taken once, not copied twice) and the `warn.*` keys of the record as a JSON array.
#[wasm_bindgen]
pub struct Tabled(mzlab_feat::mrm::Tabled);

#[wasm_bindgen]
impl Tabled {
    pub fn take_bytes(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.0.table)
    }
    pub fn warnings(&self) -> String {
        let mut o = mzlab_core::json::Out::default();
        o.raw("[");
        for (k, w) in self.0.warnings.iter().enumerate() {
            o.raw(if k > 0 { "," } else { "" }).str(w);
        }
        o.raw("]");
        o.0
    }
}
