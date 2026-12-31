//! `api/origin` ("where does this ion come from?") over the indexes of the files of the session. A `.wasm` of its own (`wasm-feat/origin/`),
//! loaded on the first request: the engine has no room for the report. The answer is the bytes the app's native engine gives.
use std::collections::HashMap;

use js_sys::Function;
use mzlab_bridge::{error_json, JsReader};
use mzlab_core::idxread::Index;
use mzlab_core::originroute::{origin_route, session_items, Ask};
use mzlab_core::routes::{Query, Routes};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// `items` = `[{slot, label, time, full}]`; by slot: `reads[k](offset, length)` gives the `.mzidx`, `sizes[k]` its size (< 0 = none), `pols[k]`
/// and `parts[k]` the polarity part and the experiment of a mixed file. `query` = `mz`, `parent`, `rt0`, `rt1`, `formula`. Empty = Python's.
/// An error is thrown as the JSON text `{error_key, params}`.
#[wasm_bindgen]
pub fn origin(
    items: &str,
    k: i32,
    query: &str,
    reads: js_sys::Array,
    sizes: Vec<f64>,
    pols: Vec<i32>,
    parts: Vec<String>,
) -> std::result::Result<String, JsValue> {
    let metas = session_items(items).map_err(|e| error_json(&e))?;
    let q = Query::parse(query);
    let num = |n: &str| q.num(n).map_err(|e| error_json(&e));
    let (Some(mz), Some(parent)) = (num("mz")?, num("parent")?) else {
        return Ok(String::new());
    };
    let ask = Ask {
        k: k as i64,
        mz,
        parent,
        rt0: num("rt0")?,
        rt1: num("rt1")?,
        formula: q.some("formula"),
    };
    let mut routes = HashMap::new();
    for (slot, &size) in sizes.iter().enumerate() {
        if size.is_nan() || size < 0.0 {
            continue;
        }
        let reader = JsReader(reads.get(slot as u32).unchecked_into::<Function>());
        let mut r = Routes::new(Index::open(reader, size as u64).map_err(|e| error_json(&e))?);
        r.pol = pols
            .get(slot)
            .filter(|p| [1, -1].contains(*p))
            .map(|&p| p as i8);
        if let Some(tag) = parts.get(slot).filter(|t| !t.is_empty()) {
            r.idx.keep_part(tag);
        }
        routes.insert(slot as u32, r);
    }
    let rep = origin_route(&metas, &mut routes, &ask).map_err(|e| error_json(&e))?;
    Ok(rep.map_or_else(String::new, |r| mzlab_core::jsonb::write(&r)))
}
