//! `table_why`: why an ion the user expects is not in the results (`why-missing/1`, `mzlab_feat::why`). The table is read by offsets as the other
//! exports read it; the `.mzidx` and the detection file of each series are read by offsets too, and a file the run did not keep is given with no size.

use js_sys::Function;
use mzlab_core::idxread::Index;
use mzlab_feat::why::Files;
use wasm_bindgen::prelude::*;

use crate::{core, js_err, table_reader, JsReader};

/// The `why-missing/1` of `request` (`mzlab_feat::why::route`). `index_read(k, offset, length)` reads the `.mzidx` of series `k` and
/// `det_read(k, ..)` its `.mzfeatf`; a size of 0 or less (or missing) is a file the run did not keep.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn table_why(
    table_read: Function,
    size: f64,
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
    core::why_json(
        &mut table_reader(table_read),
        size as u64,
        samples_json,
        request,
        &mut Files::new(index, det),
    )
    .map_err(js_err)
}
