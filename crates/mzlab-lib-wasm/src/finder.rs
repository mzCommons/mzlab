//! `Finder`: the `.wasm` side of `lib-find/1` (`mzlab_lib::find`). The site's worker adds the installed libraries and asks once or more.
use crate::{js_err, Lib};
use wasm_bindgen::prelude::*;

/// `lib-find/1` (`mzlab_lib::find`, also `mzlab-cli lib find` and the app's `libfind` op): a name, formula, InChIKey or m/z looked up in several libraries.
/// Add the libraries (an `.mzlib` through its `Lib`, read in pieces; a text library as bytes), then call `find` as often as needed. Errors as `{"error_key", "params"}`.
#[wasm_bindgen]
#[derive(Default)]
pub struct Finder {
    cats: Vec<mzlab_lib::find::Catalog>,
}

#[wasm_bindgen]
impl Finder {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Finder {
        Finder::default()
    }

    #[wasm_bindgen(js_name = addLib)]
    pub fn add_lib(&mut self, name: &str, lib: &Lib) -> std::result::Result<(), JsValue> {
        let c = mzlab_lib::find::Catalog::from_lib(name, &lib.inner).map_err(js_err)?;
        self.cats.push(c);
        Ok(())
    }

    #[wasm_bindgen(js_name = addText)]
    pub fn add_text(&mut self, name: &str, bytes: &[u8]) -> std::result::Result<(), JsValue> {
        let c = mzlab_lib::find::Catalog::from_named((name, bytes))
            .map_err(|e| JsValue::from_str(&mzlab_lib::flowmatch::error_json(&e)))?;
        self.cats.push(c);
        Ok(())
    }

    pub fn find(&self, request_json: &str) -> std::result::Result<String, JsValue> {
        mzlab_lib::find::find_request(request_json, &self.cats).map_err(|e| JsValue::from_str(&e))
    }

    /// `lib-manifest/1` of the added libraries; `against` is the document of another machine (empty: no comparison).
    pub fn manifest(&self, against: &str) -> std::result::Result<String, JsValue> {
        mzlab_lib::manifest::manifest_json(&self.cats, against).map_err(|e| JsValue::from_str(&e))
    }
}

/// The installed libraries a Flow match searches in an ion mode (`mzlab_lib::flowmatch::installed::choose_json`, the rule `mzlab-cli lib manifest --pol` applies): `offers` is a
/// JSON array of `{id, name, version, sha256, tech, pos, neg}`, `mode` is `pos` or `neg`; the answer is `installed-libs/1`. The error is the JSON `{"error_key", "params"}` text.
#[wasm_bindgen]
pub fn flow_installed_choose(offers: &str, mode: &str) -> std::result::Result<String, JsValue> {
    mzlab_lib::flowmatch::installed::choose_json(offers, mode).map_err(|e| JsValue::from_str(&e))
}

#[wasm_bindgen]
impl Lib {
    /// What the library states of itself (`LibInfo` as JSON: `tech`, `pol`, `version`): the Flow chooses the installed libraries by it, as `mzlab-cli lib manifest --pol` does.
    pub fn info(&self) -> String {
        String::from_utf8(self.inner.info().to_json()).unwrap_or_default()
    }
}
