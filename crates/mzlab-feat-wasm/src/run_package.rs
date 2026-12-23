//! The Flow package and the long CSV of the attribution table in the browser (`.wasm` `flowpkg`): `mzlab_ops::flowpkg::route`, the function the app's
//! `flow/package` calls. Loaded by the page only when a package is saved or opened.

use js_sys::{Function, Uint8Array};
use mzlab_core::error::Error;
use wasm_bindgen::prelude::*;

/// One operation: `write` (packed members to a package), `read` (a package to its packed members), `info` (`flowpkg-info/1`) or `long` (a CSV or TSV of an
/// `attrib/1`). Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_package(
    op: &str,
    params_json: &str,
    body: &[u8],
) -> std::result::Result<Vec<u8>, JsValue> {
    mzlab_ops::flowpkg::route(op, params_json, body).map_err(crate::js_err)
}

/// The package of a run folder (`body`: its files packed, `../samples.json` for the samples beside it). `attrib(table, samples, request)` is `table_attrib` of the
/// `table` `.wasm`, which this module does without; what it throws is thrown again as it is.
#[wasm_bindgen]
pub fn flow_package_save(body: &[u8], attrib: &Function) -> std::result::Result<Vec<u8>, JsValue> {
    let mut thrown = None;
    let mut build = |table: &[u8], samples: Option<&str>, request: &str| {
        let bytes = Uint8Array::from(table);
        let (list, ask) = (samples.unwrap_or(""), JsValue::from_str(request));
        let made = attrib.call3(&JsValue::NULL, &bytes, &JsValue::from_str(list), &ask);
        let text = made.map_err(|e| thrown = Some(e)).ok();
        text.and_then(|t| t.as_string())
            .ok_or_else(|| Error::new("err.attrib.read"))
    };
    let made = mzlab_ops::flowpkg::folder::save(body, &mut build);
    made.map_err(|e| thrown.unwrap_or_else(|| crate::js_err(e)))
}
