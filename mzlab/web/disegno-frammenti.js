// @ts-strict
// @ts-noany
// «Fragments» of the drawing: right click on a bond gives the two pieces it would leave (formula, neutral mass, m/z of [F+H]+), and a table lists every cut
// of the molecule. The numbers come from the Rust graph (crates/mzlab-mol-wasm, `fragments`), fed with the V2000 molfile of the piece so that the atom
// order is the one of Ketcher (a SMILES from Indigo is renumbered). Hydrogens: each side takes one H per bond order, as in mzFinder's cleavages.

import { molkit } from "./draw-kit.js";

/** @typedef {{ atoms: number[], formula: string, mass: number, mz: number, odd?: boolean }} Side */
/** @typedef {{ a: number, b: number, order: number, kind: string, sides: Side[] }} Cut */

/** @type {Promise<any> | null} */
let app = null;

/** the app: the same functions as the .wasm, asked of the native engine (`feat/grafo`); an error is thrown as the text `{error_key, params}`, as the .wasm throws it */
function nativo() {
  const base = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
  const ask = async (/** @type {Record<string, any>} */ body) => {
    const r = await fetch(base + "rpc", { method: "POST", body: JSON.stringify({ op: "feat/grafo", ...body }) });
    const t = await r.text();
    if (r.status !== 200) throw t;
    return t;
  };
  return {
    fragments: (/** @type {string} */ molfile, /** @type {number} */ a, /** @type {number} */ b) => ask({ kind: "fragments", molfile, a, b }),
    partial: (/** @type {string} */ molfile, /** @type {string} */ delta) => ask({ kind: "partial", molfile, delta }),
    labels: (/** @type {string} */ request) => ask({ kind: "labels", request }),
    cut: (/** @type {string} */ request) => ask({ kind: "cut", request }),
    sel: (/** @type {string} */ request) => ask({ kind: "sel", request }),
    link: (/** @type {string} */ request) => ask({ kind: "link", request }),
    mech: (/** @type {string} */ request) => ask({ kind: "mech", request }),
  };
}

/** the structure functions of `molkit` (draw-kit.js), loaded on the first cut or label; in the app the native engine */
export function loadWasm() {
  if (/** @type {any} */ (window).MZLAB_DESKTOP) return (app = app || Promise.resolve(nativo()));
  return molkit();
}

/**
 * The cuts of a molfile: `a`/`b` = positions (0-based) of the bond's atoms in the file, or -1 for every cut outside the rings.
 * @returns {Promise<Cut[] | "ring" | null>} null when the engine cannot answer (offline, molfile refused)
 */
export async function cutsOf(/** @type {string} */ molfile, /** @type {number} */ a = -1, /** @type {number} */ b = -1) {
  try {
    const mod = await loadWasm();
    return JSON.parse(await mod.fragments(molfile, a, b)).cuts;
  } catch (e) {
    return typeof e === "string" && e.includes("error.grafo.ring") ? "ring" : null;
  }
}

/** the formula of a side, with • when it has an odd electron count (a radical drawn on it: its ion is an odd-electron one, M+•) */
const formulaOf = (/** @type {Side} */ s) => s.formula + (s.odd ? "•" : "");
/** one line for a side, numbers already formatted: «C2H6 · 30.05 · m/z 31.05» */
export const sideLine = (/** @type {Side} */ s, /** @type {(v: number) => string} */ num, /** @type {(k: string, p?: any) => string} */ t) =>
  t("draw.frag.side", { formula: formulaOf(s), mass: num(s.mass), mz: num(s.mz) });

/** options of `TDATI.table` for every cut: the bond by element and number, the two pieces with formula, mass and m/z */
export function cutsTable(/** @type {Cut[]} */ cuts, /** @type {string[]} */ labels, /** @type {(v: number) => string} */ num, /** @type {(k: string, p?: any) => string} */ t) {
  const name = (/** @type {number} */ i) => `${labels[i]}${i + 1}`;
  return {
    title: t("draw.frag.title"), rowHeader: true,
    head: [t("draw.frag.col.bond"), t("draw.frag.col.formula", { n: 1 }), t("draw.frag.col.mz", { n: 1 }), t("draw.frag.col.formula", { n: 2 }), t("draw.frag.col.mz", { n: 2 })],
    rows: cuts.map(c => [`${name(c.a)}–${name(c.b)}`, `${formulaOf(c.sides[0])} (${num(c.sides[0].mass)})`, num(c.sides[0].mz), `${formulaOf(c.sides[1])} (${num(c.sides[1].mass)})`, num(c.sides[1].mz)]),
    note: t("draw.frag.note"),
  };
}

/** @typedef {{ pieces: () => { ids: number[] }[], pieceMolfile: (ids: number[]) => string | null, num: (v: number) => string, t: (k: string, p?: any) => string, copy: (s: string) => void, table: (o: any) => void }} Helpers */
/** @typedef {{ text: string, title?: string, run?: () => void }} Item */

/**
 * Rows for the context menu at the event `ev` of the editor frame: the two pieces of the bond under the pointer (read-only rows, a click copies the line) and
 * «All cuts…» for the molecule under it. Empty when the pointer is on nothing, or on a piece without a plain structure (R groups, abbreviations).
 * @returns {Promise<Item[]>}
 */
export async function fragmentItems(/** @type {any} */ K, /** @type {MouseEvent} */ ev, /** @type {Helpers} */ h) {
  const hit = K.editor.findItem(ev, ["bonds", "atoms"]); if (!hit) return [];
  const st = K.editor.struct(), b = hit.map === "bonds" ? st.bonds.get(hit.id) : null, atom = b ? b.begin : hit.id;
  const piece = h.pieces().find(p => p.ids.includes(atom)), mf = piece && h.pieceMolfile(piece.ids); if (!piece || !mf) return [];
  /** @type {Item[]} */ const items = [];
  let live = true;                                                  // false when the engine (.wasm) cannot answer: «All cuts…» would do nothing
  if (b) {
    const r = await cutsOf(mf, piece.ids.indexOf(b.begin), piece.ids.indexOf(b.end));
    if (r === "ring") items.push({ text: h.t("draw.frag.ring") });
    else if (r && r[0]) r[0].sides.forEach(s => { const line = sideLine(s, h.num, h.t); items.push({ text: line, title: h.t("draw.frag.side.title"), run: () => h.copy(line) }); });
    else { items.push({ text: h.t("draw.frag.off") }); live = false; }
  } else live = await loadWasm().then(() => true, () => false);
  if (live) items.push({ text: h.t("draw.frag.all"), title: h.t("draw.frag.all.title"), run: async () => {
    const cuts = await cutsOf(mf);
    if (Array.isArray(cuts)) h.table(cutsTable(cuts, piece.ids.map(i => st.atoms.get(i).label), h.num, h.t));
  } });
  return items;
}
