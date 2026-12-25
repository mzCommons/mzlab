// @ts-strict
// The formulas of MS2 peaks (`ms2-annot/1`, route `api/ms2annot`) in the worker of the engine (rust-worker.js, op "lr_ms2annot"): the .wasm of the key `ms2annot` of
// wasm-feat/manifest.json (crates/mzlab-spectrum-wasm) is fetched on the first request. Same bytes as the app (`mzlab_core::composition::annot_route::route`) and
// `mzlab-cli ms2 annotate`. Contract: docs/agenti/ms2-annotate.md.

import { load } from "./rust-msngrafo.js";

/** The request object as JSON text → the `ms2-annot/1` document; a failure is thrown as the JSON string `{error_key, params}` of the module.
 * @param {string} body */
export async function ms2Annotate(body) {
  let m;
  // A module that cannot be fetched is an answer of this request, not a fault that restarts the engine.
  try { m = await load("ms2annot"); } catch { throw JSON.stringify({ error_key: "err.ms2annot.load", params: {} }); }
  return m.ms2_annotate(body);
}
