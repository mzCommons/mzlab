//! wasm-bindgen bridge of `api/mobility` (`mzlab_core::mobility_map`, `docs/agenti/mobility-map.md`): the map of m/z against ion mobility over a
//! time window, or the mobilogram of one ion, from the `.mzidx` and the mzML of a file. A `.wasm` of its own (the engine has no room for it), fetched
//! by the worker of the engine on the first request (`mzlab/web/rust-mobility.js`). Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use js_sys::{Function, Uint8Array};
use mzlab_bridge::{error_json, JsReader};
use mzlab_core::idxread::Index;
use mzlab_core::mobility_frames::Frames;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::source::Scansioni;
use wasm_bindgen::prelude::*;

mzlab_bridge::bridge!("mobility/2");

/// Scan `k` of a sample of a maker's file as its readers module packs it (`mobility_frames::pack`): `frame(k) -> Uint8Array`.
fn packed(frame: &Function, k: usize) -> Option<Vec<u8>> {
    let v = frame.call1(&JsValue::NULL, &(k as f64).into()).ok()?;
    Some(v.unchecked_into::<Uint8Array>().to_vec())
}

/// `api/mobility` (`mobility_map::route`) over the `.mzidx` of a file (`size`, `read`) and its scans: `scans` reads the bytes of its mzML, or with
/// `frames` gives a scan of the maker's file (`packed`). `pol` as the engine's `set_polarity` (0 = every section).
#[wasm_bindgen]
pub fn mobility(
    size: f64,
    read: Function,
    pol: i32,
    scans: Function,
    frames: bool,
    query: &str,
) -> Result<String, JsValue> {
    let mut r = Routes::new(Index::open(JsReader(read), size as u64).map_err(|e| error_json(&e))?);
    r.pol = [1, -1].contains(&pol).then_some(pol as i8);
    // one `route` for both: a copy of it for each source would not fit the module
    let (mut frame, mut mzml);
    let src: &mut dyn Scansioni = if frames {
        frame = Frames(|k| packed(&scans, k));
        &mut frame
    } else {
        mzml = JsReader(scans.clone());
        &mut mzml
    };
    mzlab_core::mobility_map::route(&mut r, &Query::parse(query), src).map_err(|e| error_json(&e))
}
