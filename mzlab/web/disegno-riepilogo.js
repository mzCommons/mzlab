// @ts-strict
// @ts-noany
// One connected molecule at a time. Never reuse an asynchronous result after a
// selection change. The graph engine and the calculator supply the numbers.
import { variablesOf } from "./disegno-variabile.js";
import { partials } from "./disegno-parziali.js";
import { formulaParts, labelsNow, dots, atomsOf } from "./disegno-etichette.js";
import { formatDrawMass } from "./disegno-precisione.js";
import { copyRows } from "./disegno-copia.js";
import { ctxRow, ctxShow } from "./disegno-menu.js";
import { checkNow } from "./disegno-verifica.js";

/** @typedef {{molfile:string, atoms:unknown[], single:boolean}} Piece */
/** @typedef {{nominal:boolean, decimals:number}} Precision */
/** @typedef {()=>{ids:number[]}[]} Pieces */
/** @typedef {(ids:number[])=>string|null} Molfile */
const el = (/** @type {string} */ id) => /** @type {HTMLElement} */ (document.getElementById(id));

function precisionControl(/** @type {()=>void} */ repaint) {
  const base = /** @type {HTMLSelectElement} */ (el("lb-dec")), select = /** @type {HTMLSelectElement} */ (el("ds-precision"));
  for (const o of base.options) select.add(new Option(o.text, o.value));
  const refresh = () => {
    const source = el("lb-source");
    select.options[0].text = base.options[0].text;
    select.value = base.value;
    // where the automatic decimals come from (e.g. «QQQ · MS1») is a hint on the list, not text on the card
    select.title = source.hidden ? "" : source.textContent || "";
    repaint();
  };
  select.onchange = () => { base.value = select.value; base.dispatchEvent(new Event("change", { bubbles: true })); };
  base.addEventListener("change", refresh);
  document.addEventListener("nbloaded", refresh);
  const observer = new MutationObserver(refresh);
  observer.observe(base.options[0], { childList: true });
  observer.observe(el("lb-source"), { childList: true, attributes: true, attributeFilter: ["hidden"] });
  refresh();
}

/** Shrinks the formula (24px down to 11px) until it fits on its one line; whatever still does not fit is cut with an ellipsis. */
function fit() {
  const box = el("ds-formula");
  box.style.removeProperty("--ds-fs");
  const room = box.clientWidth, need = box.scrollWidth;
  if (room > 0 && need > room) box.style.setProperty("--ds-fs", `${Math.max(11, Math.floor(24 * room / need * 10) / 10)}px`);
}

function formula(/** @type {DrawStruct} */ d) {
  const box = el("ds-formula");
  box.replaceChildren();
  for (const [value, tag] of formulaParts(d.formula)) {
    if (!tag) { box.append(value); continue; }
    const part = document.createElement(tag); part.textContent = value; box.append(part);   // counts as subscripts, isotope mass numbers as superscripts
  }
  const charge = d.q ? (Math.abs(d.q) > 1 ? String(Math.abs(d.q)) : "") + (d.q > 0 ? "+" : "−") : "";
  if (charge || dots(d)) { const sup = document.createElement("sup"); sup.textContent = charge + dots(d); box.append(sup); }
  box.title = box.textContent || "";   // the whole formula, for one that was cut
  fit();
}

function status(/** @type {string} */ state, /** @type {string} */ label) {
  const button = el("ds-status");
  button.hidden = false;
  button.dataset.state = state;
  button.title = label;
  button.setAttribute("aria-label", label);
}

function showMass(/** @type {DrawStruct} */ d, /** @type {AdRow[]} */ rows, /** @type {Precision} */ p) {
  const mass = formatDrawMass(d, p, rh);
  el("ds-mass").textContent = d.q ? mass : I18N.t("draw.summary.da", { mass });
  fit();
  // what the number is (rounded exact mass, m/z of the ion...) is the tooltip of the value, not a line of text
  el("ds-mass").title = I18N.t(d.q ? "draw.anal.mz" : p.nominal ? "draw.anal.nominal" : p.decimals ? "draw.anal.monoisotopic" : "draw.labels.roundedMass");
  if (!rows.length) return;
  for (const [id, name] of [["ds-pos", "[M+H]+"], ["ds-neg", "[M-H]-"]]) {
    const row = rows.find(r => r.n === name), n = p.decimals;
    const value = n === 0 ? row?.nominal : n === 1 ? row?.mz1 : n === 4 ? row?.mz4 : row?.mz5;
    el(id).textContent = value == null ? "—" : rh(value, n).toFixed(n);
  }
  el("ds-ions").hidden = false;
}

/** @param {DrawKet} K @param {Pieces} pieces @param {Molfile} pieceMolfile @returns {Piece|null} */
function chosen(K, pieces, pieceMolfile) {
  if (!K?.editor) return null;
  const sel = K.editor.selection() || {}, st = K.editor.struct(), set = new Set(sel.atoms || []);
  for (const id of sel.bonds || []) { const b = st.bonds.get(id); if (b) { set.add(b.begin); set.add(b.end); } }
  // Never present a hydrogen-capped subset as the molecule.
  const all = pieces(), selected = set.size ? all.filter(p => p.ids.some(id => set.has(id))) : all;
  if (selected.length !== 1) return null;
  const ids = selected[0].ids, group = new Set(ids);
  if (variablesOf(K, group).length || partials(K).some(p => p.atoms.some(id => group.has(id)))) return null;
  const molfile = pieceMolfile(ids);
  return molfile ? { molfile, atoms: atomsOf(st, ids), single: all.length === 1 } : null;
}

let shown = /** @type {Piece|null} */ (null);
/** The molecule of the summary, null when there is none or several; the event `mzlab-piece` follows each change. */
export const shownPiece = () => shown;
function show(/** @type {Piece|null} */ piece) {
  if (piece?.molfile === shown?.molfile) return;
  shown = piece;
  document.dispatchEvent(new CustomEvent("mzlab-piece"));
}

/** @param {()=>DrawKet} editor @param {Pieces} pieces @param {Molfile} pieceMolfile
 * @param {()=>Precision} precision @param {(mf:string,f:string)=>Promise<string>} convertOf */
export function mountSummary(editor, pieces, pieceMolfile, precision, convertOf) {
  const snapshot = () => chosen(editor(), pieces, pieceMolfile);
  let record = "";
  let seq = 0, current = "", repaint = () => {};
  const invalidate = () => {
    seq++; current = ""; repaint = () => {};
    el("draw-summary").hidden = el("ds-ions").hidden = el("ds-status").hidden = true;
  };
  precisionControl(() => repaint());
  // the card is as wide as the side panel: refit when it is resized (the mass beside the formula changes width with the decimals too)
  FRAME.ro(el("ds-formula").parentElement ?? el("ds-formula"), () => { if (!el("draw-summary").hidden) fit(); });
  // A check run from the Drawing check card (or after each change) also marks the summary that is on screen.
  document.addEventListener("mzlab-check-done", e => {
    if (!current) return;
    const n = /** @type {CustomEvent<{n:number}>} */ (e).detail.n;
    status(n ? "warn" : "ok", n ? I18N.t("draw.check.found", { n }) : I18N.t("draw.check.ok"));
  });
  const refresh = async () => {
    const piece = snapshot();
    show(piece);
    if (!piece) { invalidate(); return; }
    const { atoms, molfile, single } = piece;
    const key = JSON.stringify([molfile, atoms, single]);
    if (key === current) return;
    invalidate();
    current = key;
    const run = seq, result = await labelsNow({ structures: [atoms], arrows: [] });
    const label = result?.structures?.[0];
    if (run !== seq || !label) return;
    if (label.error === "error.label.isotope") {   // a nuclide that is not in the table: no formula, and the person is told which one
      const bad = [...new Set(/** @type {{ el: string, iso: number }[]} */ (atoms).filter(x => x.iso && x.el === label.label).map(x => `${x.iso}${x.el}`))].join(", ") || label.label;
      if (window.toast) toast(I18N.t("error.label.isotope", { label: bad }));
    }
    if (label.error) return;
    const d = /** @type {DrawStruct} */ ({ ...label, q: label.charge });
    let rows = /** @type {AdRow[]} */ ([]);
    repaint = () => showMass(d, rows, precision());
    el("ds-name").textContent = single && record || I18N.t(single ? "draw.props.structure" : "draw.props.selection");
    formula(d); repaint();
    el("draw-summary").hidden = false;
    status("check", I18N.t("draw.check.heading"));
    el("ds-status").onclick = async () => {
      const card = el("chk-card");
      if (!card) return;
      document.dispatchEvent(new CustomEvent("mzlab-card-open", { detail: card }));   // shows the Editor menu and opens the card in it
      card.querySelector("button")?.focus();
      const r = await checkNow();
      if (run !== seq || !r) return;
      const n = r.warnings.length;
      status(n ? "warn" : "ok", n ? I18N.t("draw.check.found", { n }) : I18N.t("draw.check.ok"));
    };
    el("ds-copy").onclick = async e => {
      const convert = (/** @type {string} */ f) => convertOf(molfile, f);
      const smiles = await convert("chemical/x-daylight-smiles").catch(() => "");
      const [group] = await copyRows({ molfile, smiles, part: false, convert,
        mass: a => formatDrawMass({ ...a, q: a.charge, mz: a.mz ?? null }, precision(), rh) });
      if (run !== seq || !group.sub.length) return;
      const menu = el("ctx"), box = el("ds-copy").getBoundingClientRect();
      menu.replaceChildren();
      menu.setAttribute("aria-label", I18N.t("draw.copy.options"));
      for (const item of group.sub) ctxRow(menu, item.text, () => { menu.hidden = true; item.run(); }).dataset.row = item.id;
      ctxShow(menu, box.left, box.bottom, 270, !e.detail);
    };
    if (d.q || dots(d)) return;
    el("ds-adducts").onclick = () => CALCQUI.openAdducts(d.formula);
    const table = await CALCADD.table(d.formula, "", "", "").catch(() => null);
    if (run !== seq || !table?.rows || table.neutral !== rh(d.mass, 4)) return;
    rows = table.rows;
    repaint();
  };
  function remember(/** @type {string} */ name) {
    // Ketcher may still centre the new fragment. Associate the catalogue hit
    // with this edit, not with the coordinates of the first frame.
    if (!snapshot()?.single) return;
    record = name;
    if (current) el("ds-name").textContent = name;
  }
  return { remember, invalidate: () => { record = ""; invalidate(); }, refresh: () => refresh().catch(invalidate) };
}
