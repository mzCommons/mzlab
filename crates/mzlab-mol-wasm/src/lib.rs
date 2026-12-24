//! wasm-bindgen bridge of the molecule kit of Draw on the mol/1 record (`mzlab-mol` linked once): `check` gives `check/1`, what is wrong in the
//! drawing; `substructure` gives `substructure/1` (`substructure_db/1` over a structure list), where a drawn moiety occurs; `cip` gives `cip/1`, its R/S and E/Z; `descriptors` gives `descriptors/1`, its logP, TPSA and formula analysis;
//! `card_decisions` the `feature-decisions/1` of a feature card with its structure drawn; `sdf` gives the `sdf/1` file (molfile or SDF with data items); `draw` the 2D layout of a spec (`draw/1` scene, molfile or SVG; `draw_png` the PNG file); `structure_task` and `structure_proposals` give the assistant's structure task of one feature card and its checked answer; `open_file` gives `open/1`, the text the editor reads for a structure file (charset, empty CDXML attributes, binary CDX as base64). `parent` gives `parent/1`, the parent card of the Flow; `graph.rs` the labels, the cuts and the groups of a structure. One `.wasm` (`molkit`) for every function on a structure (`docs/agenti/wasm-join.md`);
//! the CLI (`mol check`, `mol search`, `mol cip`, `mol measure`, `mol export`, `mol draw`, `mol open`, `mol ecosar`) and the app (`feat/grafo`, kinds `check`, `sub`, `cip`, `descriptors`, `sdf`, `draw`, `open`) run the same
//! `mzlab_feat::chem` functions. `flow_moiety` is the Flow step `structure.moiety` (`moiety::moiety_text`, the function `flow run` calls).
//! Errors are JSON `{"error_key", "params"}` strings.
use mzlab_core::error::Error;
use wasm_bindgen::prelude::*;

mod graph;
pub use graph::*;

/// Stable version of the bridge: the page checks that the loaded `.wasm` is the one it was built with.
const BRIDGE: &str = "molkit/3";

pub(crate) fn js_err(e: Error) -> JsValue {
    JsValue::from_str(&e.to_json())
}

#[wasm_bindgen]
pub fn version() -> String {
    BRIDGE.to_string()
}

/// `parent/1`, the parent card of the Flow input `parent` (formula, masses, adducts per polarity, isotope pattern, logP and pKa as predictions, the link to a
/// reference MS2), of a request `{"spec", "db", "name", "adduct", "rt", "ms2"}` or of a stored card (`{"card", ...}`): the same bytes as `mzlab-cli mol parent --json`.
#[wasm_bindgen]
pub fn parent(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::parent_card::parent_json(request).map_err(js_err)
}

/// `check/1` of a request `{"molfile"}`, the same bytes as `mzlab-cli mol check`.
#[wasm_bindgen]
pub fn check(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::check::check_json(request).map_err(js_err)
}

/// `fukui-gate/1` of a request `{"molfile"}`: the 3D gate of the Fukui indices (`mzlab_feat::chem::fukui_3d`); the atoms and Å it returns go to `fukui_fixed` of the `.wasm` `chem`.
#[wasm_bindgen]
pub fn fukui_gate(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::fukui_3d::gate_json(request).map_err(js_err)
}

/// ECOSAR by file exchange: `{"structures": TABLE}` gives the input list (`ecosar-input/1`), `{"read": CSV, "table"?, "id"?}` the `ecosar/1` predictions; the same bytes as `mzlab-cli mol ecosar --json`.
#[wasm_bindgen]
pub fn ecosar(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::hypo::ecosar_io::ecosar_text(request).map_err(js_err)
}

/// The floor of aquatic toxicity of each structure: `{"structures": TABLE, "table"?, "id"?}` gives `baseline/1`; the same bytes as `mzlab-cli mol baseline --json`.
#[wasm_bindgen]
pub fn baseline(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::hypo::baseline::baseline_text(request).map_err(js_err)
}

/// `substructure/1` of a request `{"query", "targets"}`, or `substructure_db/1` of `{"query", "db"}`: the same bytes as `mzlab-cli mol search --sub`.
#[wasm_bindgen]
pub fn substructure(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::substructure::search_json(request).map_err(js_err)
}

/// The `draw/1` scene (or the molfile, `"format":"molfile"`) of a request `{"spec", "format", "layout", "db", "name"}`, the same bytes as `mzlab-cli mol draw`.
#[wasm_bindgen]
pub fn draw(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::draw::draw_json(request).map_err(js_err)
}

/// The PNG file of a request `{"spec", "format": "png", ...}` (the picture settings of `draw`), the same bytes as `mzlab-cli mol draw --format png`.
#[wasm_bindgen]
pub fn draw_png(request: &str) -> std::result::Result<Vec<u8>, JsValue> {
    mzlab_feat::chem::draw::draw_bytes(request).map_err(js_err)
}

/// `sdf/1` text of a request `{"molfile", "format", "ion", "name"}`, the same bytes as `mzlab-cli mol export`.
#[wasm_bindgen]
pub fn sdf(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::sdf::sdf_json(request).map_err(js_err)
}

/// `open/1` of the bytes of a structure file, the same bytes as `mzlab-cli mol open`.
#[wasm_bindgen]
pub fn open_file(data: &[u8]) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::structure_file::open_json_bytes(data).map_err(js_err)
}

/// Whether a file of this many bytes is read: `{"limit": L}`, else the `error.open.tooBig` error; the site asks it before reading a dropped file.
#[wasm_bindgen]
pub fn open_size(size: f64) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::structure_file::size_json_f64(size).map_err(js_err)
}

/// `cip/1` of a request `{"molfile"}`, the same bytes as `mzlab-cli mol cip`.
#[wasm_bindgen]
pub fn cip(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::cip::cip_json(request).map_err(js_err)
}

/// `descriptors/1` of a request `{"molfile"}` (logP, MR, TPSA, H-bond counts, rotors, average weight and `analysis/1`): the function mzDraw calls,
/// the same bytes as `mzlab-cli mol measure` and the app (`feat/grafo` kind `descriptors`).
#[wasm_bindgen]
pub fn descriptors(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::descriptors::descriptors_json(request).map_err(js_err)
}

/// `structure-task/1` of a request `{"docs": feature-card-docs/1, "parent"?}`: the text card and the closed task the assistant gets for one feature,
/// the same bytes as `mzlab-cli llm context REQUEST.json`.
#[wasm_bindgen]
pub fn structure_task(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::proposal::task_json(request).map_err(js_err)
}

/// `structure-proposals/1` of a request `{"task", "answer"}`: the model's 1-3 structures checked, actor `agent`, never a level; the same bytes as the CLI.
#[wasm_bindgen]
pub fn structure_proposals(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::proposal::proposals_json(request).map_err(js_err)
}

/// `highlight/1` of a request `{"molfile", "world", "selected", "layers"}`: the atoms and bonds a piece of evidence colours on the drawing, the same
/// bytes as `mzlab-cli mol hilite`.
#[wasm_bindgen]
pub fn hilite(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::hilite::hilite_json(request).map_err(js_err)
}

/// `structure.moiety`: the rows of the candidate table `table` that contain (or lack) the moiety; `params_json` is the step's parameters merged with
/// its defaults. The same bytes as `flow run`.
#[wasm_bindgen]
pub fn flow_moiety(params_json: &str, table: &[u8]) -> std::result::Result<String, JsValue> {
    let params = mzlab_core::json::parse(params_json.as_bytes())
        .map_err(|_| js_err(Error::new("error.sub.request")))?;
    mzlab_feat::chem::moiety::moiety_text(&params, table).map_err(js_err)
}

/// The user's `feature-decisions/1` of a feature card with the picture of its structure drawn (`chem::card_draw::drawn`), the text `card_page` of
/// `msngrafo` reads; the app's `feat/table` `card` and `mzlab-cli table card --decisions` draw the same bytes.
#[wasm_bindgen]
pub fn card_decisions(decisions: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::card_draw::drawn(decisions).map_err(js_err)
}
