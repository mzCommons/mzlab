// @ts-strict
// `api/mobility` in the worker of the engine (rust-worker.js, op "mobility"): the .wasm `mobility` of wasm-feat/manifest.json
// (crates/mzlab-mobility-wasm) is fetched on the first request and reads the .mzidx of the file from OPFS and its scans from the mzML.
// A sample read in place (mzPeak, mzMLb: no mzML on OPFS) is written once as mzML, as for the MSn graph (rust-msngrafo-nativo.js).
// The engine's .wasm has no room for it (docs/agenti/mobility-map.md).

import { load } from "./rust-msngrafo.js";
import * as ARCH from "./archivio.js";

/**
 * The answer of `mobility_map::route` ("" = the file has no index yet); a failure is thrown as the JSON string `{error_key, params}` of the module.
 * @param {{slot: number, blob: Blob, query?: string}} m
 * @param {{nameOf: (slot: number) => string | undefined, polOf: (slot: number) => number, readerFor: (blob: Blob, held?: string[]) => any,
 *   derivata: (name: string, tell: (p: any) => void) => Promise<{idx: File, mzml: Blob} | null>}} env
 */
export async function mobility(m, { nameOf, polOf, readerFor, derivata }) {
  const name = nameOf(m.slot);
  if (!name) return "";
  const [mod, own] = await Promise.all([load("mobility"), derivata(name, () => {})]);
  const idx = own ? own.idx : await ARCH.get("idx", name + ".mzidx");
  if (!idx) return "";
  return mod.mobility(idx.size, own ? readerFor(idx) : readerFor(idx, ["idx", name + ".mzidx"]), polOf(m.slot), readerFor(own ? own.mzml : m.blob), m.query || "");
}
