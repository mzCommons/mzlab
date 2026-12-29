// @ts-check
// @ts-strict
// Worker of one peptide search (docs/agenti/peptide-search.md): the .wasm `pepsearch` of wasm-feat/manifest.json over the .mzidx of a run and a FASTA file. Started and ended by
// rust-pepsearch.js, so that a search of minutes neither stops the page nor keeps its memory. In: { index, fasta, query }. Out: { done, all } while it runs, then { text } or { error }.
import { featModule } from "./feat-manifesto.js";

/** @typedef {{ index: Blob, fasta: File, query: string }} PepSearchJob */

/** what went wrong as the JSON string of the engine @param {unknown} e */
function said(e) {
  const text = typeof e === "string" ? e : String(e && /** @type {any} */ (e).message || e);
  if (text.startsWith("{")) return text;
  // a trap of the module: the browser had no more memory to give
  if (e instanceof WebAssembly.RuntimeError || e instanceof RangeError) return '{"error_key":"error.memoryBudget","params":{}}';
  return '{"error_key":"error.featFailed","params":{}}';
}

onmessage = async (/** @type {MessageEvent<PepSearchJob>} */ ev) => {
  const { index, fasta, query } = ev.data;
  try {
    const mod = await featModule(new URL("./wasm-feat/", import.meta.url), "pepsearch");
    const file = new FileReaderSync();
    const read = (/** @type {number} */ offset, /** @type {number} */ length) => new Uint8Array(file.readAsArrayBuffer(index.slice(offset, offset + length)));
    const proteins = new Uint8Array(await fasta.arrayBuffer());
    postMessage({ text: mod.peptide_search(index.size, read, query, fasta.name, proteins, (/** @type {number} */ done, /** @type {number} */ all) => postMessage({ done, all })) });
  } catch (e) { postMessage({ error: said(e) }); }
};
