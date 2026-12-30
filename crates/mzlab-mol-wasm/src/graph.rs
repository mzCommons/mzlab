//! The structure graph of `mzlab-feat` (`chem::graph`) for Draw, the hypotheses and `tp.generate`: a SMILES gives its formula, its functional groups (the
//! preconditions of `regole_tp/3`) and the products of its cleavages; a drawing gives its labels, its analysis, its cuts and the pieces of a bond. The app
//! (`feat/grafo`) and the CLI (`mol label`, `mol anal`, `mol cut`, `mol sel`, `mol link`, `mol mech`) call the same functions of `mzlab_feat::chem`.
use wasm_bindgen::prelude::*;

use crate::js_err;

/// `grafo/1` of a SMILES: `{"formula", "atoms", "groups", "fragments", "cuts"}` (see `mzlab_feat::chem::graph::analyse_json`).
#[wasm_bindgen]
pub fn analyse(smiles: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::graph::analyse_json(smiles).map_err(js_err)
}

/// `frag/1` of a V2000 molfile: the two pieces of the bond between atoms `a` and `b` (0-based positions in the file), or every cut outside the rings
/// when either is negative (see `mzlab_feat::chem::fragments::fragments_json`).
#[wasm_bindgen]
pub fn fragments(molfile: &str, a: i32, b: i32) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::fragments::fragments_json(molfile, a, b).map_err(js_err)
}

/// `parz/1` of a V2000 molfile and a delta «+O -H2»: formula, mass and m/z of [M+H]+ of the partial structure, `level` 3b
/// (see `mzlab_feat::chem::fragments::partial_json`).
#[wasm_bindgen]
pub fn partial(molfile: &str, delta: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::fragments::partial_json(molfile, delta).map_err(js_err)
}

/// `label/1` of the structures and arrows of a drawing: formula with isotopes, charge, monoisotopic and nominal mass, m/z, and the change
/// across each arrow (see `mzlab_feat::chem::labels::labels_json`; the same as `mzlab-cli mol label`).
#[wasm_bindgen]
pub fn labels(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::labels::labels_json(request).map_err(js_err)
}

/// `selection/1` of a request `{"molfile", "part"}`: formula, charge, monoisotopic and average mass, m/z, heavy atoms, rings and aromatic rings of a selection
/// or of the whole drawing (see `mzlab_feat::chem::sel::sel_json`; the same as `mzlab-cli mol sel`).
#[wasm_bindgen]
pub fn sel(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::sel::sel_json(request).map_err(js_err)
}

/// `link/1` of a request `{"smiles", "inchi", "part"}`: the percent-encoded URLs of the outside lookups of the right-click menu (PubChem, ChEBI,
/// BioTransformer) and what to copy before opening each (see `mzlab_feat::chem::link::link_json`; the same as `mzlab-cli mol link`). Nothing is fetched.
#[wasm_bindgen]
pub fn link(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::link::link_json(request).map_err(js_err)
}

/// `analysis/1` of one drawn structure `{"atoms": [...]}`: the `label/1` numbers plus average mass, mass % per element and the theoretical isotope pattern
/// (see `mzlab_feat::chem::analysis::analysis_json`; the same as `mzlab-cli mol anal`).
#[wasm_bindgen]
pub fn analysis(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::analysis::analysis_json(request).map_err(js_err)
}

/// `cut/1` of a request `{"molfile", "bonds", "mode", "cation", "gap"}`: the pieces of a cut across one or more bonds (homolytic, heterolytic or «+H»),
/// the atoms it changes and how far each piece moves (see `mzlab_feat::chem::cut::cut_json`; the same as `mzlab-cli mol cut`).
#[wasm_bindgen]
pub fn cut(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::cut::cut_json(request).map_err(js_err)
}

/// `mechanism/1` of a request `{"molfile", "arrows", "lone"}`: whether each curved arrow of a mechanism starts at a lone pair, a bond or a radical and ends at
/// an atom or a bond, and whether the drawn lone pairs fit (see `mzlab_feat::chem::mech::mech_json`; the same as `mzlab-cli mol mech`). Form only.
#[wasm_bindgen]
pub fn mech(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::mech::mech_json(request).map_err(js_err)
}

/// `tp-structures/1` of a request `{"smiles", "change"|"product", "ms2", "parent_ms2", "positive", "resolution"}`: the structures a product can have, each
/// with its probability, and what the two spectra allow to say (see `mzlab_feat::chem::tp_structures::structures_json`; the same as `mzlab-cli mol product`).
#[wasm_bindgen]
pub fn tp_structures(request: &str) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::tp_structures::structures_json(request).map_err(js_err)
}

/// `tp-hypotheses/1` of a `tp-hypotheses-input/1` that the link of the products told (`mzlab_feat::chem::tp_structures::sidecar`, as `flow run`); empty when
/// the parent has no usable structure.
#[wasm_bindgen]
pub fn tp_hypotheses(input: &str) -> std::result::Result<String, JsValue> {
    let made = mzlab_feat::chem::tp_structures::sidecar(input).map_err(js_err)?;
    Ok(made.unwrap_or_default())
}

/// `posiz/1` of a SMILES, a transformation («+O», «-CH2», «+O-2H», «+Cl-H», «+Br-H») and the MS2 of the product (`peaks_json` `[[mz,int],..]`): the classes of positions
/// the spectrum supports, excludes or cannot tell apart (see `mzlab_feat::chem::positions::positions_json`). `tol` in Da (`ppm` false) or ppm; `positive` is the polarity.
#[wasm_bindgen]
pub fn positions(
    smiles: &str,
    transform: &str,
    peaks_json: &str,
    tol: f64,
    ppm: bool,
    positive: bool,
) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::positions::positions_json(smiles, transform, peaks_json, tol, ppm, positive)
        .map_err(js_err)
}

/// `positions` with the `reatt/1` of the same parent (`reatt_json`, empty = none): the same `posiz/1` plus `prior`, the f(−) of every site as a «Prev.»
/// (see `mzlab_feat::chem::positions::positions_prior_json`). The values come in already computed, so this `.wasm` does not carry the engine of `mzlab-chem`.
#[wasm_bindgen]
pub fn positions_prior(
    smiles: &str,
    transform: &str,
    peaks_json: &str,
    tol: f64,
    ppm: bool,
    positive: bool,
    reatt_json: &str,
) -> std::result::Result<String, JsValue> {
    mzlab_feat::chem::positions::positions_prior_json(
        smiles, transform, peaks_json, tol, ppm, positive, reatt_json,
    )
    .map_err(js_err)
}
