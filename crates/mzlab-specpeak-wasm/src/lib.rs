//! wasm-bindgen bridge of `api/specpeak` and `api/specions` (`mzlab_core::specpeak`, `docs/agenti/data-channels.md`): the apex of a product-ion chromatogram, the window of `factor` x
//! FWHM, the two background sides and the background-subtracted spectrum, from the `.mzidx` of a sample (the bytes of `mzlab-cli spectrum get --peak auto`). A `.wasm`
//! of its own so that `rawxic` keeps its size; fetched by the worker of the engine on the first request (`load("specpeak")` of `mzlab/web/rust-raw.js`). Errors are JSON `{"error_key", "params"}` strings.
#![forbid(unsafe_code)]
use std::cell::RefCell;

use js_sys::{Function, Uint8Array};
use mzlab_core::idxread::ReadAt;
use mzlab_core::routes::{Query, Routes};
use mzlab_core::routes_held::Held;
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "specpeak/2";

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

/// Bytes of an index file asked to JS: `read(offset, length) -> Uint8Array` (the reader of `raw`, kept here so that neither module links the other).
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

thread_local! {
    /// The index of the last request, kept open for the next request on the same file (`mzlab_core::routes_held`).
    static HELD: RefCell<Held<JsReader>> = RefCell::default();
}

/// `route` over the index of `size` bytes read by `read`, `pol` as the engine's `set_polarity` (0 = every section). `key`, the page's name for the index
/// (changed when it is rebuilt), keeps it open for the next request; none opens it for this one only. Not inlined: one copy holds the index reader.
#[inline(never)]
fn answer(
    size: f64,
    read: Function,
    pol: i32,
    query: &str,
    key: Option<String>,
    route: Route,
) -> Result<String, JsValue> {
    let pol = [1, -1].contains(&pol).then_some(pol as i8);
    HELD.with_borrow_mut(|h| {
        h.answer(key, size as u64, JsReader(read), pol, |r| {
            route(r, &Query::parse(query))
        })
    })
    .map(Option::unwrap_or_default)
    .map_err(|e| error_json(&e))
}

/// A route of `Routes` that answers a query.
type Route = fn(&mut Routes<JsReader>, &Query) -> mzlab_core::Result<Option<String>>;

/// Lets the held index go: the page removed or replaced its file.
#[wasm_bindgen]
pub fn forget() {
    HELD.with_borrow_mut(Held::forget);
}

/// `api/specpeak?rt0=A&rt1=B[&level=..&precursor=..&factor=..&side_min=..&gap_min=..&min_sn=..&min_points=..&tol_ppm=..&min_net=..&fill_ms=..]` (`Routes::spec_peak_route`, the
/// answer of `mzlab-cli spectrum get --peak auto`: the apex, the window, the sides, the background and the spectrum) over the `.mzidx` of `size` bytes read
/// by `read`; `pol` as in `raw_xic`.
#[wasm_bindgen]
pub fn spec_peak(
    size: f64,
    read: Function,
    pol: i32,
    query: &str,
    key: Option<String>,
) -> Result<String, JsValue> {
    answer(size, read, pol, query, key, Routes::spec_peak_route)
}

/// `api/specions?[rt0=A&rt1=B][&level=..&precursor=..&scans=..&min_rel=..]` (`Routes::spec_ions_route`, the answer of `mzlab-cli spectrum ions`: a row per ion
/// of the mean spectrum), asked as `spec_peak`. It shares the cells and the reader with it, so it lives in the same module.
#[wasm_bindgen]
pub fn spec_ions(
    size: f64,
    read: Function,
    pol: i32,
    query: &str,
    key: Option<String>,
) -> Result<String, JsValue> {
    answer(size, read, pol, query, key, Routes::spec_ions_route)
}
