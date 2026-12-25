//! wasm-bindgen bridge of `api/tic_background` (`mzlab_core::ticbg_route`, `docs/agenti/tic-background.md`): the TIC or BPC without the chemical
//! background, over the `.mzidx` of a file and of its blank. A `.wasm` of its own (the engine has no room for it), fetched by the worker of the
//! engine on the first request (`load("ticfondo")` of `mzlab/web/rust-msngrafo.js`). Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use js_sys::Function;
use mzlab_bridge::{error_json, JsReader};
use mzlab_core::idxread::Index;
use mzlab_core::routes::{Query, Routes};
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("ticfondo/1");

fn routes_of(size: f64, read: Function, pol: i32) -> Result<Routes<JsReader>, JsValue> {
    let mut r = Routes::new(Index::open(JsReader(read), size as u64).map_err(|e| error_json(&e))?);
    r.pol = [1, -1].contains(&pol).then_some(pol as i8);
    Ok(r)
}

/// `api/tic_background` (`ticbg_route::route_pair`) over the `.mzidx` of a file and, for `mode=blank`, of its blank (`blank_read` null = none);
/// `pol` as the engine's `set_polarity` (0 = every section). Empty = not served (a filtered trace).
#[wasm_bindgen]
pub fn tic_background(
    size: f64,
    read: Function,
    pol: i32,
    blank_size: f64,
    blank_read: Option<Function>,
    blank_pol: i32,
    query: &str,
) -> Result<String, JsValue> {
    let mut r = routes_of(size, read, pol)?;
    let mut b = match blank_read {
        Some(f) => Some(routes_of(blank_size, f, blank_pol)?),
        None => None,
    };
    let out = mzlab_core::ticbg_route::route_pair(&mut r, b.as_mut(), &Query::parse(query))
        .map_err(|e| error_json(&e))?;
    Ok(out.unwrap_or_default())
}
