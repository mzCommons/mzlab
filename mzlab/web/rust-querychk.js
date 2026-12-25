// @ts-strict
// The checks of a library query (`querychecks/1`, route `api/querychk`) in the worker of the engine (rust-worker.js, op "lr_querychk"): the .wasm of the key `querychk` of
// wasm-feat/manifest.json (crates/mzlab-spectrum-wasm) is fetched on the first request. Same bytes as the app (`mzlab_feat::interp::querychk_route::route`) and
// `mzlab-cli ms2 checks`. Contract: docs/agenti/query-checks.md.

import { load } from "./rust-msngrafo.js";

/** The request object as JSON text → the `querychecks/1` document; a failure is thrown as the JSON string `{error_key, params}` of the module.
 * @param {string} body */
export async function queryChecks(body) {
  let m;
  // A module that cannot be fetched is an answer of this request, not a fault that restarts the engine.
  try { m = await load("querychk"); } catch { throw JSON.stringify({ error_key: "err.querychk.load", params: {} }); }
  return m.query_checks(body);
}
