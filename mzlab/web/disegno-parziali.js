// @ts-strict
// @ts-noany
// Partial structures of the drawing: a set of atoms inside brackets with a delta «+O -H2» (a change whose position is unknown: a hydroxylation somewhere on
// the ring). Stored in the drawing as a data S-group of Ketcher on the atoms (fieldName «MZLAB», fieldData = the delta, context «Fragment»), so it is saved in
// the .ket and travels with the molfile. Brackets and text are drawn by parentesi.js over the canvas; formula, mass and m/z with the delta come from the Rust
// graph (`partial`, parz/1). A multicentre attachment (a substituent on «any of these ring atoms») is a second data S-group, «MZLAB_ENDPTS», on the candidate
// atoms and the substituent atom; it is exported as a V3000 molfile with ENDPTS written here (Ketcher has no bond with a variable position).
// The export for mzFinder is {smiles, delta, level: 3} (level 3 of Schymanski: a generic class with many plausible isomers, never one structure), plus positionUnknown and the V3000.
import { drawBrackets, drawMulticenter, bracketBox, SHAPES } from "./parentesi.js";
import { loadWasm } from "./disegno-frammenti.js";
import { look } from "./disegno-variabile.js";

export const KEY = "MZLAB", KEY_M = "MZLAB_ENDPTS", ANY = "ANY";

/** Ketcher's SMILES without the CXSMILES extension «|SgD:…|», that the SMILES reader of the engine refuses */
export const plainSmiles = (/** @type {unknown} */ s) => String(s || "").replace(/\s+\|[^|]*\|\s*$/, "").trim();

/** Ketcher's SMILES for a person to copy: the CXSMILES block stays when it holds only `c:`/`t:` entries, the cis/trans of double bonds in rings of eight atoms or more, which plain SMILES of Indigo cannot write and RDKit reads back. Any other block («SgD:» of a partial) is cut as in `plainSmiles`.
 * @param {unknown} s */
export const ringSmiles = s => {
  const t = String(s || "").trim(), m = /^(.*?)\s+(\|(?:[ct]:\d+(?:,\d+)*,?)+\|)$/.exec(t);
  return m ? `${m[1].trim()} ${m[2]}` : plainSmiles(t);
};

/** @typedef {import("./parentesi.js").Shape} Shape */
/** @typedef {{ atoms: number[], delta: string, shape: Shape }} Partial */
// The kind of bracket is a tag in front of the delta in the S-group's text («[round] +O»); square brackets, the first kind, carry no tag, so older drawings stay as they are.
const TAG = /^\[(round|curly)\]\s*/;
/** the text of the S-group for `delta` drawn with `shape` */
export const tagged = (/** @type {string} */ delta, /** @type {Shape} */ shape) => shape === "square" ? delta : `[${shape}] ${delta}`;

/** the partial structures of the drawing: Ketcher atom ids and delta of every data S-group «MZLAB» */
export function partials(/** @type {any} */ K) {
  /** @type {Partial[]} */ const out = [];
  K.editor.struct().sgroups.forEach((/** @type {any} */ sg) => {
    if (sg.type === "DAT" && sg.data && sg.data.fieldName === KEY) {
      const raw = String(sg.data.fieldValue || "").trim(), m = TAG.exec(raw);
      out.push({ atoms: [...sg.atoms], delta: raw.replace(TAG, ""), shape: /** @type {Shape} */ (m ? m[1] : "square") });
    }
  });
  return out;
}

/** true when bond `bid` lies on a ring: its two atoms stay connected without it */
function ringBond(/** @type {any} */ st, /** @type {number} */ bid) {
  const b = st.bonds.get(bid), seen = new Set([b.begin]), todo = [b.begin];
  while (todo.length) {
    const u = todo.pop();
    st.bonds.forEach((/** @type {any} */ c, /** @type {number} */ k) => {
      if (k === bid || (c.begin !== u && c.end !== u)) return;
      const v = c.begin === u ? c.end : c.begin; if (!seen.has(v)) { seen.add(v); todo.push(v); }
    });
  }
  return seen.has(b.end);
}

/**
 * The substituent atom and the candidate atoms of a set of atoms: the substituent is the only atom of the set with no ring bond, joined by a chain bond to one
 * candidate; the others (at least two) are the candidates. Null when the set is not shaped like that.
 * @returns {{ sub: number, ends: number[], bond: number } | null}
 */
export function multiShape(/** @type {any} */ st, /** @type {number[]} */ ids) {
  /** @type {Map<number, boolean>} */ const onRing = new Map(ids.map(i => [i, false]));
  st.bonds.forEach((/** @type {any} */ b, /** @type {number} */ k) => { if ((onRing.has(b.begin) || onRing.has(b.end)) && ringBond(st, k)) { if (onRing.has(b.begin)) onRing.set(b.begin, true); if (onRing.has(b.end)) onRing.set(b.end, true); } });
  const subs = ids.filter(i => !onRing.get(i)), ends = ids.filter(i => onRing.get(i));
  if (subs.length !== 1 || ends.length < 2) return null;
  let bond = -1;
  st.bonds.forEach((/** @type {any} */ b, /** @type {number} */ k) => { if ((b.begin === subs[0] && ends.includes(b.end)) || (b.end === subs[0] && ends.includes(b.begin))) bond = k; });
  return bond < 0 ? null : { sub: subs[0], ends, bond };
}

/** @typedef {{ atoms: number[], sub: number, ends: number[], bond: number }} Multi */

/** the multicentre attachments of the drawing (data S-groups «MZLAB_ENDPTS» whose atoms have the right shape) */
export function multis(/** @type {any} */ K) {
  const st = K.editor.struct(); const out = /** @type {Multi[]} */ ([]);
  st.sgroups.forEach((/** @type {any} */ sg) => {
    if (sg.type !== "DAT" || !sg.data || sg.data.fieldName !== KEY_M) return;
    const m = multiShape(st, [...sg.atoms]); if (m) out.push({ atoms: [...sg.atoms], ...m });
  });
  return out;
}

/** the delta checked by the engine; null when it is not readable (the text of the error is shown by the caller) */
async function checkDelta(/** @type {string} */ molfile, /** @type {string} */ delta) {
  try { return JSON.parse(await (await loadWasm()).partial(molfile, delta)); } catch (e) { return typeof e === "string" ? { error: JSON.parse(e).error_key } : null; }
}

/** for every Ketcher atom id, its molecule node and position in the .ket (matched on the coordinates: the .ket has its own numbering) */
export function ketIndex(/** @type {any} */ j, /** @type {any} */ st, /** @type {number[]} */ ids) {
  const nodes = Object.keys(j).filter(k => j[k] && j[k].type === "molecule");
  /** @type {{ mol: string, idx: number }[]} */ const out = [];
  for (const id of ids) {
    const a = st.atoms.get(id); let hit = null;
    for (const m of nodes) {
      const i = j[m].atoms.findIndex((/** @type {any} */ x) => x.location && Math.abs(x.location[0] - a.pp.x) < 1e-3 && Math.abs(x.location[1] + a.pp.y) < 1e-3);
      if (i >= 0) { hit = { mol: m, idx: i }; break; }
    }
    if (!hit) return null;
    out.push(hit);
  }
  return out;
}

/** Ketcher's setMolecule otherwise rescales, fits the zoom and centres the drawing again: every edit of ours would zoom the canvas out */
export const KEEP_VIEW = { preserveCanvasPosition: true };

/** changes the .ket of the drawing with `fn` (true = changed) and loads it back: the S-groups have no other door in Ketcher's API */
async function editKet(/** @type {any} */ K, /** @type {number[]} */ ids, /** @type {(mol: any, idx: number[]) => boolean} */ fn) {
  const j = JSON.parse(await K.getKet()), at = ketIndex(j, K.editor.struct(), ids);
  if (!at || new Set(at.map(a => a.mol)).size !== 1) return false;
  if (!fn(j[at[0].mol], at.map(a => a.idx))) return false;
  await K.setMolecule(JSON.stringify(j), KEEP_VIEW);
  return true;
}

/** brackets on the atoms `ids` (one molecule) with the delta; with `key` KEY_M, the multicentre attachment on them */
export const addPartial = (/** @type {any} */ K, /** @type {number[]} */ ids, /** @type {string} */ delta, key = KEY, /** @type {Shape} */ shape = "square") => editKet(K, ids, (mol, idx) => {
  (mol.sgroups = mol.sgroups || []).push({ type: "DAT", atoms: idx, context: "Fragment", fieldName: key, fieldData: key === KEY ? tagged(delta, shape) : delta });
  return true;
});

/** removes the S-group `key` whose atoms are exactly `ids` */
export const removePartial = (/** @type {any} */ K, /** @type {number[]} */ ids, key = KEY) => editKet(K, ids, (mol, idx) => {
  const want = [...idx].sort((a, b) => a - b).join(","), n = (mol.sgroups || []).length;
  mol.sgroups = (mol.sgroups || []).filter((/** @type {any} */ s) => !(s.type === "DAT" && s.fieldName === key && [...s.atoms].sort((a, b) => a - b).join(",") === want));
  return mol.sgroups.length !== n;
});

/**
 * V3000 molfile of the piece `ids` with the multicentre attachments of `ms` written as the standard does: a «*» atom at the centre of the candidates and a
 * bond «*»–substituent with ENDPTS=(n a1 … an) ATTACH=ANY in place of the drawn bond. Coordinates of Ketcher (y up). Null for atoms without an element.
 */
export function multiMolfile(/** @type {any} */ K, /** @type {number[]} */ ids, /** @type {Multi[]} */ ms) {
  const st = K.editor.struct(), set = new Set(ids), idx = new Map(ids.map((id, n) => [id, n + 1])), atoms = ids.map(i => st.atoms.get(i));
  if (atoms.some((/** @type {any} */ a) => !/^[A-Z][a-z]?$/.test(a.label))) return null;
  const f = (/** @type {number} */ v) => v.toFixed(4), A = /** @type {string[]} */ ([]), B = /** @type {string[]} */ ([]), drop = new Set(ms.map(m => m.bond));
  atoms.forEach((/** @type {any} */ a, /** @type {number} */ k) => A.push(`M  V30 ${k + 1} ${a.label} ${f(a.pp.x)} ${f(-a.pp.y)} 0 0${a.charge ? " CHG=" + a.charge : ""}${a.radical ? " RAD=" + a.radical : ""}${a.isotope ? " MASS=" + a.isotope : ""}`));
  st.bonds.forEach((/** @type {any} */ b, /** @type {number} */ k) => { if (set.has(b.begin) && set.has(b.end) && !drop.has(k)) { const t = b.type || 1, cfg = t === 1 ? { 1: 1, 4: 2, 6: 3 }[/** @type {number} */ (b.stereo)] : t === 2 && b.stereo === 3 ? 2 : 0; B.push(`${t} ${idx.get(b.begin)} ${idx.get(b.end)}${cfg ? " CFG=" + cfg : ""}`); } });   // wedge, either and hash marks travel as CFG
  for (const m0 of ms.filter(q => set.has(q.sub))) {
    const m = { ...m0, ends: look(st, m0, ms).ends.filter(i => set.has(i)) }, pts = m.ends.map(i => st.atoms.get(i).pp), n = A.length + 1;   // only the atoms that can still take it
    if (!pts.length) return null;
    A.push(`M  V30 ${n} * ${f(pts.reduce((s, p) => s + p.x, 0) / pts.length)} ${f(-pts.reduce((s, p) => s + p.y, 0) / pts.length)} 0 0`);
    B.push(`${st.bonds.get(m.bond).type || 1} ${n} ${idx.get(m.sub)} ENDPTS=(${m.ends.length} ${m.ends.map(i => idx.get(i)).join(" ")}) ATTACH=ANY`);
  }
  // the H that Ketcher holds for an atom of a ring drawn aromatic ([nH]): the data group the Rust reader takes (same as molfileOf)
  const ring = new Set(), G = /** @type {string[]} */ ([]);
  st.bonds.forEach((/** @type {any} */ b) => { if (b.type === 4 && set.has(b.begin) && set.has(b.end)) { ring.add(idx.get(b.begin)); ring.add(idx.get(b.end)); } });
  atoms.forEach((/** @type {any} */ a, /** @type {number} */ k) => { if (ring.has(k + 1) && Number.isInteger(a.implicitHCount)) G.push(`${G.length + 1} DAT 0 ATOMS=(1 ${k + 1}) FIELDNAME=MRV_IMPLICIT_H FIELDDATA=IMPL_H${a.implicitHCount}`); });
  return ["", "  mzLab", "", "  0  0  0     0  0            999 V3000", "M  V30 BEGIN CTAB", `M  V30 COUNTS ${A.length} ${B.length} ${G.length} 0 0`, "M  V30 BEGIN ATOM", ...A,
    "M  V30 END ATOM", "M  V30 BEGIN BOND", ...B.map((b, k) => `M  V30 ${k + 1} ${b}`), "M  V30 END BOND", ...(G.length ? ["M  V30 BEGIN SGROUP", ...G.map(g => "M  V30 " + g), "M  V30 END SGROUP"] : []), "M  V30 END CTAB", "M  END"].join("\n");
}

/** @type {string} the bracket picked with a click (its atoms, sorted, as text): drawn thicker, removed by Delete or Backspace */
let picked = "";
const keyOf = (/** @type {number[]} */ atoms) => [...atoms].sort((a, b) => a - b).join(",");

/**
 * The partial structure at the pointer `ev` of the editor frame, in Ketcher units: `inside` when the point is within its brackets (or on its delta),
 * `edge` when it is on a bracket line or on the delta. Null when there is none.
 * @returns {{ p: Partial, edge: boolean } | null}
 */
export function bracketAt(/** @type {any} */ K, /** @type {{ clientX: number, clientY: number }} */ ev) {
  let o; try { o = K.editor.render.page2obj(ev); } catch (_) { return null; }
  const st = K.editor.struct(), sc = K.editor.render.options.microModeScale || 40, tol = 0.25;
  for (const p of partials(K)) {
    const pts = p.atoms.filter(i => st.atoms.has(i)).map(i => st.atoms.get(i).pp); if (!pts.length) continue;
    const b = bracketBox(pts, 0.45), tw = (3 + 13 * 0.6 * p.delta.length) / sc;
    const onText = o.x >= b.x1 && o.x <= b.x1 + tw + tol && o.y >= b.y0 - tol && o.y <= b.y0 + 13 / sc + tol;
    const rows = o.y >= b.y0 - tol && o.y <= b.y1 + tol, arm = Math.max(5, 13 * 0.45) / sc + tol;
    const onLine = rows && (Math.abs(o.x - b.x0) <= tol || Math.abs(o.x - b.x1) <= tol || ((Math.abs(o.y - b.y0) <= tol || Math.abs(o.y - b.y1) <= tol) && (o.x - b.x0 <= arm || b.x1 - o.x <= arm) && o.x >= b.x0 - tol && o.x <= b.x1 + tol));
    if (onText || onLine) return { p, edge: true };
    if (rows && o.x >= b.x0 - tol && o.x <= b.x1 + tol) return { p, edge: false };
  }
  return null;
}

/** a click on the frame: picks the bracket under it (on its line or delta) or drops the pick; true when the pick changed */
export function pickBracket(/** @type {any} */ K, /** @type {{ clientX: number, clientY: number }} */ ev) {
  let hit = null; try { hit = K.editor.findItem(ev, ["atoms", "bonds"]); } catch (_) { /* no item */ }
  const h = hit ? null : bracketAt(K, ev), k = h && h.edge ? keyOf(h.p.atoms) : "";
  if (k === picked) return false;
  picked = k; return true;
}

/** Delete or Backspace with a bracket picked: removes it (undo puts it back); true when it did */
export function deletePicked(/** @type {any} */ K) {
  if (!picked || K.editor.selection()) return false;                 // a Ketcher selection is Ketcher's to delete
  const p = partials(K).find(q => keyOf(q.atoms) === picked);
  picked = "";
  if (!p) return false;
  removePartial(K, p.atoms);
  return true;
}

/** draws the brackets of every partial structure in `svg` (units = Ketcher units × `sc`) and hides Ketcher's own text of the delta */
export function drawPartials(/** @type {any} */ K, /** @type {SVGSVGElement} */ svg, /** @type {number} */ sc) {
  let g = svg.querySelector("#mz-parziali");
  if (!g) { g = svg.ownerDocument.createElementNS("http://www.w3.org/2000/svg", "g"); g.id = "mz-parziali"; g.setAttribute("pointer-events", "none"); }
  svg.appendChild(g);
  g.textContent = "";
  const st = K.editor.struct(), ps = partials(K), ms = multis(K), anyDat = [...st.sgroups.values()].some((/** @type {any} */ sg) => sg.type === "DAT" && sg.data && sg.data.fieldName === KEY_M);
  const texts = new Set([...ps.flatMap(p => [p.delta, tagged(p.delta, p.shape)]), ...(anyDat ? [ANY] : [])]);   // «ANY» also of a variable bond whose substituent was deleted
  st.sgroups.forEach((/** @type {any} */ sg) => { if (sg.type === "DAT" && /^MZLAB_(MECH|LP)$/.test(sg.data?.fieldName)) texts.add(String(sg.data.fieldValue || "").trim()); });   // the arrows and lone pairs of disegno-meccanismo.js
  const at = (/** @type {number} */ i) => { const a = st.atoms.get(i); return { x: a.pp.x * sc, y: a.pp.y * sc }; };
  if (picked && !ps.some(p => keyOf(p.atoms) === picked)) picked = "";
  for (const p of ps) { const ids = p.atoms.filter(i => st.atoms.has(i)), b = drawBrackets(g, ids.map(at), { text: p.delta, pad: sc * 0.45, shape: p.shape, extent: drawnBox(K, svg, ids) }); if (b && keyOf(p.atoms) === picked) { b.setAttribute("stroke-width", "2.8"); b.classList.add("mz-scelta"); } }
  const selected = new Set(K.editor.selection()?.atoms || []);
  for (const m of ms) {
    const group = variable(g, st, m, at, sc, undefined, ms);
    // Highlight the drawn line only, never its candidate markers or the export.
    if (selected.has(m.sub) && !m.ends.some(i => selected.has(i))) group?.querySelectorAll("line:not(.mz-halo)").forEach(line => {
      line.setAttribute("stroke", "#0b57d0"); line.setAttribute("stroke-width", "2.8");
    });
  }
  if (ghost) { const q = ghost(); if (q) { const l = svg.ownerDocument.createElementNS("http://www.w3.org/2000/svg", "line"); const a = { x: q.at.x * sc, y: q.at.y * sc }, c = { x: q.c.x * sc, y: q.c.y * sc };
    Object.entries({ x1: a.x, y1: a.y, x2: c.x, y2: c.y, stroke: "#0b57d0", "stroke-width": "2", "stroke-dasharray": "5 4", class: "mz-var-ghost" }).forEach(([k, v]) => l.setAttribute(k, String(v))); g.appendChild(l); } }
  const dr = drawnVariables(st, ms); hide = texts; sgIds = new Set(); st.sgroups.forEach((/** @type {any} */ sg, /** @type {number} */ id) => { if (sg.type === "DAT" && sg.data && sg.data.fieldName === KEY_M) sgIds.add(id); }); anchors = new Set(dr.map(m => m.bond)); shownAnchors = new Set(ms.filter(m => !dr.includes(m)).map(m => m.bond)); kRef = K; hideDat(svg);
  // Ketcher draws the DAT text again on a selection change or a zoom, with no change event: hidden again whenever it adds nodes, or «+O» shows twice
  if (!watched.has(svg)) { watched.add(svg); new (/** @type {any} */ (svg.ownerDocument.defaultView).MutationObserver)(() => { if (hide.size || anchors.size || shownAnchors.size || sgIds.size) hideDat(svg); }).observe(svg, { childList: true, subtree: true }); }
}
/** the box that Ketcher drew for the atoms `ids` (their labels: «H3C», «CH3» reach further than the atom point); null when none could be measured */
function drawnBox(/** @type {any} */ K, /** @type {SVGSVGElement} */ svg, /** @type {number[]} */ ids) {
  const rc = K.editor.render && K.editor.render.ctab && K.editor.render.ctab.atoms, ctm = svg.getScreenCTM();
  if (!rc || !ctm) return null;
  const inv = ctm.inverse();                                           // page pixels → the units of the svg, also after a pan or a zoom moved the viewBox
  let e = null;
  for (const i of ids) for (const p of (rc.get(i) && rc.get(i).visel && rc.get(i).visel.paths) || []) {
    const n = p && (p.node || p[0]); if (!n || !n.getBoundingClientRect) continue;
    const r = n.getBoundingClientRect(); if (!r.width && !r.height) continue;
    const a = new DOMPoint(r.left, r.top).matrixTransform(inv), c = new DOMPoint(r.right, r.bottom).matrixTransform(inv);
    const q = { x0: Math.min(a.x, c.x), y0: Math.min(a.y, c.y), x1: Math.max(a.x, c.x), y1: Math.max(a.y, c.y) };
    e = e ? { x0: Math.min(e.x0, q.x0), y0: Math.min(e.y0, q.y0), x1: Math.max(e.x1, q.x1), y1: Math.max(e.y1, q.y1) } : q;
  }
  return e;
}
/** @type {Set<string>} */ let hide = new Set();
/** @type {Set<number>} the real bonds of the variable bonds: Ketcher draws them, they stay hidden (the bond into the ring stands for them) */ let anchors = new Set();
/** @type {Set<number>} ids of the S-groups of the variable bonds (their render is hidden) */ let sgIds = new Set();
/** hides every SVG node Ketcher keeps on a render object (its paths, hover and selection plates: Raphael sets nest them five levels down) */
function hideNodes(/** @type {any} */ ro) {
  const seen = new Set();
  const walk = (/** @type {any} */ x, /** @type {number} */ d) => {
    if (!x || typeof x !== "object" || seen.has(x) || d > 7) return; seen.add(x);
    const n = x.node && x.node.tagName ? x.node : null;
    if (n) { if (n.style.visibility !== "hidden") n.style.visibility = "hidden"; return; }
    for (const k of Object.keys(x)) if (!["render", "item", "sgroup", "struct", "molecule"].includes(k)) walk(x[k], d + 1);
  };
  walk(ro, 0);
}
/** @type {Set<number>} real bonds of variable bonds left with one candidate: the position is known, so the real bond shows */ let shownAnchors = new Set();
/** the variable bonds that still have two candidates or more (one left = a known position: the real bond is drawn, not a bond into the ring) */
export const drawnVariables = (/** @type {any} */ st, /** @type {Multi[]} */ ms) => ms.filter(m => look(st, m, ms).ends.length >= 2);
/** @type {any} */ let kRef = null;
/** @type {(() => { at: { x: number, y: number }, c: { x: number, y: number } } | null) | null} preview of a variable bond being turned (disegno-variabile.js) */ let ghost = null;
export const setGhost = (/** @type {typeof ghost} */ f) => { ghost = f; };
/** draws the variable bond `m` in `g` (`at` = atom id → SVG point, `sc` = units per Ketcher unit) */
function variable(/** @type {Element} */ g, /** @type {any} */ st, /** @type {Multi} */ m, /** @type {(i: number) => { x: number, y: number }} */ at, /** @type {number} */ sc, /** @type {{ x: number, y: number }} */ off = { x: 0, y: 0 }, /** @type {Multi[]} */ all = [m]) {
  const v = look(st, m, all), a = st.atoms.get(m.sub);
  let deg = 0; st.bonds.forEach((/** @type {any} */ b) => { if (b.begin === m.sub || b.end === m.sub) deg++; });
  const labelled = a && (a.label !== "C" || deg <= 1 || a.charge || a.radical);       // a terminal C shows as «CH3»: the bond starts after its text
  const k = bondStroke(g);
  // every free position = no marks, as ChemDraw; only a subset of the ring gets a small circle on each candidate
  return drawMulticenter(g, at(m.sub), v.ends.map(at), { order: st.bonds.get(m.bond)?.type, centre: { x: v.end.x * sc + off.x, y: v.end.y * sc + off.y }, r: sc * 0.1, circles: !v.full, gap: labelled ? sc * 0.32 : 0, halo: backdrop(g), pad: sc * 0.09, ...k });
}

/** the colour behind the drawing (the editor's canvas on screen, the white rectangle of an exported image): the first opaque background up the tree */
function backdrop(/** @type {Element} */ g) {
  const svg = g.closest("svg"), r = svg && [...svg.querySelectorAll("rect")].find(q => !q.closest("defs, #mz-parziali") && q.getAttribute("fill") && q.getAttribute("fill") !== "none");
  if (r && !g.isConnected) return r.getAttribute("fill") || "#fff";
  const w = g.ownerDocument.defaultView;
  for (let e = /** @type {Element | null} */ (g); e && w; e = e.parentElement) {
    const c = w.getComputedStyle(e).backgroundColor;
    if (c && !/^(transparent|rgba\(\s*0,\s*0,\s*0,\s*0\s*\))$/.test(c)) return c;
  }
  return "#ffffff";
}

/** colour and width of the editor's own bonds: the most common stroke among its paths (a selection or hover path is never the most common) */
function bondStroke(/** @type {Element} */ g) {
  const n = /** @type {Map<string, number>} */ (new Map());
  (g.closest("svg") || g.ownerDocument).querySelectorAll("path[stroke][stroke-width]").forEach(p => {
    if (p.closest("#mz-parziali")) return;
    const c = p.getAttribute("stroke") || "", w = p.getAttribute("stroke-width") || "";
    if (/^#[0-9a-f]{3,8}$/i.test(c) && +w > 0 && +w < 6) n.set(c + " " + w, (n.get(c + " " + w) || 0) + 1);
  });
  const best = [...n.entries()].reduce((b, e) => e[1] > b[1] ? e : b, ["#000000 1.4", 0])[0].split(" ");
  return { color: best[0], width: +best[1] };
}
const watched = new WeakSet();
/** hides Ketcher's own text of the deltas (ours is drawn by parentesi.js) */
function hideDat(/** @type {SVGSVGElement} */ svg) {
  const c = kRef && kRef.editor.render && kRef.editor.render.ctab;
  // the S-groups of the variable bonds are data for us only: Ketcher's bracket, text box, hover contours and selection plate of them stay hidden
  if (c && sgIds.size) sgIds.forEach(id => { for (const ro of [c.sgroups && c.sgroups.get(id), c.sgroupData && c.sgroupData.get(id)]) hideNodes(ro); });
  if (kRef && (anchors.size || shownAnchors.size)) { const rb = kRef.editor.render && kRef.editor.render.ctab && kRef.editor.render.ctab.bonds;
    if (rb) shownAnchors.forEach(id => { const v = rb.get(id); ((v && v.visel && v.visel.paths) || []).forEach((/** @type {any} */ p) => { const n = p && (p.node || p[0]); if (n && n.style.visibility === "hidden") n.style.visibility = ""; }); });
    if (rb) anchors.forEach(id => { const v = rb.get(id), ps = v && v.visel && v.visel.paths; (ps || []).forEach((/** @type {any} */ p) => { const n = p && (p.node || p[0]); if (n && n.style.visibility !== "hidden") n.style.visibility = "hidden"; }); }); }
  svg.querySelectorAll("text").forEach(t => { if (!t.closest("#mz-parziali, #" + (typeof NOMI !== "undefined" ? NOMI.KEY("labels") : "qqq-labels"))) { const v = hide.has((t.textContent || "").trim()) ? "hidden" : ""; if (t.style.visibility !== v) t.style.visibility = v; } });
}

/**
 * The .ket text without the data S-groups of the partial structures: the exported image gets their brackets from `addExportPartials`, not Ketcher's DAT text.
 * With Ketcher `K`, the real bonds of the variable bonds go too (the image draws the bond into the ring instead).
 */
export function ketWithoutPartials(/** @type {string} */ ket, /** @type {any} */ K = null) {
  const j = JSON.parse(ket);
  if (K) for (const m of drawnVariables(K.editor.struct(), multis(K))) {
    const st = K.editor.struct(), b = st.bonds.get(m.bond), at = ketIndex(j, st, [b.begin, b.end]);
    if (!at || at[0].mol !== at[1].mol) continue;
    const mol = j[at[0].mol], x = at[0].idx, y = at[1].idx;
    mol.bonds = (mol.bonds || []).filter((/** @type {any} */ q) => !((q.atoms[0] === x && q.atoms[1] === y) || (q.atoms[0] === y && q.atoms[1] === x)));
  }
  for (const k of Object.keys(j)) if (j[k] && j[k].type === "molecule" && j[k].sgroups) j[k].sgroups = j[k].sgroups.filter((/** @type {any} */ s) => !(s.type === "DAT" && (s.fieldName === KEY || s.fieldName === KEY_M)));
  return JSON.stringify(j);
}

/**
 * Draws the brackets, the delta and the dashed attachment of the partial structures in an exported SVG (same drawing as `drawPartials`, 40 px per unit) and
 * grows the picture to hold them. `off` is the shift of the structures in the picture (`offsetByMark`). Returns the text unchanged with nothing to draw.
 */
export function addExportPartials(/** @type {any} */ K, /** @type {string} */ svgText, /** @type {{ ox: number, oy: number }} */ off, sc = 40) {
  const st = K.editor.struct(), ps = partials(K), ms = multis(K);
  if (!ps.length && !ms.length) return svgText;
  const doc = new DOMParser().parseFromString(svgText, "image/svg+xml"), root = doc.documentElement;
  const vb = (root.getAttribute("viewBox") || "").split(/[\s,]+/).map(Number);
  if (vb.length !== 4 || vb.some(isNaN)) return svgText;
  const g = doc.createElementNS("http://www.w3.org/2000/svg", "g"); g.setAttribute("id", "mz-parziali");
  const at = (/** @type {number} */ i) => { const a = st.atoms.get(i); return { x: a.pp.x * sc + off.ox, y: a.pp.y * sc + off.oy }; };
  let [x0, y0, x1, y1] = [vb[0], vb[1], vb[0] + vb[2], vb[1] + vb[3]];
  for (const p of ps) {
    const pts = p.atoms.filter(i => st.atoms.has(i)).map(at); if (!pts.length) continue;
    drawBrackets(g, pts, { text: p.delta, pad: sc * 0.45, shape: p.shape });
    const b = bracketBox(pts, sc * 0.45), w = 13 * 0.6 * p.delta.length + 6;
    x0 = Math.min(x0, b.x0 - 4); y0 = Math.min(y0, b.y0 - 4); x1 = Math.max(x1, b.x1 + w); y1 = Math.max(y1, b.y1 + 4);
  }
  for (const m of ms) variable(g, st, m, at, sc, { x: off.ox, y: off.oy }, ms);
  const bg = [...doc.querySelectorAll("rect")].find(r => !r.closest("defs"));
  root.setAttribute("viewBox", `${x0} ${y0} ${x1 - x0} ${y1 - y0}`);
  const pw = parseFloat(root.getAttribute("width") || ""), ph = parseFloat(root.getAttribute("height") || "");
  if (pw) root.setAttribute("width", String(pw * (x1 - x0) / vb[2])); if (ph) root.setAttribute("height", String(ph * (y1 - y0) / vb[3]));
  if (bg && bg.getAttribute("fill") && /^(rgb\(100%,\s*100%,\s*100%\)|#fff(fff)?|white)$/i.test(bg.getAttribute("fill") || "")) {
    bg.setAttribute("x", String(x0)); bg.setAttribute("y", String(y0)); bg.setAttribute("width", String(x1 - x0)); bg.setAttribute("height", String(y1 - y0));
  }
  root.appendChild(g);
  return new XMLSerializer().serializeToString(doc);
}

/**
 * Shift and scale of the structures in Ketcher's picture of `ket`: the picture is drawn once more with a line across the atoms, whose ends are known. The bond ends
 * alone (`exportOffset` of draw.js) are too few in ethanol or a lone atom, and Ketcher scales the picture by the mean bond.
 * @param {(ket: string) => Promise<Blob>} gen @param {string} ket @returns {Promise<{ ox: number, oy: number, sc: number } | null>}
 */
export async function offsetByMark(gen, ket) {
  const j = JSON.parse(ket), at = Object.values(j).flatMap(m => (m && m.type === "molecule" && m.atoms) || []).map(a => a.location).filter(Boolean);
  if (!at.length) return null;
  const lo = (/** @type {number} */ k) => at.reduce((m, p) => Math.min(m, p[k]), Infinity), hi = (/** @type {number} */ k) => at.reduce((m, p) => Math.max(m, p[k]), -Infinity);
  const a = { x: lo(0), y: lo(1), z: 0 }, b = { x: Math.max(hi(0), a.x + 0.2), y: hi(1), z: 0 }, len = Math.hypot(b.x - a.x, b.y - a.y);
  j.root.nodes.push({ type: "simpleObject", data: { mode: "line", pos: [a, b] } });
  const doc = new DOMParser().parseFromString(await (await gen(JSON.stringify(j))).text(), "image/svg+xml");
  for (const p of [...doc.querySelectorAll("path")].reverse()) {   // the last: other lines are the drawing's own
    const [x, y, u, v, x2, y2, ...more] = ((p.getAttribute("d") || "").match(/-?\d+(?:\.\d+)?/g) || []).map(Number), m = (p.getAttribute("transform") || "").match(/matrix\(([^)]*)\)/);
    if (!m || y2 === undefined || more.length || x !== x2 || y !== y2 || Math.abs((u - x) * (a.y - b.y) - (v - y) * (b.x - a.x)) > 0.01 * len) continue;   // Ketcher's line goes there and back
    const [k, , , , e, f] = m[1].split(/[\s,]+/).map(Number), sc = k * Math.hypot(u - x, v - y) / len;
    return { ox: x * k + e - a.x * sc, oy: y * k + f + a.y * sc, sc };
  }
  return null;
}

/**
 * The drawing for mzFinder: {smiles, delta, level, positionUnknown, molfile, info}. Level 3 with a delta or a multicentre attachment, otherwise null (a whole
 * structure: the level is not the drawing's to say); with a multicentre attachment `molfile` is the V3000 with ENDPTS of every atom drawn, else "".
 * @param {any} K
 * @param {(ids: number[]) => string | null} [molfile] V3000 writer (multiMolfile of all atoms when omitted)
 * @param {(ids: number[]) => string | null} [v2000] V2000 writer of the drawing, for `info` (formula, mass and m/z of [M+H]+ with the delta; null without a delta)
 */
export async function partialExport(K, molfile, v2000) {
  const delta = partials(K).map(p => p.delta).filter(Boolean).join(" "), ms = multis(K), all = [...K.editor.struct().atoms.keys()];
  const mf = ms.length ? (molfile ? molfile(all) : multiMolfile(K, all, ms)) || "" : "";
  // formula and m/z of the whole drawing with the delta (the engine, parz/1)
  const flat = delta && v2000 ? v2000(all) : null, r = flat ? await checkDelta(flat, delta) : null;
  const info = r && !r.error ? { formula: r.formula, mass: r.mass, mz: r.mz } : null;
  return { smiles: plainSmiles(await K.getSmiles()), delta, level: delta || ms.length ? 3 : null, positionUnknown: ms.length > 0, molfile: mf, info };
}

/** groups offered under the Δ field: [i18n key of the name, text typed]; the engine reads every one (parse_delta of fragments.rs, its CONJUGATES for the names) */
const GROUPS = [["draw.grp.hydroxy", "OH"], ["draw.grp.ketone", "=O"], ["draw.grp.methyl", "CH3"], ["draw.grp.methoxy", "OCH3"], ["draw.grp.amino", "NH2"], ["draw.grp.nitro", "NO2"], ["draw.grp.fluoro", "F"], ["draw.grp.chloro", "Cl"],
  ["draw.grp.bromo", "Br"], ["draw.grp.iodo", "I"], ["draw.grp.cyano", "CN"], ["draw.grp.thiol", "SH"], ["draw.grp.carboxy", "COOH"], ["draw.grp.formyl", "CHO"], ["draw.grp.sulfo", "SO3H"], ["draw.grp.glucuronide", "GlcA"],
  ["draw.grp.glucoside", "Hex"], ["draw.grp.sulfate", "Sulf"], ["draw.grp.glutathione", "GSH"], ["draw.grp.cysteine", "Cys"], ["draw.grp.mercapturate", "NAC"], ["draw.grp.acetyl", "Ac"], ["draw.grp.glycine", "Gly"],
  ["draw.grp.taurine", "Tau"], ["draw.grp.dehydro", "-2H"], ["draw.grp.dechloro", "Cl->H"]];

/** rows of the suggestions for the last word typed (name or text); a pick puts the group in place of that word */
const groupSuggest = (/** @type {(k: string) => string} */ t) => ({
  rows: (/** @type {string} */ q) => {
    const w = q.split(/\s+/), last = (w.pop() || "").toLowerCase(), head = w.length ? w.join(" ") + " " : "";
    return last.length < 1 ? [] : GROUPS.map(([k, v]) => ({ name: t(k), formula: v, full: head + v })).filter(r => r.name.toLowerCase().includes(last) || r.formula.toLowerCase().startsWith(last)).slice(0, 8);
  },
  text: (/** @type {any} */ r) => r.full,
  kind: "draw-group",
});

/** @typedef {{ pieces: () => { ids: number[] }[], pieceMolfile: (ids: number[]) => string | null, num: (v: number) => string, t: (k: string, p?: any) => string, copy: (s: string) => void, ask: (title: string, def: string, opts?: any) => Promise<string | null>, note: (s: string) => void, label?: (ids: number[], delta: string) => Promise<{ formula: string, mass: string } | null> }} Helpers */
/** @typedef {{ text: string, title?: string, run?: () => void }} Item */

/**
 * Rows of the context menu: on a partial structure its formula, mass and m/z with the delta (a click copies) and «Remove brackets»; with atoms selected
 * in one piece and outside other brackets, «Brackets with delta…».
 * @returns {Promise<Item[]>}
 */
export async function partialItems(/** @type {any} */ K, /** @type {MouseEvent} */ ev, /** @type {Set<number>} */ sel, /** @type {Helpers} */ h) {
  const st = K.editor.struct(), ps = partials(K), hit = K.editor.findItem(ev, ["atoms", "bonds"]);
  const atom = hit ? (hit.map === "bonds" ? st.bonds.get(hit.id)?.begin : hit.id) : undefined;
  /** @type {Item[]} */ const items = [];
  const on = atom === undefined ? bracketAt(K, ev) : null;          // on the bracket lines or inside them, off any atom; else a bracket on the selection (keyboard)
  const p = atom !== undefined ? ps.find(q => q.atoms.includes(atom)) : on ? on.p : ps.find(q => q.atoms.some(a => sel.has(a))) || null;
  if (p) {
    const piece = h.pieces().find(q => q.ids.includes(p.atoms[0])), mf = piece && h.pieceMolfile(piece.ids);
    const all = ps.filter(q => piece && q.atoms.some(a => piece.ids.includes(a))).map(q => q.delta).join(" ");
    const r = mf ? await checkDelta(mf, all) : null;
    const lb = r && !r.error && piece && h.label ? await h.label(piece.ids, all).catch(() => null) : null;   // formula and mass as the label under the structure writes them
    if (r && !r.error) { const line = h.t("draw.part.line", { delta: r.delta, formula: lb ? lb.formula : r.formula, mass: lb ? lb.mass : h.num(r.mass), mz: h.num(r.mz) }); items.push({ text: line, title: h.t("draw.part.line.title"), run: () => h.copy(line) }); }
    items.push({ text: h.t("draw.part.remove"), title: h.t("draw.part.remove.title"), run: () => { removePartial(K, p.atoms); } });
  }
  const m = atom === undefined ? null : multis(K).find(q => q.atoms.includes(atom));
  if (m) items.push({ text: h.t("draw.multi.remove"), run: () => { removePartial(K, m.atoms, KEY_M); } });
  const ids = [...sel];
  if (!m && ids.length >= 3 && multiShape(st, ids) && !multis(K).some(q => q.atoms.some(a => ids.includes(a)))) items.push({ text: h.t("draw.multi.add"), title: h.t("draw.multi.add.title"), run: async () => {
    if (!(await addPartial(K, ids, ANY, KEY_M))) h.note(h.t("draw.part.onePiece"));
  } });
  if (ids.length && !ids.some(i => ps.some(q => q.atoms.includes(i)))) items.push({ text: h.t("draw.part.add"), title: h.t("draw.part.add.title"), run: () => addBrackets(K, ids, h) });
  return items;
}

/**
 * The «Brackets with Δ…» action, for the context menu and the toolbar button: asks for the Δ, checks it with the engine on the molecule and puts the
 * brackets on the chosen atoms. Says why when nothing is chosen, the atoms are in several molecules or the Δ is not readable.
 */
export async function addBrackets(/** @type {any} */ K, /** @type {number[]} */ ids, /** @type {Helpers} */ h, /** @type {Shape} */ shape = "square") {
  const ps = partials(K);
  if (!ids.length) { h.note(h.t("draw.part.select")); return; }
  if (ids.some(i => ps.some(q => q.atoms.includes(i)))) { h.note(h.t("draw.part.already")); return; }
  const piece = h.pieces().find(q => q.ids.includes(ids[0]));
  if (!piece || !ids.every(i => piece.ids.includes(i))) { h.note(h.t("draw.part.onePiece")); return; }
  await loadScript("combobox.js").catch(() => {});
  const d = await h.ask(h.t("draw.part.ask"), "OH", { suggest: groupSuggest(h.t) }); if (!d) return;
  const mf = h.pieceMolfile(piece.ids), r = mf ? await checkDelta(mf, d) : null;
  if (r && r.error) { h.note(h.t(/** @type {Record<string, string>} */ ({ "error.grafo.delta.neg": "draw.part.neg", "error.grafo.delta.radical": "draw.part.radical" })[r.error] || "draw.part.bad", { delta: d })); return; }
  if (!r) { h.note(h.t("draw.part.bad", { delta: d })); return; }       // never store text the engine has not read (mzFinder would skip it)
  if (!(await addPartial(K, ids, r.delta, KEY, shape))) h.note(h.t("draw.part.onePiece"));
}

/** the toolbar handlers of the three kinds (disegno-barra.js `own`): brackets of that kind on the atoms selected now; `others` turns off the other tools of the bar */
export function bracketTools(/** @type {() => any} */ K, /** @type {Helpers} */ h, /** @type {() => void} */ others, /** @type {() => void} */ changed) {
  return Object.fromEntries(SHAPES.map(sh => ["brackets-" + sh, { run: () => { others(); addBrackets(K(), [...((K().editor.selection() || {}).atoms || [])], h, sh).then(changed); }, on: () => false }]));
}
