// @ts-check
"use strict";
// The table of the isotope comparison drawn on a spectrum panel (right-click «Isotope comparison table»): one row per theoretical stick with the observed
// peak and the differences, the peaks no stick explains, the scale and the score. Every number is the engine's answer the overlay keeps (p._isoFit,
// iso-overlay.js): nothing is computed here. A click on a row zooms on that stick. CSV, workbook and figure are the engine's (`format` of the same request).
// Loaded on first use (spettro.js); window.ISOTAB. State per panel in p._it.
const isotT = (/** @type {string} */ k, /** @type {any} */ o) => I18N.t(k, o);
const isotN = (/** @type {number | null} */ v, /** @type {number} */ n) => (v == null ? "" : I18N.num(v, n));
const isotS = (/** @type {number | null} */ v, /** @type {number} */ n) => (v == null ? "" : (v >= 0 ? "+" : "−") + I18N.num(Math.abs(v), n));
const isotHr = (/** @type {any} */ fit) => fit.params.some((/** @type {any} */ q) => q.name === "mode" && q.value === "hr");
/** The answers of the panel, or null when no comparison is drawn. @param {any} p */
const isotList = p => (p.iso && !p.iso.only && p._isoFit && p._isoFit.val && p._isoFit.val.length ? p._isoFit.val : null);
/** The table of one answer. @param {any} q { ad, fit } @param {number} i its place in the list */
function isotOne(q, i) {
  const fit = q.fit, hr = isotHr(fit), dm = hr ? 4 : 2, s = fit.score;
  const head = [isotT("iso.tab.c.stick"), isotT("iso.tab.c.theo"), isotT("iso.tab.c.obs"), isotT(hr ? "iso.tab.c.ppm" : "iso.tab.c.da"), isotT("iso.tab.c.rt"), isotT("iso.tab.c.ro"), isotT("iso.tab.c.dr")];
  const rows = fit.sticks.map((/** @type {any} */ k) => h`<tr tabindex="0" data-a="${i}" data-mz="${k.mz_theo}"${raw(k.found ? "" : ' class="muted"')}><th scope="row">${k.off ? "M+" + k.off : "M"}</th><td class="num">${isotN(k.mz_theo, dm)}</td>
    <td class="num">${k.found ? isotN(k.mz_obs, dm) : isotT("hr.iso.notFound")}</td><td class="num">${hr ? isotS(k.d_mz_ppm, 1) : isotS(k.d_mz_da, 2)}</td><td class="num">${isotN(k.rel_theo, 1)}</td><td class="num">${isotN(k.rel_obs, 1)}</td><td class="num">${isotS(k.d_rel, 1)}</td></tr>`);
  const rest = fit.unexplained.map((/** @type {any} */ u) => h`<tr tabindex="0" data-a="${i}" data-mz="${u.mz}" class="muted"><th scope="row">${isotT("iso.tab.unexplained")}</th><td></td><td class="num">${isotN(u.mz, dm)}</td><td></td><td></td><td class="num">${isotN(u.rel, 1)}</td><td></td></tr>`);
  const how = isotT("iso.fit.scale." + (fit.scale.how === "window_top" ? "top" : fit.scale.how), null);
  const facts = isotT("iso.tab.facts", { formula: fit.formula, adduct: fit.adduct, score: isotN(s.value, 2), mass: s.mass == null ? "–" : isotN(s.mass, 2), intensity: s.intensity == null ? "–" : isotN(s.intensity, 2), found: s.found, sticks: s.sticks, scale: how });
  return h`<div class="tp-facts"><b>${facts}</b></div><div class="tp-sc" tabindex="0" role="region" aria-label="${isotT("iso.tab.title")}"><table><caption class="sr-only">${isotT("iso.tab.title")} ${fit.formula} ${fit.adduct}</caption>
    <thead><tr>${raw(head.map(x => h`<th scope="col">${x}</th>`).join(""))}</tr></thead><tbody>${raw(rows.join("") + rest.join(""))}</tbody></table></div>`;
}
/** @param {any} p */
function isotRender(p) {
  const pop = p._it && p._it.pop, list = isotList(p); if (!pop) return;
  if (!list) { isotClose(p, false); return; }
  /** @type {HTMLElement} */ (pop.querySelector(".it-body")).innerHTML = list.map(isotOne).join("");
}
/** @param {any} p @param {boolean} back focus goes back to the panel */
function isotClose(p, back) {
  const s = p._it; if (!s || !s.pop) return;
  s.pop.remove(); s.pop = null; if (back) p.el.focus({ preventScroll: true });
}
/** Zooms on one stick: a few peak widths at high resolution, three units at unit resolution (one undo step). @param {any} p @param {HTMLElement} tr */
async function isotZoom(p, tr) {
  const list = isotList(p), q = list && list[+(tr.dataset.a || 0)], mz = +(tr.dataset.mz || 0); if (!q || !(mz > 0)) return;
  const w = isotHr(q.fit) ? 0.1 : 1.5;
  pushZh(p); p.zoom = [mz - w, mz + w]; p.zoomY = null;
  await /** @type {(p: any) => any} */ (/** @type {unknown} */ (draw))(p);
  const again = p._it && p._it.pop && p._it.pop.querySelector(`tr[data-a="${tr.dataset.a}"][data-mz="${tr.dataset.mz}"]`); if (again) again.focus({ preventScroll: true });   // the drawing rebuilt the rows
}
/** The request drawn for each ion, with `format` and `label` (file · retention time) added. @param {any} p @param {string} format */
function isotReqs(p, format) {
  const x = p._a.data[0], rt = /** @type {HTMLElement | null} */ (p.el.querySelector(".rtl"));
  const label = [String((x.f && x.f.label) || ""), rt ? String(rt.textContent).trim() : ""].filter(Boolean).join(" · ");
  return p._isoFit.asked.map((/** @type {string} */ r) => `${r.slice(0, -1)},"format":"${format}","label":${JSON.stringify(label)}}`);
}
/** The CSV of the comparison as the engine writes it: one table per ion, a blank line between two. @param {any} p */
async function isotCsv(p) {
  if (!isotList(p)) return null;
  const out = [];
  for (const r of isotReqs(p, "csv")) out.push(await ISOOVER.text(r));
  return out.join("\n");
}
/** Downloads the engine's workbook (`xlsx`) or figure (`svg`), one file per ion drawn, named after the adduct when they are several; false when no comparison is drawn. @param {any} p @param {"xlsx" | "svg"} format */
async function isotFile(p, format) {
  const list = isotList(p); if (!list) return false;
  const name = plotName(p) + "_" + isotT("iso.tab.file", null), ions = list.map((/** @type {any} */ q) => String(q.fit.adduct).replace(/[^\w+-]/g, "")), reqs = isotReqs(p, format);
  const files = []; for (const r of reqs) files.push(await ISOOVER.bytes(r));       // all of them before the first save: the panel may change in between
  for (const [i, b] of files.entries()) await dl(`${name}${files.length > 1 ? "_" + ions[i] : ""}.${format}`, b, format === "svg" ? "image/svg+xml" : "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", false);
  return true;
}
/** Downloads the CSV, named like the other downloads of the panel; false when no comparison is drawn. @param {any} p */
async function isotSave(p) {
  const t = await isotCsv(p); if (t == null) return false;
  await dl(plotName(p) + "_" + isotT("iso.tab.file", null) + ".csv", "﻿" + t, "text/csv;charset=utf-8", false);
  return true;
}
/** Opens the table under the header of the panel (a second call closes it). @param {any} p */
function isotOpen(p) {
  const s = p._it || (p._it = { pop: null }); if (s.pop) { isotClose(p, true); return; }
  if (!isotList(p)) return;
  const pop = document.createElement("div"); pop.className = "sp-pop tp-pop it-pop"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", isotT("iso.tab.title", null));
  pop.innerHTML = h`<div class="it-body"></div><div class="sm muted">${isotT("iso.tab.hint")}</div>
    <div class="tp-ft"><button type="button" class="bt" data-f="csv">${isotT("tabp.csv")}</button><button type="button" class="bt" data-f="xlsx" title="${isotT("iso.tab.xlsxTip")}">Excel</button><button type="button" class="bt" data-f="no">${isotT("tabp.close")}</button><span class="sm it-msg" role="status" aria-live="polite"></span></div>`;
  p.el.appendChild(pop); s.pop = pop;
  const pr = p.el.getBoundingClientRect(), hd = p.el.querySelector(".hd"), hb = hd ? hd.getBoundingClientRect().bottom : pr.top;
  pop.style.left = "6px"; pop.style.top = hb - pr.top + 4 + "px";
  const row = (/** @type {Event} */ e) => /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("tr[data-mz]"));
  pop.addEventListener("click", e => { const tr = row(e); if (tr) isotZoom(p, tr); });
  pop.addEventListener("keydown", e => {
    const tr = row(e); if (tr && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); isotZoom(p, tr); }
  });
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="csv"]')).onclick = () => { isotSave(p).catch(e => { /** @type {HTMLElement} */ (pop.querySelector(".it-msg")).textContent = String(e && e.message || e); }); };
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="xlsx"]')).onclick = () => { isotFile(p, "xlsx").catch(e => { /** @type {HTMLElement} */ (pop.querySelector(".it-msg")).textContent = String(e && e.message || e); }); };
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="no"]')).onclick = () => isotClose(p, true);
  isotRender(p);
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="csv"]')).focus();
}
/** After every drawing: the open table follows the comparison; without a comparison it closes. @param {any} p */
function isotSync(p) { if (p._it && p._it.pop) isotRender(p); }
// Esc closes the open table before it takes the pattern away (azioni-esc.js: lower number first, the pattern is 60)
ESC.registra({ id: "isotab", prio: 26, aperto: () => E.panels.some((/** @type {any} */ p) => p._it && p._it.pop && p.el.isConnected), chiudi: () => { for (const p of E.panels) if (p._it && p._it.pop) isotClose(p, true); } });
const ISOTAB = { open: isotOpen, close: isotClose, sync: isotSync, save: isotSave, csv: isotCsv, file: isotFile };
/** @type {any} */ (window).ISOTAB = ISOTAB;
