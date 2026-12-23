// @ts-strict
// `api/mobility` in the worker of the engine (rust-worker.js, op "mobility"): the .wasm `mobility` of wasm-feat/manifest.json
// (crates/mzlab-mobility-wasm) is fetched on the first request and reads the .mzidx of the file from OPFS and its scans from the mzML.
// The engine's .wasm has no room for it (docs/agenti/mobility-map.md).

import { load } from "./rust-msngrafo.js";
import * as ARCH from "./archivio.js";

/**
 * The answer of `mobility_map::route` ("" = the file has no index yet); a failure is thrown as the JSON string `{error_key, params}` of the module.
 * @param {{slot: number, blob: Blob, query?: string}} m
 * @param {{nameOf: (slot: number) => string | undefined, polOf: (slot: number) => number, readerFor: (blob: Blob, held?: string[]) => any}} env
 */
export async function mobility(m, { nameOf, polOf, readerFor }) {
  const name = nameOf(m.slot);
  const [mod, idx] = await Promise.all([load("mobility"), name ? ARCH.get("idx", name + ".mzidx") : null]);
  if (!idx) return "";
  return mod.mobility(idx.size, readerFor(idx, ["idx", name + ".mzidx"]), polOf(m.slot), readerFor(m.blob), m.query || "");
}
