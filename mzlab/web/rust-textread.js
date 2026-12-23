// @ts-strict
// The reader of typed text (`read/1`, route `api/read`) in the worker of the engine (rust-worker.js, op "lr_read"): the .wasm `search` of wasm-feat/manifest.json
// (crates/mzlab-search-wasm) is fetched on the first request. Same bytes as the app (`mzlab_core::textread::route`) and `mzlab-cli ion read`.

import { load } from "./rust-msngrafo.js";

/** `{"text", "hr"?, "pol"?, "want"?, "ans"?}` → the `read/1` document: every valid reading of the text, ranked.
 * @param {string} body */
export async function readText(body) {
  return (await load("search")).read(body);
}
