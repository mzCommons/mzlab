// @ts-check
"use strict";
// Charge deconvolution of a high-resolution spectrum panel (right click «Deconvolve charges»): the engine's `spec-deconv/1` (the library .wasm `spec_deconv` on the
// site, the `specdeconv` op in the app, `mzlab-cli spectrum get --deconvolve`) shown as a table under the panel header: one row per isotope cluster (monoisotopic
// m/z, charge, neutral mass, intensity, peaks, score). Nothing is computed here. A click on a row zooms on the cluster; «Labels» writes «z=2 · M …» notes on
// the spectrum (ordinary notes: undo, delete); the CSV is the engine's (`"format":"csv"`). Loaded on first use (spettro.js); window.SPECDC. State in p._dc.
const dcT = (/** @type {string} */ k, /** @type {any} */ o) => I18N.t(k, o);
const DC_APP = /Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/";
/** The engine's answer to one request, as text. @param {string} request @returns {Promise<string>} */
async function dcText(request) {
  if (/** @type {any} */ (window).MZLAB_DESKTOP) {
    const r = await fetch(DC_APP + "rpc", { method: "POST", body: JSON.stringify({ op: "specdeconv", request }) }), x = await r.text();
    if (r.status !== 200) { let j = null; try { j = JSON.parse(x); } catch (_) { /* plain text */ } throw j ? I18N.err(j) : new Error(x); }
    return x;
  }
  return (await LIB.call("specdeconv", { request })).text;
}
/** The request for the spectrum the panel shows (its first file: raw intensities, not the relative ones), with the polarity of that file; `prof`: with its profile line too (the answer then has `resolution`). @param {any} p @param {boolean} csv @param {boolean} [prof] */
function dcRequest(p, csv, prof) {
  const x = p._a.data[0], d = x.d, pol = x.f && x.f.polarity === "negative" ? "neg" : "pos";
  const y = Array.prototype.map.call(d.y0 || d.y, (/** @type {number} */ v) => (v > 0 ? v : 0));
  const line = prof && d.pmz && d.pmz.length === d.py.length ? `,"pmz":[${Array.prototype.join.call(d.pmz, ",")}],"py":[${Array.prototype.join.call(d.py, ",")}]` : "";
  return `{"mz":[${Array.prototype.join.call(d.mz, ",")}],"y":[${y.join(",")}]${line},"mode":"hr","polarity":"${pol}"${csv ? ',"format":"csv"' : ""}}`;
}
/** The table of the answer. @param {any} v spec-deconv/1 */
function dcTable(v) {
  const head = ["dc.c.mono", "dc.c.z", "dc.c.mass", "dc.c.int", "dc.c.n", "dc.c.score"].map(k => h`<th scope="col">${dcT(k, null)}</th>`).join("");
  const rows = v.clusters.map((/** @type {any} */ c, /** @type {number} */ i) => h`<tr tabindex="0" data-i="${i}"><td class="num">${I18N.num(c.mono_mz, 5)}</td><td class="num">${c.charge}</td><td class="num">${I18N.num(c.neutral_mass, 5)}</td><td class="num">${I18N.num(c.intensity, 0)}</td><td class="num">${c.n_peaks}</td><td class="num">${I18N.num(c.score, 3)}</td></tr>`).join("");
  return h`<div class="tp-facts"><b>${dcT("dc.facts", { n: v.n_clusters, peaks: v.n_peaks, left: v.unassigned })}</b></div><div class="tp-sc" tabindex="0" role="region" aria-label="${dcT("dc.title", null)}"><table><caption class="sr-only">${dcT("dc.title", null)}</caption>
    <thead><tr>${raw(head)}</tr></thead><tbody>${raw(rows)}</tbody></table></div>`;
}
/** @param {any} p @param {boolean} back */
function dcClose(p, back) { const s = p._dc; if (!s || !s.pop) return; s.pop.remove(); s.pop = null; if (back) p.el.focus({ preventScroll: true }); }
/** The notes «z=2 · M …» on the monoisotopic peaks (one undo step), or off again. @param {any} p */
function dcLabels(p) {
  const v = p._dc && p._dc.v; if (!v) return;
  const on = p.anns.some((/** @type {any} */ a) => a.dc);
  COMMANDS.run("spec.annotation", p, () => {
    p.anns = p.anns.filter((/** @type {any} */ a) => !a.dc);
    if (!on) v.clusters.forEach((/** @type {any} */ c) => p.anns.push({ x: c.mono_mz, text: dcT("dc.label", { z: c.charge, m: I18N.num(c.neutral_mass, 4) }), dc: true }));
  });
  /** @type {(p: any) => any} */ (/** @type {unknown} */ (draw))(p);
}
/** Opens the table (a second call closes it). @param {any} p */
async function dcOpen(p) {
  const s = p._dc || (p._dc = { pop: null, v: null }); if (s.pop) { dcClose(p, true); return; }
  if (!p._a || !p._a.data || !p._a.data[0]) return;
  const pop = document.createElement("div"); pop.className = "sp-pop tp-pop it-pop"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", dcT("dc.title", null));
  pop.innerHTML = h`<div class="it-body muted">${dcT("dc.wait", null)}</div>
    <div class="tp-ft"><button type="button" class="bt" data-f="lbl" title="${dcT("dc.labels.tip", null)}">${dcT("dc.labels", null)}</button><button type="button" class="bt" data-f="csv">${dcT("tabp.csv", null)}</button><button type="button" class="bt" data-f="no">${dcT("tabp.close", null)}</button><span class="sm it-msg" role="status" aria-live="polite"></span></div>`;
  p.el.appendChild(pop); s.pop = pop; s.v = null; window.CLOSABLE?.add(pop, () => dcClose(p, true), p.el);
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="no"]')).onclick = () => dcClose(p, true);
  const pr = p.el.getBoundingClientRect(), hd = p.el.querySelector(".hd"), hb = hd ? hd.getBoundingClientRect().bottom : pr.top;
  pop.style.left = "6px"; pop.style.top = hb - pr.top + 4 + "px";
  const body = /** @type {HTMLElement} */ (pop.querySelector(".it-body")), msg = /** @type {HTMLElement} */ (pop.querySelector(".it-msg"));
  const fail = (/** @type {any} */ e) => { msg.textContent = String((e && e.message) || e); };
  // the answer is kept only if this pop-up is still the open one (closed or reopened while the engine worked: dropped)
  try { const v = JSON.parse(await dcText(dcRequest(p, false))); if (s.pop !== pop) return; s.v = v; body.classList.remove("muted"); body.innerHTML = dcTable(v); } catch (e) { if (s.pop !== pop) return; body.textContent = ""; fail(e); }
  const zoom = (/** @type {HTMLElement} */ tr) => {
    const c = s.v && s.v.clusters[+(tr.dataset.i || 0)]; if (!c) return;
    const last = c.peaks[c.peaks.length - 1].mz, w = 1 / c.charge;
    pushZh(p); p.zoom = [c.mono_mz - w, last + w]; p.zoomY = null; /** @type {(p: any) => any} */ (/** @type {unknown} */ (draw))(p);
  };
  const row = (/** @type {Event} */ e) => /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("tr[data-i]"));
  pop.addEventListener("click", e => { const tr = row(e); if (tr) zoom(tr); });
  pop.addEventListener("keydown", e => { const tr = row(e); if (tr && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); zoom(tr); } });
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="lbl"]')).onclick = () => dcLabels(p);
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="csv"]')).onclick = () => { dcText(dcRequest(p, true)).then(t => dl(plotName(p) + "_" + dcT("dc.file", null) + ".csv", "﻿" + t, "text/csv;charset=utf-8", false)).catch(fail); };
  /** @type {HTMLElement} */ (pop.querySelector('[data-f="no"]')).focus();
}
/** @type {Map<string, { z: Map<string, number>, r: Map<string, number> } | null>} the label fields of the spectra seen (null while the engine works), by spectrum */
const dcMemo = new Map();
/**
 * Charge and resolving power per peak, for the label fields: from the same answer as the table (`clusters`, `resolution`), asked once per spectrum; null until it
 * arrives (the panel is drawn again then). A charge the instrument wrote for the peak (`MS:1000516`, 0 = none) goes before the computed one. A refused or failed request gives empty maps. Keys are the peak m/z to 5 decimals. @param {any} p
 */
function dcFields(p) {
  const d = p._a.data[0].d; let sum = 0; for (let i = 0; i < d.y.length; i++) sum += d.y[i];
  const key = [d.mz.length, d.mz[0], d.mz[d.mz.length - 1], sum, d.pmz ? d.pmz.length : 0].join("|");
  if (dcMemo.has(key)) return dcMemo.get(key) || null;
  dcMemo.set(key, null); if (dcMemo.size > 20) dcMemo.delete(/** @type {string} */ (dcMemo.keys().next().value));
  const own = d.scan?.extra?.find((/** @type {any} */ x) => x.cv === "MS:1000516")?.values || [];
  const z = new Map(), r = new Map(), done = () => { dcMemo.set(key, { z, r }); own.forEach((/** @type {number} */ c, /** @type {number} */ i) => { if (c) z.set(d.mz[i].toFixed(5), Math.abs(c)); }); /** @type {(p: any) => any} */ (/** @type {unknown} */ (draw))(p); };
  dcText(dcRequest(p, false, true)).then(t => {
    const v = JSON.parse(t);
    for (const c of v.clusters) for (const k of c.peaks) z.set(k.mz.toFixed(5), c.charge);
    for (const x of v.resolution || []) r.set(x.mz.toFixed(5), x.r);
  }).catch(() => {}).then(done);
  return null;
}
const SPECDC = { open: dcOpen, close: dcClose, request: dcRequest, fields: dcFields };
/** @type {any} */ (window).SPECDC = SPECDC;
