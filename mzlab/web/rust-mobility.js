// @ts-strict
// `api/mobility` in the worker of the engine (rust-worker.js, op "mobility"): the .wasm of the key `mobility` of wasm-feat/manifest.json
// (crates/mzlab-raw-wasm) is fetched on the first request and reads the .mzidx of the file from OPFS and its scans from the mzML.
// The scans of a sample read in place (a timsTOF, Agilent or Waters folder, `.uimf`, `.mbi`, mzPeak, mzMLb) come from its readers module, one at a time: no mzML is written.
// The engine's .wasm has no room for it (docs/agenti/mobility-map.md).

import { load } from "./rust-msngrafo.js";
import * as ARCH from "./archivio.js";

/**
 * The answer of `mobility_map::route` ("" = the file has no index yet); a failure is thrown as the JSON string `{error_key, params}` of the module.
 * @param {{slot: number, blob: Blob, query?: string}} m
 * @param {{nameOf: (slot: number) => string | undefined, polOf: (slot: number) => number, readerFor: (blob: Blob, held?: string[]) => any,
 *   framesOf: (name: string) => Promise<((k: number) => Uint8Array) | null>}} env
 */
export async function mobility(m, { nameOf, polOf, readerFor, framesOf }) {
  const name = nameOf(m.slot);
  if (!name) return "";
  const [mod, frame, idx] = await Promise.all([load("mobility"), framesOf(name), ARCH.get("idx", name + ".mzidx")]);
  if (!idx) return "";
  let why = null;                          // what the readers module says of a scan it cannot give: the reason the user reads
  const scans = frame ? (/** @type {number} */ k) => { try { return frame(k); } catch (e) { why = e; throw e; } } : readerFor(m.blob);
  try { return mod.mobility(idx.size, readerFor(idx, ["idx", name + ".mzidx"]), polOf(m.slot), scans, !!frame, m.query || ""); } catch (e) { throw why || e; }
}
