// @ts-strict
// A Thermo sequence file (`sequence/1`, `mzlab-cli file sequence`) in the worker of the engine (rust-worker.js, op "sequence"): the .wasm `search` of wasm-feat/manifest.json
// (crates/mzlab-search-wasm) is fetched on the first request. Same bytes as the app (`mzlab_core::sequence`, op `sequence`). A failure is thrown as the JSON string `{error_key, params}`.

import { load } from "./rust-msngrafo.js";

/** The `sequence/1` document of a `.sld` the page holds.
 * @param {{name: string, data: string}} m  the file name and its bytes in base64 */
export async function sequenceDoc(m) {
  const bin = atob(m.data), bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return (await load("search")).sequence(bytes, m.name);
}
