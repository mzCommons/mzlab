// @ts-strict
// The fragmentation graph of an MSn infusion in the worker of the engine (rust-worker.js, op "msngrafo"): the .wasm `msngrafo` of
// wasm-feat/manifest.json (crates/mzlab-msngrafo-wasm) is fetched on the first request, checked against its SHA-256, and reads the .mzidx of
// OPFS and the mzML of the file through `readerFor`. The engine itself is not touched. docs/agenti/msn-graph.md.

import { featManifest } from "./feat-manifesto.js";

/** @type {Record<string, Promise<any>>} */ const loading = {};

/** the module `key` of wasm-feat/manifest.json, fetched on first use and checked against its SHA-256 @param {string} key */
export function load(key) {
  if (!loading[key]) loading[key] = (async () => {
    const base = new URL("./wasm-feat/", import.meta.url);
    const man = (await featManifest(base))[key];
    if (!man) throw JSON.stringify({ error_key: "err.route.unavailable", params: {} });
    const bytes = await (await fetch(new URL(man.wasm, base))).arrayBuffer();
    const hex = [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))].map(x => x.toString(16).padStart(2, "0")).join("");
    if (hex !== man.sha256) throw JSON.stringify({ error_key: "error.featWasmHash", params: {} });
    const m = await import(new URL(man.js, base).href);
    await m.default({ module_or_path: bytes });
    return m;
  })().catch(e => { delete loading[key]; throw e; });
  return loading[key];
}

/**
 * The query with the expectations of the structure rules (`attese`) when it asks for the rules with a SMILES: the .wasm `msnregole` computes them,
 * so `msngrafo` does not carry the chemistry. A SMILES that does not parse is left to the graph, which reports it.
 * @param {string} query
 */
async function conAttese(query) {
  const q = new URLSearchParams(query);
  if (q.get("rules") !== "1" || !q.get("smiles") || q.get("expected")) return query;
  try { q.set("expected", (await load("msnregole")).expectations(q.get("smiles"))); } catch { return query; }
  return q.toString();
}

/** the .mzidx of a file, where the index builder put it in OPFS @param {string} name */
async function indexOf(name) {
  const root = await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab");
  return (await (await root.getDirectoryHandle("idx")).getFileHandle(name + ".mzidx")).getFile();
}

/**
 * The `msn-graph/1` of the file `name` (a JSON string); a failure is thrown as the JSON string `{error_key, params}` of the module.
 * @param {string} name @param {Blob} blob the mzML @param {string} query the query string of the request @param {boolean} asExport the spectra as text
 * @param {(blob: Blob) => (offset: number, length: number) => Uint8Array} readerFor
 * @param {File} [idxFile] the index to read instead of the one of `name` (the derived mzML of a sample of a maker's file, rust-msngrafo-nativo.js)
 */
export async function msnGrafo(name, blob, query, readerFor, asExport = false, idxFile = undefined) {
  const [m, idx] = await Promise.all([load("msngrafo"), idxFile || indexOf(name)]);
  const f = asExport ? m.msn_graph_export : m.msn_graph;
  return f(readerFor(idx), idx.size, readerFor(blob), name, await conAttese(query));
}

/**
 * The text of an `msn-graph/1` or `/2` with the key `vista` added (a graph that has it comes back as it is); a failure is thrown as the JSON string `{error_key, params}`.
 * @param {string} json
 */
export async function msnCompleta(json) {
  if (/** @type {any} */ (globalThis).MZLAB_DESKTOP) {                // the app has no wasm-feat/: the same completion, native (rpc_peaks.rs)
    const r = await fetch((/Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/") + "rpc", { method: "POST", body: JSON.stringify({ op: "msncomplete", json }) });
    if (!r.ok) throw await r.text();
    return r.text();
  }
  return (await load("msngrafo")).complete(json);
}

/**
 * The `frag-atoms/1` of a request (a JSON string): which atoms of a structure explain each peak; a failure is thrown as the JSON string `{error_key, params}`.
 * @param {string} request
 */
export async function fragAtoms(request) {
  if (/** @type {any} */ (globalThis).MZLAB_DESKTOP) {                // the app: the same function, native (rpc_peaks.rs)
    const r = await fetch((/Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/") + "rpc", { method: "POST", body: JSON.stringify({ op: "fragatoms", request }) });
    if (!r.ok) throw await r.text();
    return r.text();
  }
  return (await load("msngrafo")).frag_atoms(request);
}

/**
 * The library text with the entry of `molecule` and the graph of the query added: the JSON string `{library, duplicate}` of the module.
 * @param {string} name @param {Blob} blob the mzML @param {string} query the parameters of the graph as a query string
 * @param {string} library the library file of the user ("" = none) @param {string} molecule
 * @param {(blob: Blob) => (offset: number, length: number) => Uint8Array} readerFor
 * @param {File} [idxFile] the index to read instead of the one of `name` (the derived mzML of a sample of a maker's file, rust-msngrafo-nativo.js)
 */
export async function msnLibAggiungi(name, blob, query, library, molecule, readerFor, idxFile = undefined) {
  const [m, idx] = await Promise.all([load("msngrafo"), idxFile || indexOf(name)]);
  return m.msnlib_add(readerFor(idx), idx.size, readerFor(blob), name, await conAttese(query), library, molecule);
}

/**
 * The candidates of the library text for the graph of the query (`msn-search/1`, a JSON string); the query carries the parameters of the graph and the options of the search.
 * @param {string} name @param {Blob} blob the mzML @param {string} query @param {string} library the library file of the user
 * @param {(blob: Blob) => (offset: number, length: number) => Uint8Array} readerFor
 * @param {File} [idxFile] the index to read instead of the one of `name` (the derived mzML of a sample of a maker's file, rust-msngrafo-nativo.js)
 */
export async function msnLibCerca(name, blob, query, library, readerFor, idxFile = undefined) {
  const [m, idx] = await Promise.all([load("msngrafo"), idxFile || indexOf(name)]);
  return m.msnlib_search(readerFor(idx), idx.size, readerFor(blob), name, await conAttese(query), library);
}
