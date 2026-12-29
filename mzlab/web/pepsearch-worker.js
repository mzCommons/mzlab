// @ts-check
// @ts-strict
// Worker of one peptide search (docs/agenti/peptide-search.md) or of one protein study (docs/agenti/proteins.md): the .wasm `pepsearch` or `proteins` of wasm-feat/manifest.json over
// the .mzidx of the runs and a FASTA file. Started and ended by rust-pepsearch.js, so that minutes of work neither stop the page nor keep their memory.
// In: { index, fasta, query }, or { runs, fasta, query }. Out: { done, all } while it runs, then { text }, with { files } for a study, or { error }.
import { featModule } from "./feat-manifesto.js";

/** @typedef {{ index?: Blob, runs?: { name: string, index: Blob }[], fasta: File, query: string }} PepSearchJob */

/** what went wrong as the JSON string of the engine @param {unknown} e */
function said(e) {
  const text = typeof e === "string" ? e : String(e && /** @type {any} */ (e).message || e);
  if (text.startsWith("{")) return text;
  // a trap of the module: the browser had no more memory to give
  if (e instanceof WebAssembly.RuntimeError || e instanceof RangeError) return '{"error_key":"error.memoryBudget","params":{}}';
  return '{"error_key":"error.featFailed","params":{}}';
}

onmessage = async (/** @type {MessageEvent<PepSearchJob>} */ ev) => {
  const { index, runs, fasta, query } = ev.data;
  try {
    const mod = await featModule(new URL("./wasm-feat/", import.meta.url), runs ? "proteins" : "pepsearch");
    const file = new FileReaderSync();
    /** @param {Blob} b @returns {(offset: number, length: number) => Uint8Array} */
    const reader = b => (offset, length) => new Uint8Array(file.readAsArrayBuffer(b.slice(offset, offset + length)));
    const proteins = new Uint8Array(await fasta.arrayBuffer());
    if (index) postMessage({ text: mod.peptide_search(index.size, reader(index), query, fasta.name, proteins, (/** @type {number} */ done, /** @type {number} */ all) => postMessage({ done, all })) });
    if (!runs) return;
    const study = new mod.ProteinStudy(query, fasta.name, proteins);
    runs.forEach((r, run) => {
      postMessage({ done: 0, all: 0, run, runs: runs.length });
      study.add(r.name, r.index.size, reader(r.index), (/** @type {number} */ done, /** @type {number} */ all) => postMessage({ done, all, run, runs: runs.length }));
    });
    const found = study.finish();
    /** an export, gathered in pieces @param {"mzid" | "mztab"} name */
    const whole = name => { const parts = /** @type {any[]} */ ([]); found[name]((/** @type {Uint8Array} */ b) => parts.push(new Blob([/** @type {any} */ (b)]))); return new Blob(parts); };
    postMessage({ text: found.json(), files: { mzid: whole("mzid"), mztab: whole("mztab") } });
  } catch (e) { postMessage({ error: said(e) }); }
};
