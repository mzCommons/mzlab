// @ts-strict
// A Thermo sequence file (`sequence/1`, `mzlab-cli file sequence`) in the worker of the engine (rust-worker.js, op "sequence"): the .wasm `search` of wasm-feat/manifest.json
// (crates/mzlab-search-wasm) is fetched on the first request. Same bytes as the app (`mzlab_core::sequence`, op `sequence`). A failure is thrown as the JSON string `{error_key, params}`.

import { load } from "./rust-msngrafo.js";

/** The `sequence/1` document of a `.sld` the page holds; with `run`, where that run sits in it (`run_order/1`).
 * @param {{name: string, data: string, run?: {name: string, injection_uL?: number, method_file?: string} | null}} m  the file name and its bytes in base64 */
export async function sequenceDoc(m) {
  const bin = atob(m.data), bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  const engine = await load("search"), r = m.run;
  return r ? engine.sequence_run(bytes, m.name, r.name, r.injection_uL ?? undefined, r.method_file ?? undefined) : engine.sequence(bytes, m.name);
}
