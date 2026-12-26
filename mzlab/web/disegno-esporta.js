// @ts-check
// MOL / SDF export of Draw: the molfile of the canvas goes to the Rust writer (`sdf` of the molkit .wasm, `sdf/1`; the app asks `feat/grafo`,
// kind "sdf"; `mzlab-cli mol export` gives the same bytes). A .mol keeps the whole canvas in one record; an .sdf has one record per structure
// with formula, exact mass, the m/z of the chosen ion and the mol2: identifier (MZLAB_DELTA in its place for a structure with a bracket delta). This file builds the request and saves the returned text.
import { molfileOf } from "./disegno-molfile.js";
import { loadWasm, message } from "./disegno-verifica.js";
import { multiMolfile, partials } from "./disegno-parziali.js";
import { variablesOf } from "./disegno-variabile.js";

const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);

/** `sdf/1` text of a request: the native engine in the app, the molkit .wasm on the site */
async function ask(/** @type {string} */ request) {
  if (/** @type {any} */ (window).MZLAB_DESKTOP) {
    const base = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
    const r = await fetch(base + "rpc", { method: "POST", body: JSON.stringify({ op: "feat/grafo", kind: "sdf", request }) });
    const x = await r.text();
    if (r.status !== 200) throw x;
    return x;
  }
  return (await loadWasm()).sdf(request);
}

/**
 * The text of the .mol or .sdf file of the whole canvas; an engine error comes back as an Error with its translated message.
 * @param {any} K Ketcher @param {"mol" | "sdf"} format @param {string} ion "none" or an adduct of the engine table (the options of #ex-ion) @param {string} name the title line of the records
 */
export async function exportText(K, format, ion, name) {
  const st = K.editor.struct(), all = [...st.atoms.keys()], ms = variablesOf(K);
  const deltas = partials(K).filter(p => p.delta).map(p => [all.indexOf(p.atoms[0]) + 1, p.delta]);   // the brackets: the numbers of the .sdf are those of structure plus delta
  if (format === "mol" && [...st.bonds.values()].some((/** @type {any} */ b) => b.type > 4)) return K.getMolfile("v3000");   // a dative, hydrogen or query bond: outside mol/1, Ketcher writes its number
  const mf = ms.length ? multiMolfile(K, all, ms) : molfileOf(st, all, undefined, () => true);   // a variable bond travels as V3000 ENDPTS
  try { return await ask(JSON.stringify({ molfile: mf, format, ion, name, deltas })); }
  catch (e) { throw new Error(message(e)); }
}

/**
 * Saves the .mol or .sdf of the whole canvas under `file` (its stem is the title line of the records).
 * @param {any} K Ketcher @param {"mol" | "sdf"} format @param {string} ion @param {string} file @param {(b: Blob, name: string) => void} saveBlob
 */
export async function save(K, format, ion, file, saveBlob) {
  const text = await exportText(K, format, ion, file.replace(/\.[a-z]+$/, ""));
  saveBlob(new Blob([text], { type: "chemical/x-mdl-" + (format === "mol" ? "molfile" : "sdfile") }), file);
  if (/** @type {any} */ (window).toast) /** @type {any} */ (window).toast(I18N.t(format === "mol" && partials(K).some(p => p.delta) ? "draw.export.molNoDelta" : "draw.export.saved"));
}
