//! `flow_why`: why an ion the table does not show is missing (`why-missing/1`, `mzlab_feat::why`). The table is the bytes of a `.mzfeat`; the `.mzidx` and the
//! detections of each series are read by offsets, and a file the run did not keep is given with no size. It lives in the module `hr`, which a Flow run has
//! already loaded and which carries the index reader and the formula code, so the table module stays as light as it was.

use js_sys::Function;
use mzlab_core::idxread::Index;
use wasm_bindgen::prelude::*;

use crate::JsReader;

/// `index_read(k, offset, length)` reads the `.mzidx` of series `k` and `det_read(k, ..)` its `.mzfeatf`; a size of 0 or less (or missing) is a file the run did
/// not keep. Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_why(
    table: &[u8],
    samples_json: &str,
    request: &str,
    index_read: Function,
    index_sizes: Vec<f64>,
    det_read: Function,
    det_sizes: Vec<f64>,
) -> std::result::Result<String, JsValue> {
    let held = |sizes: &[f64], k: usize| sizes.get(k).copied().filter(|s| *s > 0.0);
    let reader = |read: &Function, k: usize| JsReader {
        read: read.clone(),
        k: k as u32,
    };
    let index = |k: usize| {
        held(&index_sizes, k)
            .map(|s| Index::open(reader(&index_read, k), s as u64))
            .transpose()
    };
    let det = |k: usize| Ok(held(&det_sizes, k).map(|s| (reader(&det_read, k), s as u64)));
    let mut files = mzlab_feat::why::Files::new(index, det);
    let mut at = mzlab_feat::store::Slice(table);
    mzlab_feat::why::route_table(
        &mut at,
        table.len() as u64,
        samples_json,
        request,
        &mut files,
    )
    .map_err(crate::js_err)
}
