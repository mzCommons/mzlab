// @ts-check
// Experimental Fukui view of Draw (docs/agenti/reactivity.md): the user gives one 3D molfile, reactivity.js runs the gate and the three single points, and the answer
// (`fukui-fixed/1`) is shown as it came: f+, f0 and f- of every atom, hydrogens included, with the sign kept, the method and its limits, and an explicit CSV export.
// Nothing is computed at load, nothing is recomputed to switch columns, and the structure never leaves the computer.
import { fukuiFixed, cancelFukui } from "./reactivity.js";
import { parseMol, mapSvg, mapColor } from "./disegno-fukui-map.js";

/** @typedef {{ i: number, el: string, q: number[], f_plus: number, f_zero: number, f_minus: number }} Atom */
/** @typedef {{ schema: string, engine: string, method: string, solvent: string, atoms: Atom[], energy_eh: number[] }} Answer */

const COLS = /** @type {const} */ (["f_plus", "f_zero", "f_minus"]);
const num = (/** @type {number} */ v) => (v < 0 ? "\u2212" : "") + Math.abs(v).toFixed(3);   // the sign is always written, never only coloured
const esc = (/** @type {string} */ s) => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] || c);

/** The rows of the atom table, 1-based as in the molfile. @param {Answer} a */
export function fukuiRows(a) {
  return a.atoms.map(x => ({ n: x.i + 1, el: x.el, f_plus: x.f_plus, f_zero: x.f_zero, f_minus: x.f_minus }));
}

/** The export: header with method and phase, then one line per atom; plain numbers (point as separator, sign kept). @param {Answer} a */
export function fukuiCsv(a) {
  const head = `# mzLab ${a.schema}; ${a.method}; ${a.engine}; ${a.solvent === "water" ? "implicit water" : "gas phase"}; vertical N, N+1, N-1 at the given geometry`;
  const lines = fukuiRows(a).map(r => [r.n, r.el, r.f_plus, r.f_zero, r.f_minus].join(","));
  return [head, "atom,element,f_plus,f_zero,f_minus", ...lines].join("\n") + "\n";
}

/** The width of the bar of a value on the common signed scale of the table (0 to 100 %). @param {number} v @param {number} max */
export const barPct = (v, max) => (max > 0 ? Math.min(100, Math.round(Math.abs(v) / max * 100)) : 0);

/** @param {Answer} a */
function tableHtml(a) {
  const rows = fukuiRows(a);
  let max = 1e-12;
  for (const r of rows) for (const c of COLS) max = Math.max(max, Math.abs(r[c]));
  const cell = (/** @type {number} */ v) => `<td class="fk-v ${v < 0 ? "fk-neg" : "fk-pos"}"><span class="fk-bar" style="width:${barPct(v, max)}%"></span><span class="fk-t">${num(v)}</span></td>`;
  return `<table class="fk-table"><caption class="sr-only">${esc(I18N.t("draw.fukui.table"))}</caption><thead><tr>`
    + `<th scope="col">${esc(I18N.t("draw.fukui.atom"))}</th><th scope="col" title="${esc(I18N.t("draw.fukui.plus.title"))}">f\u207A</th>`
    + `<th scope="col" title="${esc(I18N.t("draw.fukui.zero.title"))}">f\u2070</th><th scope="col" title="${esc(I18N.t("draw.fukui.minus.title"))}">f\u207B</th></tr></thead><tbody>`
    + rows.map(r => `<tr><th scope="row">${esc(r.el)}${r.n}</th>${cell(r.f_plus)}${cell(r.f_zero)}${cell(r.f_minus)}</tr>`).join("") + "</tbody></table>";
}

/** The map of the structure with the choice of the column (no recomputation: the numbers are the ones of the answer). @param {HTMLElement} box @param {NonNullable<ReturnType<typeof parseMol>>} mol @param {Answer} a */
function drawMap(box, mol, a) {
  const show = (/** @type {typeof COLS[number]} */ c) => {
    const v = a.atoms.map(x => x[c]), m = mapSvg(mol, v, (i, x) => `${a.atoms[i].el}${i + 1}: ${num(x)}`);
    const sw = [-1, -0.5, 0, 0.5, 1].map(t => `<span class="fk-sw" style="background:${mapColor(t * m.max, m.max)}"></span>`).join("");
    box.querySelector(".fk-mapbody")?.remove();
    const body = document.createElement("div"); body.className = "fk-mapbody";
    const inner = m.svg + `<p class="fk-legend sm">\u2212${m.max.toFixed(3)} ${sw} +${m.max.toFixed(3)} <span class="muted">${esc(I18N.t("draw.fukui.legend"))}</span></p>`;
    body.innerHTML = inner;
    box.appendChild(body);
  };
  const pick = `<fieldset class="fk-pick"><legend class="sr-only">${esc(I18N.t("draw.fukui.mapOf"))}</legend>`
    + COLS.map((c, i) => `<label><input type="radio" name="fk-col" value="${c}"${i ? "" : " checked"}> ${["f\u207A", "f\u2070", "f\u207B"][i]}</label>`).join(" ") + "</fieldset>";
  box.innerHTML = pick;
  box.querySelectorAll("input[name=fk-col]").forEach(r => r.addEventListener("change", () => show(/** @type {typeof COLS[number]} */ (/** @type {HTMLInputElement} */ (r).value))));
  show("f_plus");
}

/** @type {HTMLDialogElement | null} */ let dlg = null;
/** @type {Answer | null} */ let last = null;

function build() {
  const d = document.createElement("dialog");
  d.id = "fkdlg"; d.setAttribute("aria-labelledby", "fk-h");
  const html = `<h3 id="fk-h">${esc(I18N.t("draw.fukui.heading"))}</h3>`
    + `<p class="muted sm">${esc(I18N.t("draw.fukui.intro"))}</p>`
    + `<p class="fk-row"><label>${esc(I18N.t("draw.fukui.file"))} <input type="file" id="fk-file" accept=".sdf,.mol,.sd,chemical/x-mdl-sdfile,chemical/x-mdl-molfile"></label>`
    + ` <label><input type="checkbox" id="fk-water"> ${esc(I18N.t("draw.fukui.water"))}</label></p>`
    + `<p class="fk-row"><button type="button" id="fk-run" disabled>${esc(I18N.t("draw.fukui.run"))}</button> <button type="button" id="fk-cancel" hidden>${esc(I18N.t("draw.fukui.cancel"))}</button></p>`
    + `<p id="fk-status" class="sm" role="status" aria-live="polite"></p><div id="fk-map"></div><div id="fk-out" class="fk-scroll"></div>`
    + `<p id="fk-meta" class="muted sm"></p><p class="muted sm">${esc(I18N.t("draw.fukui.limits"))}</p>`
    + `<p class="fk-row"><button type="button" id="fk-csv" hidden>${esc(I18N.t("draw.fukui.csv"))}</button> <button type="button" id="fk-close">${esc(I18N.t("draw.fukui.close"))}</button></p>`;
  d.innerHTML = html;
  document.body.appendChild(d);
  const $ = (/** @type {string} */ s) => /** @type {HTMLElement} */ (d.querySelector(s));
  const status = (/** @type {string} */ t) => { $("#fk-status").textContent = t; };
  const file = /** @type {HTMLInputElement} */ ($("#fk-file")), run = /** @type {HTMLButtonElement} */ ($("#fk-run"));
  /** @type {string} */ let text = "";
  const clear = () => { last = null; $("#fk-map").replaceChildren(); $("#fk-out").replaceChildren(); $("#fk-meta").textContent = ""; $("#fk-csv").hidden = true; };
  file.onchange = async () => {                 // a new record (or a changed phase) makes the shown numbers stale: they go away
    cancelFukui(); clear(); status(""); const f = file.files && file.files[0];
    text = f ? await f.text() : ""; run.disabled = !text;
  };
  /** @type {HTMLInputElement} */ ($("#fk-water")).onchange = () => { cancelFukui(); clear(); status(""); };
  run.onclick = async () => {
    clear(); const mine = text; run.disabled = true; $("#fk-cancel").hidden = false; status(I18N.t("draw.fukui.running"));
    const o = await fukuiFixed(mine, { water: /** @type {HTMLInputElement} */ ($("#fk-water")).checked });
    $("#fk-cancel").hidden = true; run.disabled = !text;
    if ("stale" in o) { status(I18N.t("draw.fukui.cancelled")); return; }
    if (o.ok !== true) { status(I18N.t(o.key, o.params)); return; }
    const a = /** @type {Answer} */ (JSON.parse(o.text)); last = a;
    status(I18N.t("draw.fukui.done", { n: a.atoms.length }));
    $("#fk-out").innerHTML = tableHtml(a);
    const mol = parseMol(mine);
    if (mol && mol.atoms.length === a.atoms.length) drawMap($("#fk-map"), mol, a);
    $("#fk-meta").textContent = I18N.t(a.solvent === "water" ? "draw.fukui.metaWater" : "draw.fukui.metaGas", { method: a.method, engine: a.engine });
    $("#fk-csv").hidden = false;
  };
  $("#fk-cancel").onclick = () => cancelFukui();
  $("#fk-csv").onclick = () => {
    if (!last) return;
    const u = URL.createObjectURL(new Blob([fukuiCsv(last)], { type: "text/csv" }));
    const l = document.createElement("a"); l.href = u; l.download = "fukui-indices.csv"; l.click(); setTimeout(() => URL.revokeObjectURL(u), 1000);
  };
  const close = () => { cancelFukui(); d.close(); };
  $("#fk-close").onclick = close;
  d.addEventListener("cancel", () => cancelFukui());
  return d;
}

/** Opens the dialog (built on first use). */
export function openFukui() {
  dlg = dlg || build();
  if (!dlg.open) dlg.showModal();
}
