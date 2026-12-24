//! wasm-bindgen bridge of the routes that read a short text or a list of names and touch no raw file: the search box (`search_box`, `search_number`, `search_commands`), the reader
//! of typed text (`read`), the lists of reference ions (`reflist_*`), the words, fields and pairing of the sample names (`samples_*`) and the Thermo sequence (`sequence`).
//! One `.wasm` for all of them because they share most of their code (docs/agenti/wasm-join.md); fetched on the first of these requests (`rust-worker.js`, `rust-textread.js`,
//! `rust-lists.js`, `rust-rolewords.js`, `rust-sequence.js`). `mzlab-cli` and the app give the same bytes. Errors are JSON `{"error_key", "params"}`.
#![forbid(unsafe_code)]
use wasm_bindgen::prelude::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "search/2";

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

/// A route of the engine as the page calls it: JSON text in, JSON text out.
fn text(r: mzlab_core::Result<String>) -> Result<String, JsValue> {
    r.map_err(|e| JsValue::from_str(&e.to_json()))
}

/// The search/1 request (`{"text", "hr"?, "pol"?, "scans"?, "rt_range"?, "table"?, "contam"?, "names"?, "tol_*"?}`) → the search/1 answer.
#[wasm_bindgen]
pub fn search_box(req: &str) -> Result<String, JsValue> {
    text(mzlab_core::search_box::route(req))
}

/// `mz-match/1` (`api/ricerca`): what a number is compatible with, the numeric match the search box is built on (`mzlab_core::search`).
#[wasm_bindgen]
pub fn search_number(req: &str) -> Result<String, JsValue> {
    text(mzlab_core::search::match_number(req))
}

/// The cmd-fuzzy/1 request (the texts of the commands the page shows and its recent ids) → the cmd-fuzzy/1 answer.
#[wasm_bindgen]
pub fn search_commands(req: &str) -> Result<String, JsValue> {
    text(mzlab_core::cmdfuzzy::route(req))
}

/// `{"text", "hr"?, "pol"?, "want"?, "ans"?}` -> the `read/1` document of `mzlab-cli ion read`.
#[wasm_bindgen]
pub fn read(input: &str) -> Result<String, JsValue> {
    text(mzlab_core::textread::route(input))
}

/// `reflist/1`: a CSV of reference ions as items and line-numbered errors.
#[wasm_bindgen]
pub fn reflist_parse(req: &str) -> Result<String, JsValue> {
    text(mzlab_core::reflist::route(req))
}

/// `reflist-match/1`: the entries of a set of reference ions inside a window of an m/z.
#[wasm_bindgen]
pub fn reflist_match(req: &str) -> Result<String, JsValue> {
    text(mzlab_core::reflist::lookup::route(req))
}

/// `{"roles":{ROLE:[WORDS]}, "model"?, "files"|"samples"}` → the `model` answer with `role_words` (the log of each word used).
#[wasm_bindgen]
pub fn samples_model(input: &str) -> Result<String, JsValue> {
    text(mzlab_core::samples::model_route(input))
}

/// `{"names":[...], "candidates"?}` → the blank, QC and wash suggested by the words of the names (`mzlab_core::samples::role_suggest_route`).
#[wasm_bindgen]
pub fn samples_suggest(input: &str) -> Result<String, JsValue> {
    text(mzlab_core::samples::role_suggest_route(input))
}

/// `{"names":[...]}` → the fields read from each name with their spans, rules and status (`mzlab_core::samples::name_preview_route`).
#[wasm_bindgen]
pub fn samples_preview(input: &str) -> Result<String, JsValue> {
    text(mzlab_core::samples::name_preview_route(input))
}

/// `{"samples": TEXT, "files": [NAMES], "roles"?}` → the `sample-pair/1` of `mzlab-cli sample pair --json`.
#[wasm_bindgen]
pub fn samples_pair(input: &str) -> Result<String, JsValue> {
    text(mzlab_core::samples::pair_route(input))
}

/// The `sequence/1` document of the bytes of a `.sld` file named `name` (the name only goes to the notices).
#[wasm_bindgen]
pub fn sequence(bytes: &[u8], name: &str) -> Result<String, JsValue> {
    text(mzlab_core::sequence::read(bytes, name).map(|s| mzlab_core::sequence::to_json(&s)))
}
