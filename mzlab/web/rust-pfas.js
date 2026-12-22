// @ts-strict
// PFAS evidence in the worker of the engine (rust-worker.js, op "pfas"): the .wasm `formula` of wasm-feat/manifest.json (flow_pfas_*) is fetched on the first request and reads the
// MS2 scans from the `.mzidx` of each file in OPFS itself; the text is the `pfas/1` the CLI prints (mzlab-cli table pfas), with no arithmetic here.

import { load } from "./rust-msngrafo.js";
import * as ARCH from "./archivio.js";

/**
 * @param {{params: string, table: Uint8Array, slots: number[], budgetMb?: number}} m  `table` = the CSV `id,mz,rt` and one area of the features
 * @param {{nameOf: (slot: number) => string | undefined, readerFor: (blob: Blob, held?: string[]) => any}} env
 */
export async function pfas(m, { nameOf, readerFor }) {
  const mod = await load("formula"), feats = mod.flow_pfas_features(m.params, m.table), rows = [];
  for (const slot of m.slots) {
    const name = nameOf(slot), blob = name ? await ARCH.get("idx", name + ".mzidx") : null;
    if (!blob) continue;
    const rd = readerFor(blob, ["idx", name + ".mzidx"]);
    // the feature modules ask `read(file number, offset, length)`, the reader of the engine takes `(offset, length)`
    rows.push(mod.flow_pfas_ms2(m.params, m.table, slot + ".mzidx", (/** @type {number} */ _k, /** @type {number} */ at, /** @type {number} */ n) => rd(at, n), blob.size, m.budgetMb || 0));
  }
  return mod.flow_pfas_join(m.params, m.table, feats, rows.join("\n"), rows.length);
}
