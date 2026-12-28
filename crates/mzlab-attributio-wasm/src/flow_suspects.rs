//! `screen.suspects` in the browser: the export of the `attributio-all` .wasm that runs the function `flow run` runs, beside `annot.regulatory`.

use mzlab_core::json::{self, Value};
use wasm_bindgen::prelude::*;

use crate::js_err;

/// `screen.suspects` in the browser: the `screen/1` text `flow run` writes (`mzlab_feat::flow_screen_suspects::screen_text`). `params_json` is the parameters of the step merged with its
/// defaults, `table` the alignment `.mzfeat`, `names_json` the names of the suspect files (a JSON list) and `lists` their bytes joined as `u64 length (little-endian) + bytes` per file,
/// `names_json` may also be `{"suspects":[...],"imported":[...]}`: `lists` then holds the suspect files followed by the imported lists (`.mzsus`), `mgf` the spectra (empty: none) and `formulas` a `formulas/1` text (empty: none), `samples` a `samples/1` (empty: no `presence` in the hits).
/// Errors are JSON `{"error_key","params"}` texts.
#[wasm_bindgen]
pub fn flow_screen_suspects(
    params_json: &str,
    table: &[u8],
    names_json: &str,
    lists: &[u8],
    mgf: &[u8],
    formulas: &[u8],
    samples: &[u8],
) -> Result<String, JsValue> {
    fn opt(b: &[u8]) -> Option<&[u8]> {
        (!b.is_empty()).then_some(b)
    }
    let params = match json::parse(params_json.as_bytes()).map_err(js_err)? {
        Value::Obj(o) => o,
        _ => Vec::new(),
    };
    let (named, imp) =
        mzlab_feat::flow_screen_suspects::unpack_split(names_json, lists).map_err(js_err)?;
    fn view<'a>(v: &'a [(String, &'a [u8])]) -> Vec<(&'a str, &'a [u8])> {
        v.iter().map(|(n, b)| (n.as_str(), *b)).collect()
    }
    let formulas: Vec<&[u8]> = opt(formulas).into_iter().collect();
    mzlab_feat::flow_screen_suspects::screen_text_in(
        &mzlab_feat::flow_screen_suspects::Params::from_params(&params),
        table,
        (&view(&named), &view(&imp)),
        opt(mgf),
        &formulas,
        opt(samples),
    )
    .map_err(js_err)
}
