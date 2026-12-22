//! The Flow package and the long CSV of the attribution table in the browser (`.wasm` `flowpkg`): `mzlab_ops::flowpkg::route`, the function the app's
//! `flow/package` calls. Loaded by the page only when a package is saved or opened.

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
