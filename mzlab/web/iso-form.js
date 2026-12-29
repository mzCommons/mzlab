// @ts-check
"use strict";
// The one form of the isotope pattern of a formula over a spectrum (p.iso), at unit and at high resolution: «Isotope pattern of formula…» of the right-click
// menu opens it as a small window at the click, «Formulas → Isotope simulation» of the Bench shows it in the drawer. Both write the same state through
// ISOOVER.set (iso-overlay.js). Formula or name of the lists, adduct (default: the one of the polarity of the file), view, and under «More» several adducts,
// and at high resolution the style, the peak width and the charge distribution. Loaded on first use (spettro.js, banco.js); window.ISOFORM.
const ISOFORM_AD = ["[M+H]+", "[M+Na]+", "[M+NH4]+", "[M+K]+", "[M]+", "[M-H]-", "[M]-"];
const isoFormT = (/** @type {string} */ k, /** @type {any} */ o = undefined) => I18N.t(k, o);
/** One adduct row: the adduct, its share and (after the first) its remove button. @param {string} a @param {number} c @param {number} k @param {string[]} list */
function isoFormAdRow(a, c, k, list) {
  const L = isoFormT("lib.col.adduct");
  return `<div class="row hri-ad"><label>${k ? "" : L} <select data-ad aria-label="${L}">${list.map(x => `<option${x === a ? " selected" : ""}>${EH(x)}</option>`).join("")}</select></label>`
    + `<label>${isoFormT("bn.iso.conc")} <input data-conc data-num="0:1000" value="${c}" style="width:56px"></label>`
    + (k ? `<button type="button" data-delad aria-label="${isoFormT("bn.iso.delAd")}" title="${isoFormT("bn.iso.delAd")}">×</button>` : "") + `</div>`;
}
/** The HTML of the form for the pattern `iso` (the one drawn, or the last one of the panel). @param {any} iso @param {boolean} hr @param {string[]} list */
function isoFormHtml(iso, hr, list) {
  const T = isoFormT, fw = iso.fw || {}, cd = iso.cd || {}, adds = iso.adds && iso.adds.length ? iso.adds : [{ ad: iso.ad || list[0], c: 100 }];
  const sel = (/** @type {string} */ k, /** @type {string[][]} */ opts, /** @type {any} */ cur, /** @type {string} */ aria = "") => `<select data-k="${k}"${aria ? ` aria-label="${aria}"` : ""}>${opts.map(([v, l]) => `<option value="${v}"${String(cur) === String(v) ? " selected" : ""}>${l}</option>`).join("")}</select>`;
  const hrOnly = hr ? `<h2>${T("bn.iso.output")}</h2>
      <div class="row"><label>${sel("st", [["centroidi", T("bn.iso.sticks")], ["profilo", T("bn.iso.profile")]], iso.style === "profilo" ? "profilo" : "centroidi", T("bn.iso.output"))}</label><label title="${T("bn.iso.ptsTitle")}">${T("bn.iso.pts")} <input data-k="pts" data-num="3: i" value="${iso.pts || 10}" style="width:36px"></label></div>
      <h2>${T("bn.iso.resolution")}</h2>
      <div class="row"><label>${sel("rm", [["R", T("bn.iso.rm.R")], ["da", T("bn.iso.rm.da")], ["ppm", T("bn.iso.rm.ppm")]], fw.mode || "R", T("bn.iso.resolution"))} <input data-k="r" aria-label="${T("bn.iso.resValue")}" data-num=">0 v" placeholder="${T("bn.iso.auto")}" value="${fw.v != null ? fw.v : iso.R != null ? iso.R : ""}" style="width:72px"></label>
        <label title="${T("bn.iso.defTitle")}">${T("bn.iso.defAs")} ${sel("df", [["fwhm", T("bn.iso.fwhm")], ["10", T("bn.iso.v10")], ["5", T("bn.iso.v5")]], iso.def || "fwhm")}</label></div>
      <h2>${T("bn.iso.cd")}</h2>
      <div class="row"><label title="${T("bn.iso.cdTitle")}">${T("bn.iso.z0")} <input data-k="z0" data-num="1:60 v" value="${cd.z0 ?? ""}" placeholder="1" style="width:52px"></label><label>${T("bn.iso.hw")} <input data-k="hw" data-num="0:60 v" value="${cd.hw ?? ""}" placeholder="0" style="width:52px"></label></div>
      <div class="muted sm">${T("bn.iso.hint")}</div>` : "";
  const open = (iso.adds && iso.adds.length) || iso.cd || iso.fw || iso.R != null || iso.style === "profilo";
  return `<div class="muted">${T("bn.iso.note")}</div>
      <div class="row"><label>${T("bn.iso.formula")} <input data-k="f" placeholder="C13H24N4O3S" title="${T("bn.iso.formulaTip")}" value="${iso.formula ? EH(iso.formula) : ""}" style="width:150px" autocomplete="off"></label></div>
      <div data-k="ads">${adds.map((/** @type {any} */ a, /** @type {number} */ k) => isoFormAdRow(a.ad, a.c == null ? 100 : a.c, k, list)).join("")}</div>
      <div class="row"><label>${T("bn.iso.view")} ${sel("view", [["overlay", T("bn.iso.viewOver")], ["mirror", T("bn.iso.viewMirror")]], iso.view === "mirror" ? "mirror" : "overlay")}</label></div>
      <details class="isomore"${open ? " open" : ""}><summary>${T("bn.iso.more")}</summary>
      <div class="row"><button type="button" data-k="addad">${T("bn.iso.addAd")}</button></div>${hrOnly}</details>
      <div class="row"><button type="button" data-k="go" class="go" title="${T("bn.iso.overTitle")}">${T("bn.iso.over")}</button><button type="button" data-k="new" title="${T("bn.iso.newTitle")}">${T("bn.iso.new")}</button>${hr ? `<button type="button" data-k="rep" title="${T("bn.iso.repTitle")}">${T("bn.iso.rep")}</button>` : ""}<button type="button" data-k="off">${T("lib.remove")}</button></div>
      <div data-k="msg" role="status" class="isomsg sm"></div>`;
}
/** The formula and the adduct a text of the formula field means: a compound with that name, or what the reader (`read/1`, kind formula) makes of «formula [adduct]»,
 *  «formula+Na» or a formula with its charge (C10H14N+: the ion as it is). The adduct is undefined when the text names none. @param {string} v */
async function isoFormIon(v) {
  await loadScript("liste-nomi.js");
  const nm = await LISTENOMI.one(v).catch((/** @type {Bag} */ e) => { if (e.key) throw e; return null; });
  if (nm && nm.offset_da == null) return { formula: nm.formula, ad: nm.adduct || undefined };
  const a = await (await fetch("api/read", { method: "POST", body: JSON.stringify({ text: MOLUI.formulaInput(v), want: ["formula"] }) })).json();
  const r = (a.readings || []).find((/** @type {Bag} */ x) => x.kind === "formula");
  if (!r) throw new Error(a.error ? I18N.t(a.error.key, a.error.params) : I18N.t("err.read.unreadable", { text: v }));
  return { formula: r.formula, ad: r.adduct || (r.polarity ? (r.polarity > 0 ? "[M]+" : "[M]-") : undefined) };
}
/** A notice inside the form (a modal window covers the notices of the page). @param {HTMLElement} b @param {string} t */
function isoFormSay(b, t) { const m = b.querySelector("[data-k=msg]"); if (m) m.textContent = t; }
/** The pattern the form describes, or null with a notice in the form. @param {HTMLElement} b @param {boolean} hr */
async function isoFormRead(b, hr) {
  const q = (/** @type {string} */ k) => /** @type {HTMLInputElement} */ (b.querySelector(`[data-k=${k}]`)), txt = q("f").value.trim();
  if (!txt) { isoFormSay(b, isoFormT("bn.iso.typeFormula")); return null; }
  let ion; try { ion = await isoFormIon(txt); } catch (e_) { isoFormSay(b, isoFormT("bn.iso.failed", { message: /** @type {any} */ (e_).message })); return null; }
  const ads = [...b.querySelectorAll(".hri-ad")].map(w => ({ ad: /** @type {HTMLSelectElement} */ (w.querySelector("[data-ad]")).value, c: Math.max(0, numIt(/** @type {HTMLInputElement} */ (w.querySelector("[data-conc]")).value) || 0) })).filter(a => a.c > 0);
  if (!ads.length) { isoFormSay(b, isoFormT("bn.iso.noSeries")); return null; }
  if (ion.ad) ads[0].ad = ion.ad;                                        // an adduct (or a charge) written with the formula wins over the chooser
  /** @type {any} */ const o = { formula: ion.formula, ad: ads[0].ad, view: q("view").value };
  if (ads.length > 1 || ads[0].c !== 100) o.adds = ads;
  if (!hr) return o;
  o.style = q("st").value; o.def = q("df").value; o.pts = Math.max(3, parseInt(q("pts").value) || 10);
  const z0 = numIt(q("z0").value), hw = numIt(q("hw").value);
  if (z0 > 0 && (z0 > 1 || hw > 0)) o.cd = { z0, hw: hw > 0 ? hw : 0 };
  const mode = q("rm").value, rv = q("r").value.trim().replace(",", "."), x = parseFloat(rv);
  if (rv !== "" && x >= 0) { if (mode === "R") o.R = x; else if (x > 0) o.fw = { mode, v: x }; }
  return o;
}
/** Draws the pattern `o` on the spectrum panel: over the spectrum through the engine's comparison (iso-overlay.js, a charge distribution included);
 *  «Replace» is still the simulation of hr.js. Throws what the engine refuses. @param {any} sp @param {any} o @param {boolean} only */
async function isoFormApply(sp, o, only) {
  sp.isoLast = o;
  if (!only) { await loadScript("iso-overlay.js"); await ISOOVER.set(sp, { ...o, only: false }); return true; }
  const pat = await HR.isoPat(o, 0);
  COMMANDS.run("spec.isotopes", sp, () => { sp.iso = { ...o, only: !!only }; sp.zoom = [pat[0].mz - 4, pat[pat.length - 1].mz + 4]; });
  /** @type {(p: any) => any} */ (/** @type {unknown} */ (draw))(sp); return true;
}
/** The pattern in a new panel under the others, on the same scans. @param {any} sp @param {any} o */
async function isoFormNew(sp, o) {
  const n = addPanel("spec", { tab: sp.tab, k: sp.k, level: sp.level, r0: sp.r0, r1: sp.r1, filt: sp.filt || null, title: PT.isosim, link: null, x: 0, y: E.panels.reduce((/** @type {number} */ m, /** @type {any} */ q) => Math.max(m, q.y + q.h + pnlGap()), 0), w: hostWidth(), h: 300, full: true });
  relayout(); fitHost(); const ok = await isoFormApply(n, o, false); setActive(n); n.el.scrollIntoView({ block: "center", behavior: FRAME.behavior() }); uiSave();
  return ok;
}
/** Fills `b` with the form for the spectrum panel `sp` (null: the buttons ask for one). `done` runs after a pattern was drawn or removed; `ids` (the
 *  drawer: "hri-") gives every control an id and shows «More» open. @param {HTMLElement} b @param {any} sp @param {() => void} [done] @param {string} [ids] */
function isoFormRender(b, sp, done, ids) {
  const hr = !!(sp && sp._a && sp._a.hrp), iso = (sp && (sp.iso || sp.isoLast)) || {}, files = sp && sp._a && sp._a.data ? sp._a.data.map((/** @type {any} */ x) => x.f) : undefined;
  const def = iso.ad || defAdduct(files), list = [...new Set([def, ...(iso.adds || []).map((/** @type {any} */ a) => a.ad), ...ISOFORM_AD])];
  b.innerHTML = isoFormHtml({ ...iso, ad: def }, hr, list);
  if (ids) { b.querySelectorAll("[data-k]").forEach(x => { x.id = ids + /** @type {HTMLElement} */ (x).dataset.k; }); /** @type {HTMLDetailsElement} */ (b.querySelector("details")).open = true; }
  const q = (/** @type {string} */ k) => /** @type {HTMLInputElement} */ (b.querySelector(`[data-k=${k}]`));
  const wire = () => b.querySelectorAll("[data-delad]").forEach(x => { /** @type {HTMLElement} */ (x).onclick = () => { /** @type {HTMLElement} */ (x.closest(".hri-ad")).remove(); }; });
  wire();
  q("addad").onclick = () => {
    const rows = b.querySelectorAll(".hri-ad"); if (rows.length >= 4) return;
    const used = [...rows].map(r => /** @type {HTMLSelectElement} */ (r.querySelector("[data-ad]")).value), nx = list.find(x => !used.includes(x)) || list[0];
    q("ads").insertAdjacentHTML("beforeend", isoFormAdRow(nx, 10, rows.length, list)); wire();
  };
  const run = async (/** @type {(o: any) => Promise<boolean>} */ f) => {
    isoFormSay(b, ""); if (!sp) return isoFormSay(b, isoFormT("bn.needSpec"));
    const o = await isoFormRead(b, hr); if (!o) return;
    try { if (await f(o) && done) done(); } catch (e_) { isoFormSay(b, isoFormT("bn.iso.failed", { message: /** @type {any} */ (e_).message })); }
  };
  q("go").onclick = () => run(o => isoFormApply(sp, o, false));
  q("new").onclick = () => run(o => isoFormNew(sp, o));
  if (hr) q("rep").onclick = () => run(o => isoFormApply(sp, o, true));
  q("off").onclick = () => { if (sp && sp.iso) { COMMANDS.run("spec.isotopes", sp, () => { sp.iso = null; }); /** @type {(p: any) => any} */ (/** @type {unknown} */ (draw))(sp); } if (done) done(); };
  // names of the lists and contaminants under the formula field; Enter in the field draws
  const f = q("f"); /** @type {any} */ let sug = null;
  // A paste can replace a visible history row. Enter must not select that stale row.
  const names = (/** @type {string} */ value, /** @type {Bag} */ api) => {
    api.close();
    return LISTENOMI.read(value);
  };
  loadScript("combobox.js").then(() => loadScript("liste-nomi.js")).then(() => { if (f.isConnected) sug = COMBO.attach(f, { id: "asksug", cls: "asksug", min: 2, kind: "list-name", label: I18N.t("ctx.ask.sug.label"), count: (/** @type {number} */ n) => I18N.t("ctx.ask.sug.n", { n }), query: names, text: (/** @type {Bag} */ r) => r.formula + (r.adduct ? " " + r.adduct : ""), ready: LISTENOMI.ready }); });
  f.onkeydown = e => { if (e.key === "Enter") { e.preventDefault(); q("go").click(); } };
}
/** The form as a small window at the click (right-click menu, palette): the formula field has the focus, Enter draws, Esc closes. @param {any} p @param {any} [e] */
function isoFormOpen(p, e) {
  let d = /** @type {HTMLDialogElement | null} */ (document.querySelector("#isodlg"));
  if (!d) { d = document.createElement("dialog"); d.id = "isodlg"; d.className = "isodlg"; d.setAttribute("aria-labelledby", "isodlg-t"); document.body.appendChild(d); }
  const dlg = d;
  dlg.innerHTML = h`<div class="top"><b id="isodlg-t">${isoFormT("bn.i9.iso")}</b><button type="button" class="x" data-k="x" aria-label="${isoFormT("common.close")}" title="${isoFormT("common.close")}">×</button></div><div class="isoform"></div>`;
  isoFormRender(/** @type {HTMLElement} */ (dlg.querySelector(".isoform")), p, () => dlg.close());
  /** @type {HTMLElement} */ (dlg.querySelector("[data-k=x]")).onclick = () => dlg.close();
  dlg.showModal();
  // at the click, inside the window (again when «More» opens and the form grows)
  const place = () => { const r = dlg.getBoundingClientRect(), x = e && e.clientX != null ? e.clientX : (innerWidth - r.width) / 2, y = e && e.clientY != null ? e.clientY : (innerHeight - r.height) / 2;
    dlg.style.left = Math.max(8, Math.min(innerWidth - r.width - 8, x)) + "px"; dlg.style.top = Math.max(8, Math.min(innerHeight - r.height - 8, y)) + "px"; };
  place(); /** @type {HTMLElement} */ (dlg.querySelector("details")).addEventListener("toggle", place);
  const f = /** @type {HTMLInputElement} */ (dlg.querySelector("[data-k=f]")); f.focus(); f.select();
}
const ISOFORM = { render: isoFormRender, open: isoFormOpen, ion: isoFormIon };
/** @type {any} */ (window).ISOFORM = ISOFORM;
