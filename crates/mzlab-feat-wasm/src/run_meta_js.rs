//! JS exports of the Flow meta of a job (`flow_file_sha`, `flow_idx_source`, `flow_job_meta`); the plain functions are `mzlab_ops::run::feat::run::meta`. The
//! recipe and the lineage of a job read the plan, so they come from the `.wasm` that holds the planner (`rotte`: `flow_job_recipe`, `flow_job_lineage`).
#![cfg(feature = "detect")]
use mzlab_ops::run::feat::run::meta;

#[cfg(feature = "detect")]
mod export {
    use super::meta;
    use js_sys::{Array, Function};
    use wasm_bindgen::prelude::*;

    /// `{"bytes","sha256"}` of file 0 of `read(0, offset, length)` (`file_sha`).
    #[wasm_bindgen]
    pub fn flow_file_sha(read: Function, size: f64) -> std::result::Result<String, JsValue> {
        let mut r = crate::JsReader { read, k: 0 };
        let sha = meta::file_sha(&mut r, size as u64).map_err(crate::js_err)?;
        Ok(format!("{{\"bytes\":{size},\"sha256\":\"{sha}\"}}"))
    }

    /// The `source` of the index that is file 0 of `read`, as it is: `size` and `sha256` of the file it was made from (what the plan names as input in
    /// the record of a run) and `lost` when its read was partial, which the page hands to `record_prov` as `flow run` records `index.mzidx`.
    #[wasm_bindgen]
    pub fn flow_idx_source(read: Function, size: f64) -> std::result::Result<String, JsValue> {
        let ix = crate::open_one(&read, 0, size).map_err(crate::js_err)?;
        Ok(mzlab_core::flow::value_text(&ix.source))
    }

    /// `signals/1` of the `.mzfeatf` `stored`: its `most` strongest signals, for the page of a run that goes on.
    #[wasm_bindgen]
    pub fn flow_signals(stored: &[u8], most: usize) -> std::result::Result<String, JsValue> {
        let mut r = mzlab_feat::store::Slice(stored);
        mzlab_feat::signals::signals_json(&mut r, stored.len() as u64, most).map_err(crate::js_err)
    }

    /// The meta of a job (`job_meta_series`, JSON): `lineage` is its text from `flow_job_lineage` of `rotte`. `read(k, offset, length)` reads index 0 (the first
    /// of the series) and 1 (the file of a detection), then, for an alignment, the indexes of all the files of the series from 2 on (they hold the floor each
    /// file estimated); `sizes` their sizes; `files` the `.mzfeatf` of an alignment (empty for a detection).
    #[wasm_bindgen]
    pub fn flow_job_meta(
        lineage: &str,
        read: Function,
        sizes: Vec<f64>,
        files: Array,
        budget_mb: f64,
    ) -> std::result::Result<String, JsValue> {
        let mut first = crate::open_one(&read, 0, sizes[0]).map_err(crate::js_err)?;
        let mut own = crate::open_one(&read, 1, sizes[1]).map_err(crate::js_err)?;
        let mut src = crate::JsStored { files };
        let series = (sizes.len().saturating_sub(2), |k: usize| {
            crate::open_one(&read, k + 2, sizes[k + 2])
        });
        let m = meta::job_meta_series(
            lineage,
            (&mut first, &mut own),
            series,
            Some(&mut src),
            budget_mb,
        )
        .map_err(crate::js_err)?;
        Ok(meta::meta_json(&m))
    }
}
