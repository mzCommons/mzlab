//! `annot.hazard` in the browser: the export of the `attributio-all` .wasm that runs the function `flow run` runs.

use wasm_bindgen::prelude::*;

use crate::js_err;

/// `annot.hazard` (`tiers`) in the browser: the `annot/1` text with the aquatic hazard record that `flow run` writes (`mzlab_feat::flow_hazard::hazard_text`);
/// `names_json` is a JSON list of the snapshot file names and `snapshots` their bytes joined as `u64 length (little-endian) + bytes` per file.
#[wasm_bindgen]
pub fn flow_hazard(
    params_json: &str,
    annot: &[u8],
    names_json: &str,
    snapshots: &[u8],
) -> Result<String, JsValue> {
    let p = mzlab_feat::flow_hazard::Params::from_json(params_json).map_err(js_err)?;
    let files = mzlab_feat::flow_screen_suspects::unpack(names_json, snapshots).map_err(js_err)?;
    let named: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (n.as_str(), *b)).collect();
    mzlab_feat::flow_hazard::hazard_text(&p, annot, &named).map_err(js_err)
}
