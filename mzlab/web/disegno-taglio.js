// @ts-check
// The cut tool of the Drawing: a cut line drawn across bonds, or the selected bonds, breaks them the way the student chooses: homolytic (default, a
// radical mark on each end), heterolytic (+ on one piece, − on the other) or the «+H» shorthand. The Rust engine (`cut` of the molkit .wasm, `cut/1`)
// says which atoms change and how far each piece moves; the page writes that into the .ket (one undo step) and the labels under each piece follow.
import { loadWasm, cutsOf, cutsTable } from "./disegno-frammenti.js";
import { ketIndex, KEEP_VIEW } from "./disegno-parziali.js";
import { dots, formulaParts } from "./disegno-etichette.js";

/** @typedef {{ formula: string, text: string, charge: number, mass: number, mz: number | null, unpaired: number, odd: boolean, kind: string }} Label */
/** @typedef {{ atoms: number[], shift: [number, number], label: Label }} Piece */
/** @typedef {{ mode: string, atoms: { i: number, charge: number, radical: number, h: number, pin: boolean }[], pieces: Piece[] }} Cut */
/** @typedef {{ pieces: () => { ids: number[] }[], pieceMolfile: (ids: number[]) => string | null, num: (v: number) => string, t: (k: string, p?: any) => string }} Helpers */

/** the cut of a request, or `{error}` with the key the engine gave (`error.grafo.cut.*`), or null when the engine cannot answer */
export async function cutOf(/** @type {Record<string, any>} */ req) {
  try { return /** @type {Cut} */ (JSON.parse(await (await loadWasm()).cut(JSON.stringify(req)))); }
  catch (e) { try { return { error: /** @type {string} */ (JSON.parse(String(e)).error_key) }; } catch (_) { return null; } }
}

/** the request for Ketcher's bonds `bids`: the molfile of every piece they touch (Ketcher's atom order) and the bonds as positions in it */
export function requestFor(/** @type {any} */ K, /** @type {number[]} */ bids, /** @type {string} */ mode, /** @type {Helpers} */ h) {
  const st = K.editor.struct(), bonds = bids.map(id => st.bonds.get(id)).filter(Boolean);
  const ids = h.pieces().filter(p => bonds.some(b => p.ids.includes(b.begin))).flatMap(p => p.ids), mf = ids.length ? h.pieceMolfile(ids) : null;
  if (!mf) return null;
  return { ids, req: { molfile: mf, bonds: bonds.map(b => [ids.indexOf(b.begin), ids.indexOf(b.end)]), mode } };
}

/** writes a cut into the drawing: bonds removed, charges and radical marks set (and the H count where Ketcher's valence rule would differ), pieces moved apart */
export async function applyCut(/** @type {any} */ K, /** @type {number[]} */ ids, /** @type {number[][]} */ pairs, /** @type {Cut} */ cut) {
  const j = JSON.parse(await K.getKet()), at = ketIndex(j, K.editor.struct(), ids);
  if (!at) return false;
  for (const c of cut.atoms) {
    const a = j[at[c.i].mol].atoms[at[c.i].idx];
    if (c.charge) a.charge = c.charge; else delete a.charge;
    if (c.radical) a.radical = c.radical; else delete a.radical;
    if (c.pin) a.implicitHCount = c.h;
  }
  for (const [x, y] of pairs) {
    const m = j[at[x].mol], u = at[x].idx, v = at[y].idx;
    m.bonds = m.bonds.filter((/** @type {any} */ b) => !((b.atoms[0] === u && b.atoms[1] === v) || (b.atoms[0] === v && b.atoms[1] === u)));
  }
  for (const p of cut.pieces) for (const i of p.atoms) { const l = j[at[i].mol].atoms[at[i].idx].location; l[0] += p.shift[0]; l[1] += p.shift[1]; }   // .ket and molfile share x and y (up)
  await K.setMolecule(JSON.stringify(j), KEEP_VIEW);
  return true;
}

/** the bonds a segment from `p` to `q` (Ketcher coordinates) crosses */
export function bondsCrossed(/** @type {any} */ st, /** @type {{x: number, y: number}} */ p, /** @type {{x: number, y: number}} */ q) {
  const side = (/** @type {any} */ a, /** @type {any} */ b, /** @type {any} */ c) => Math.sign((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
  const out = /** @type {number[]} */ ([]);
  st.bonds.forEach((/** @type {any} */ b, /** @type {number} */ id) => {
    const a = st.atoms.get(b.begin).pp, c = st.atoms.get(b.end).pp;
    if (side(p, q, a) * side(p, q, c) < 0 && side(a, c, p) * side(a, c, q) < 0) out.push(id);
  });
  return out;
}

/** how many more pieces the molecule has after the bonds `bids` are removed (0 when they only open rings) */
export function piecesGained(/** @type {any} */ st, /** @type {number[]} */ bids) {
  const cut = new Set(bids), parent = new Map(), find = (/** @type {number} */ a) => { while (parent.get(a) !== a) { parent.set(a, parent.get(parent.get(a))); a = parent.get(a); } return a; };
  st.atoms.forEach((/** @type {any} */ _a, /** @type {number} */ id) => parent.set(id, id));
  const count = (/** @type {boolean} */ skip) => {
    st.atoms.forEach((/** @type {any} */ _a, /** @type {number} */ id) => parent.set(id, id));
    st.bonds.forEach((/** @type {any} */ b, /** @type {number} */ id) => { if (!(skip && cut.has(id))) parent.set(find(b.begin), find(b.end)); });
    return new Set([...parent.keys()].map(find)).size;
  };
  return count(true) - count(false);
}

const KINDS = /** @type {Record<string, string>} */ ({ neutral: "draw.cut.kind.neutral", radical: "draw.cut.kind.radical", cation: "draw.cut.kind.cation",
  anion: "draw.cut.kind.anion", radicalCation: "draw.cut.kind.radicalCation", radicalAnion: "draw.cut.kind.radicalAnion" });

/** One line per piece for the status line and screen reader. Only a radical has a dot. */
export function pieceLine(/** @type {Label} */ l, /** @type {Helpers} */ h) {
  const dot = dots(l), q = l.charge ? (Math.abs(l.charge) > 1 ? Math.abs(l.charge) : "") + (l.charge > 0 ? "+" : "−") : "";
  const kind = h.t(KINDS[l.kind] || KINDS.neutral), mass = l.mz != null ? `m/z ${h.num(l.mz)}` : `${h.t("draw.labels.exactMass")} ${h.num(l.mass)}`;
  return `${l.formula}${q}${dot} ${kind}, ${mass}`;
}

/**
 * Cuts Ketcher's bonds `bids` in `mode`. Heterolytic asks `pick` which of the two pieces takes the + (rows for both ways, from the engine); a cut that
 * does not give two pieces cannot be heterolytic. Returns an empty text when it worked (for «+H», the candidates), or the text of an error.
 * @param {(rows: { text: string, run: () => void }[]) => void} pick
 */
export async function cutBonds(/** @type {any} */ K, /** @type {number[]} */ bids, /** @type {string} */ mode, /** @type {Helpers} */ h, pick) {
  const r = requestFor(K, bids, mode === "heterolytic" ? "homolytic" : mode, h); if (!r) return h.t("draw.cut.none");
  const first = await cutOf(r.req);
  if (!first) return h.t("draw.frag.off");
  if ("error" in first) return h.t(/** @type {string} */ (first.error));
  // the «+H» shorthand closes each piece with H: those are candidates to judge, not products anyone observed, and the note says so for each piece
  const done = async (/** @type {Cut} */ c) => !(await applyCut(K, r.ids, r.req.bonds, c)) ? h.t("draw.cut.none")
    : mode === "hydrogen" ? h.t("draw.cut.hcap", { pieces: c.pieces.map(p => pieceLine(p.label, h)).join("  |  ") }) : "";
  if (mode !== "heterolytic") return done(/** @type {Cut} */ (first));
  if (first.pieces.length !== 2) return h.t("draw.cut.hetero.two");
  const ways = await Promise.all(first.pieces.map(p => cutOf({ ...r.req, mode, cation: r.req.bonds.map(([a, b]) => p.atoms.includes(a) ? a : b) })));
  if (ways.some(w => !w || "error" in w)) { const w = ways.find(x => x && "error" in x); return h.t(w && "error" in w ? w.error : "draw.frag.off"); }
  return new Promise(res => pick(/** @type {Cut[]} */ (ways).map(w => {
    const cat = w.pieces.find(p => p.label.charge > 0), an = w.pieces.find(p => p.label.charge < 0);
    return { text: h.t("draw.cut.hetero.row", { cation: cat ? pieceLine(cat.label, h) : "", anion: an ? pieceLine(an.label, h) : "" }), run: () => { done(w).then(res); } };
  })));
}

function mountCutOverlay(/** @type {HTMLElement} */ layer, /** @type {HTMLElement} */ host) {
  const addBtn = document.getElementById("cut-add"), noteBox = document.getElementById("cut-note");
  /** the status line says how many bonds are marked (and clears only its own text) */
  const marked = (/** @type {number} */ n) => {
    if (!noteBox) return;
    if (n) { noteBox.textContent = /** @type {any} */ (window).I18N.t("draw.cut.marked", { n }); noteBox.dataset.marked = "1"; }
    else if (noteBox.dataset.marked) { noteBox.textContent = ""; delete noteBox.dataset.marked; }
  };
  layer.id = "cut-layer"; layer.hidden = true; layer.setAttribute("aria-hidden", "true");
  layer.innerHTML = '<svg width="100%" height="100%"><g class="cut-hit"></g><line stroke-dasharray="6 4" stroke-width="2.5" stroke-linecap="round" visibility="hidden"/></svg>';
  host.appendChild(layer);
  const line = /** @type {SVGLineElement} */ (layer.querySelector("line")), hits = /** @type {SVGGElement} */ (layer.querySelector(".cut-hit"));
  return {addBtn, marked, line, hits};
}

/**
 * The cut line: while the tool is on, a layer over the editor frame takes the pointer (mouse, finger or pen); a drag draws a dashed line and the
 * bonds it crosses are cut on release. A line released with Shift held (or while the «Add lines» toggle is on, for touch) only MARKS its bonds; the next
 * line released without Shift cuts the marked bonds and its own together (a second cut with the first, as ChemDraw does with a key). Esc clears the
 * marks, then leaves the tool; the button turns it off.
 * @param {{ frame: HTMLIFrameElement, button: HTMLButtonElement, K: () => any, cut: (bids: number[], at: { x: number, y: number }) => void, preview?: (n: number, gained: number) => void }} o
 */
export function mountCutLine(o) {
  const host = /** @type {HTMLElement} */ (o.frame.parentElement), layer = document.createElement("div");
  const {addBtn, marked, line, hits} = mountCutOverlay(layer, host);
  // preview before anything changes: the bonds the line crosses so far are marked (a thick halo under the line) and counted; nothing is written until release
  /** bonds marked by earlier lines (Ketcher ids), cut together with the next plain line */
  const pending = new Set(/** @type {number[]} */ ([]));
  const preview = (/** @type {{ x: number, y: number } | null} */ p, /** @type {{ x: number, y: number }} */ q) => {
    hits.textContent = "";
    const K = o.K(), R = K.editor.render, st = K.editor.struct();
    for (const id of [...pending]) if (!st.bonds.has(id)) pending.delete(id);
    if (!p && !pending.size) { o.preview?.(0, 0); return; }
    const o1 = R.page2obj({ clientX: 0, clientY: 0 }), o2 = R.page2obj({ clientX: 100, clientY: 100 });
    const sx = 100 / (o2.x - o1.x), sy = 100 / (o2.y - o1.y), loc = (/** @type {{ x: number, y: number }} */ a) => ({ x: (a.x - o1.x) * sx, y: (a.y - o1.y) * sy });
    const here = p ? bondsCrossed(st, R.page2obj({ clientX: p.x, clientY: p.y }), R.page2obj({ clientX: q.x, clientY: q.y })) : [], bids = [...new Set([...pending, ...here])];
    for (const id of bids) {
      const b = st.bonds.get(id), a = loc(st.atoms.get(b.begin).pp), c = loc(st.atoms.get(b.end).pp), l = document.createElementNS("http://www.w3.org/2000/svg", "line");
      l.setAttribute("x1", String(a.x)); l.setAttribute("y1", String(a.y)); l.setAttribute("x2", String(c.x)); l.setAttribute("y2", String(c.y)); hits.appendChild(l);
    }
    if (p) o.preview?.(bids.length, piecesGained(st, bids)); else marked(pending.size);
  };
  const clearMarks = () => { pending.clear(); hits.textContent = ""; marked(0); };
  /** @type {{ x: number, y: number } | null} */ let from = null;
  const d = o.frame.contentDocument, tool = d?.querySelector('[data-tp="bond-cuts"]');
  const palette = d?.querySelector('[data-palette="draw.cut.heading"]');
  const group = palette?.closest(".tpb-g");
  const fit = () => {
    if (layer.hidden) return;
    const f = o.frame.getBoundingClientRect(), hb = host.getBoundingClientRect();
    // Keep the toolbars reachable without changing the origin used by page2obj.
    const left = d?.getElementById("tp-bar")?.getBoundingClientRect().right || 0;
    const top = d?.querySelector('[class*="App-module_top"]')?.getBoundingClientRect().bottom || 0;
    const right = d?.querySelector('[class*="RightToolbar-module_root"]')?.getBoundingClientRect().width || 0;
    Object.assign(layer.style, { left: f.left - hb.left + "px", top: f.top - hb.top + "px", width: f.width + "px", height: f.height + "px",
      clipPath: `inset(${top}px ${right}px 0 ${left}px)` });
  };
  FRAME.ro(o.frame, fit);
  const set = (/** @type {boolean} */ on) => {
    layer.hidden = !on; o.button.setAttribute("aria-pressed", String(on)); from = null; line.setAttribute("visibility", "hidden"); clearMarks();
    if (!on) addBtn?.setAttribute("aria-pressed", "false");
    tool?.setAttribute("aria-pressed", String(on)); tool?.classList.toggle("tp-sel", on);
    if (on) fit();
  };
  const local = (/** @type {PointerEvent} */ e) => { const f = layer.getBoundingClientRect(); return { x: e.clientX - f.left, y: e.clientY - f.top }; };
  const toggle = () => set(layer.hidden);
  o.button.addEventListener("click", toggle);
  if (!palette) tool?.addEventListener("click", toggle);
  d?.addEventListener("click", e => {
    // The palette button forwards its click to the same tool. Do not clear
    // marks or switch off in capture before that command has run.
    if (layer.hidden) return;
    const path = e.composedPath();
    if ((tool && path.includes(tool)) || (group && path.includes(group))) return;
    set(false);
  }, true);
  layer.addEventListener("pointerdown", e => { from = local(e); layer.setPointerCapture(e.pointerId); ["x1", "x2"].forEach(k => line.setAttribute(k, String(from && from.x))); ["y1", "y2"].forEach(k => line.setAttribute(k, String(from && from.y))); line.setAttribute("visibility", "visible"); e.preventDefault(); });
  layer.addEventListener("pointermove", e => { if (!from) return; const p = local(e); line.setAttribute("x2", String(p.x)); line.setAttribute("y2", String(p.y)); if (from) preview(from, p); });
  layer.addEventListener("pointerup", e => {
    if (!from) return;
    const p = local(e), K = o.K(), R = K.editor.render, a = R.page2obj({ clientX: from.x, clientY: from.y }), b = R.page2obj({ clientX: p.x, clientY: p.y });
    from = null; line.setAttribute("visibility", "hidden"); preview(null, p);
    const bids = bondsCrossed(K.editor.struct(), a, b), adding = e.shiftKey || addBtn?.getAttribute("aria-pressed") === "true";
    if (adding) { bids.forEach(id => pending.add(id)); preview(null, p); return; }   // marked only: the next plain line cuts them all
    const all = [...new Set([...pending, ...bids])]; clearMarks();
    if (all.length) o.cut(all, { x: e.clientX, y: e.clientY });
  });
  // touch and keyboard-less use: the toggle keeps «add» on; turning it off cuts what is marked
  addBtn?.addEventListener("click", () => {
    const on = addBtn?.getAttribute("aria-pressed") !== "true";
    addBtn?.setAttribute("aria-pressed", String(on));
    if (on && layer.hidden) set(true);
    if (!on && pending.size) { const all = [...pending], r = layer.getBoundingClientRect(); clearMarks(); o.cut(all, { x: r.left + r.width / 2, y: r.top + 40 }); }
  });
  layer.addEventListener("click", e => e.stopPropagation());   // the click after a drag would close the menu the cut may open (heterolytic)
  const escape = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Escape" && !layer.hidden) { if (pending.size) clearMarks(); else set(false); } };
  document.addEventListener("keydown", escape); d?.addEventListener("keydown", escape, true);
  return { off: () => set(false), on: () => set(true) };
}

/** Read-only H-capped candidates, independent of the destructive edit mode.
 * @param {() => any} editor
 * @param {Helpers & {table:(o:Record<string,unknown>)=>void}} h */
export function fragmentPreview(editor, h, /** @type {(bids:number[], at:{x:number,y:number}) => Promise<void>} */ apply) {
  const button = document.getElementById("ds-apply");
  const panel = document.getElementById("cut-grp"), box = document.getElementById("ds-preview");
  const list = document.getElementById("ds-products"), all = document.getElementById("ds-all");
  if (!button || !panel || !box || !list || !all) return () => {};
  let sequence = 0;
  const refresh = async () => {
    const run = ++sequence, k = editor();
    button.hidden = box.hidden = true; box.classList.remove("on");   // on: more than the hint, so it shows beside the molecule too
    if (panel.hidden || !k?.editor) return;
    const sel = k.editor.selection() || {}, st = k.editor.struct();
    const bonds = sel.bonds || [], b = bonds.length === 1 && st.bonds.get(bonds[0]);
    const selected = new Set(sel.atoms || []);
    for (const id of bonds) selected.add(st.bonds.get(id)?.begin);
    const pieces = h.pieces().filter(p => !selected.size || p.ids.some(i => selected.has(i)));
    if (pieces.length !== 1) return;
    const ids = pieces[0].ids, mf = h.pieceMolfile(ids);
    if (!mf) return;
    box.hidden = false;
    list.textContent = h.t("draw.preview.pick");
    const names = ids.map(i => st.atoms.get(i).label);
    all.onclick = async () => {
      const cuts = await cutsOf(mf);
      if (run !== sequence) return;
      if (Array.isArray(cuts) && cuts.length) h.table(cutsTable(cuts, names, h.num, h.t));
      else box.classList.add("on"), list.textContent = h.t(cuts ? "draw.cut.none" : "draw.frag.off");
    };
    if (!b || !ids.includes(b.begin) || !ids.includes(b.end)) return;
    button.hidden = false; box.classList.add("on");
    button.onclick = async () => {
      const current = k.editor.selection()?.bonds;
      if (run !== sequence || current?.length !== 1 || current[0] !== bonds[0] || h.pieceMolfile(ids) !== mf) return;
      const rect = button.getBoundingClientRect();
      await apply([bonds[0]], { x: rect.left, y: rect.bottom });
    };
    const r = await cutsOf(mf, ids.indexOf(b.begin), ids.indexOf(b.end));
    if (run !== sequence) return;
    if (!Array.isArray(r) || !r[0]) {
      list.textContent = h.t(r === "ring" ? "draw.frag.ring" : "draw.frag.off");
      return;
    }
    list.textContent = h.t("draw.preview.ions");
    for (const side of r[0].sides) {
      const line = document.createElement("div"), mz = document.createElement("strong");
      line.className = "ds-row";
      mz.textContent = h.num(side.mz);
      const formula = document.createElement("span");
      for (const [part, tag] of formulaParts(side.formula)) {
        if (tag) { const sub = document.createElement(tag); sub.textContent = part; formula.append(sub); }
        else formula.append(part);
      }
      if (side.odd) formula.append("•");
      line.append(formula, mz);
      list.append(line);
    }
  };
  new MutationObserver(refresh).observe(panel, { attributes: true, attributeFilter: ["hidden"] });
  return refresh;
}
