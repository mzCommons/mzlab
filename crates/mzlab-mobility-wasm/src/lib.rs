//! wasm-bindgen bridge of `api/mobility` (`mzlab_core::mobility_map`, `docs/agenti/mobility-map.md`): the map of m/z against ion mobility over a
//! time window, or the mobilogram of one ion, from the `.mzidx` and the mzML of a file. A `.wasm` of its own (the engine has no room for it), fetched
//! by the worker of the engine on the first request (`mzlab/web/rust-mobility.js`). Errors are JSON `{"error_key", "params"}` strings, as in the engine.
#![forbid(unsafe_code)]
use js_sys::{Function, Uint8Array};
use mzlab_core::idxread::{Index, ReadAt};
use mzlab_core::routes::{Query, Routes};
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "mobility/1";

fn error_json(e: &mzlab_core::Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// The message of a panic goes to a global of the worker (`__mzlabPanic`) before the abort, as in the engine.
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| {
        let _ = js_sys::Reflect::set(
            &js_sys::global(),
            &"__mzlabPanic".into(),
            &info.to_string().into(),
        );
    }));
}

/// Bytes of a file asked to JS: `read(offset, length) -> Uint8Array` (as the engine's reader).
struct JsReader(Function);

impl ReadAt for JsReader {
    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> mzlab_core::Result<()> {
        let bad = || mzlab_core::idxread::read_error(off, buf.len());
        let v = self
            .0
            .call2(
                &JsValue::NULL,
                &(off as f64).into(),
                &(buf.len() as f64).into(),
            )
            .map_err(|_| bad())?;
        let a: Uint8Array = v.dyn_into().map_err(|_| bad())?;
        if a.length() as usize != buf.len() {
            return Err(bad());
        }
        a.copy_to(buf);
        Ok(())
    }
}

/// `api/mobility` (`mobility_map::route`) over the `.mzidx` of a file (`size`, `read`) and its mzML (`mzml_read`); `pol` as the engine's
/// `set_polarity` (0 = every section).
#[wasm_bindgen]
pub fn mobility(
    size: f64,
    read: Function,
    pol: i32,
    mzml_read: Function,
    query: &str,
) -> Result<String, JsValue> {
    let mut r = Routes::new(Index::open(JsReader(read), size as u64).map_err(|e| error_json(&e))?);
    r.pol = [1, -1].contains(&pol).then_some(pol as i8);
    mzlab_core::mobility_map::route(&mut r, &Query::parse(query), &mut JsReader(mzml_read))
        .map_err(|e| error_json(&e))
}
