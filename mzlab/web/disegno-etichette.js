// @ts-check
// Formula, mass and arrow change of the structures of the drawing, from the Rust engine (`labels` of the molkit .wasm, `label/1`; the app asks `feat/grafo`):
// isotopes ([13C], D), every element, charge, radical marks (unpaired electrons, odd electron count). The page sends the atoms as Ketcher holds them and which structures each arrow joins; the answers are kept by
// request, so the labels are drawn at once from a known answer and redrawn when a new one arrives (nothing is shown until then).
import { loadWasm } from "./disegno-frammenti.js";
import { openEnds, repeatUnit } from "./disegno-open-ends.js";

/** a Ketcher label that is an element symbol (not R#, A, Q, M, X, L, *, an atom list) */
export const isElement = (/** @type {string} */ l) => /^[A-Z][a-z]?$/.test(l) && !/^[AQMXLR]$/.test(l);

/** the radical mark of a label: one • per unpaired electron (•• for a carbene left by a cut), one • for an odd electron count without marks */
export const dots = (/** @type {{ unpaired?: number, odd?: boolean }} */ l) => l.unpaired ? "•".repeat(Math.min(l.unpaired, 3)) : l.odd ? "•" : "";

/** the atom as the engine reads it */
export const atomOf = (/** @type {any} */ a) => ({ el: a.label, iso: a.isotope || 0, h: a.implicitH || 0, q: a.charge || 0, r: a.radical || 0 });

/** some atoms of Ketcher's struct as the engine reads them: an open end (or an attachment point) is "*", so a piece of a chain gets no formula of a closed molecule */
export const atomsOf = (/** @type {any} */ st, /** @type {number[]} */ ids) => { const ends = openEnds(st); return ids.map(i => { const a = st.atoms.get(i); return ends.has(i) || a.attachmentPoints ? { ...atomOf(a), el: "*" } : atomOf(a); }); };

/** a whole piece for its label: the repeat unit of a chain with two open ends (`repeat`), or all the atoms */
export const pieceOf = (/** @type {any} */ st, /** @type {number[]} */ ids) => { const unit = repeatUnit(st, ids); return { repeat: !!unit, atoms: atomsOf(st, unit || ids) }; };

/** the label of a piece; a repeat unit is written (C2H4)n, and gets none when it is charged */
export const unitLabel = (/** @type {any} */ label, /** @type {boolean} */ repeat) => !repeat || label.error ? label : label.charge ? { ...label, error: "charge" } : { ...label, repeat, text: `(${label.text})n` };

/** @type {Map<string, any>} request text -> answer (null while it is asked) */
const cache = new Map();

/** the answer for a request when known; otherwise null, and `redraw` is called once it arrives */
export function labelsOf(/** @type {any} */ req, /** @type {() => void} */ redraw) {
  const key = JSON.stringify(req);
  if (cache.has(key)) return cache.get(key);
  cache.set(key, null);
  const old = cache.keys().next().value; if (cache.size > 64 && old !== undefined) cache.delete(old);
  loadWasm().then(m => m.labels(key)).then(t => { cache.set(key, JSON.parse(t)); redraw(); }).catch(() => cache.delete(key));
  return null;
}

/** the same, awaited (property card) */
export async function labelsNow(/** @type {any} */ req) {
  const key = JSON.stringify(req), known = cache.get(key);
  if (known) return known;
  try { const r = JSON.parse(await (await loadWasm()).labels(key)); cache.set(key, r); return r; } catch (_) { return null; }
}

/** pieces of a formula for a label: `[13C]` as a superscript mass number before the symbol, counts as subscripts */
export function formulaParts(/** @type {string} */ f) {
  const out = /** @type {[string, string][]} */ ([]);
  for (const x of f.matchAll(/(?:\[(\d+)([A-Z][a-z]?)\]|([A-Z][a-z]?))(\d*)/g)) {
    if (x[1]) out.push([x[1], "sup"]);
    out.push([x[2] || x[3], ""]);
    if (x[4]) out.push([x[4], "sub"]);
  }
  return out;
}
