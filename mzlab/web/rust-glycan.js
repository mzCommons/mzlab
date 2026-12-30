// @ts-strict
// The glycan compositions of an ion (`glycan/1`, route `api/glycan`) in the worker of the engine (rust-worker.js, op "lr_glycan"): the .wasm of the key `glycan`
// of wasm-feat/manifest.json (crates/mzlab-spectrum-wasm) is fetched on the first request. Same bytes as the app (`mzlab_core::glycan::route`) and
// `mzlab-cli ion glycan`. Contract: docs/agenti/glycan.md.

import { load } from "./rust-msngrafo.js";

/** The request object as JSON text → the `glycan/1` document; a failure is thrown as the JSON string `{error_key, params}` of the module.
 * @param {string} body */
export async function glycan(body) {
  let m;
  // A module that cannot be fetched is an answer of this request, not a fault that restarts the engine.
  try { m = await load("glycan"); } catch { throw JSON.stringify({ error_key: "err.glycan.load", params: {} }); }
  return m.glycan(body);
}
