// @ts-check
// @ts-strict
"use strict";
// Search box, results part (the palette is paletta.js): the engine reads the text and answers groups of rows (search/1, mzlab_core::search_box,
// the same bytes as the app and `mzlab-cli search`); this file only sends the state of the page, draws the rows and maps their action verbs
// (xic, go_rt, profile, open_tab, link) to the calls of the panels. No tolerance and no matching here: they are request parameters of the engine.

/** @typedef {{ic: string, chip: string, html: string, detail: string, run: () => void, expand?: RicRow[], raw?: Bag}} RicRow */
/** @typedef {{id: string, title: string, rows: RicRow[]}} RicGroup */

const ricT = (/** @type {string} */ k, /** @type {any} */ p = {}) => I18N.t(k, p);
const RIC_IC = (/** @type {string} */ d) => `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${d}</svg>`;
const RIC_ICON = {
  loss: RIC_IC('<path d="M3 5h10M3 8h6M3 11h3"/>'),
  adduct: RIC_IC('<path d="M8 3v10M3 8h10"/>'),
  cont: RIC_IC('<path d="M6 2.5h4M7 2.5v4L3.5 12.5a1 1 0 0 0 .9 1.5h7.2a1 1 0 0 0 .9-1.5L9 6.5v-4"/>'),
  xic: RIC_IC('<path d="M2 13h12"/><path d="M3 12c2-7 3-7 5 0s3 3 5-3"/>'),
  rt: RIC_IC('<path d="M8 2v12M3 6l-1 2 1 2M13 6l1 2-1 2"/>'),
  pattern: RIC_IC('<path d="M3 13V4M6.5 13V8M10 13V10.5M13.5 13v-1.5"/>'),
  feature: RIC_IC('<path d="M2.5 3h11v10h-11zM2.5 6.5h11M6.5 3v10"/>'),
  formula: RIC_IC('<circle cx="8" cy="8" r="2"/><path d="M8 2v3M8 11v3M2.5 5l2.6 1.5M10.9 9.5l2.6 1.5M2.5 11l2.6-1.5M10.9 6.5l2.6-1.5"/>'),
  calc: RIC_IC('<path d="M3 5.5h10M3 10.5h10"/>'),
  ext: RIC_IC('<path d="M9 2.5h4.5V7M13.5 2.5L7.5 8.5M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3"/>')
};
// «frag 91.0542», «nl 43.99», «product 91.05 65.04»: the MS2 scans that hold a fragment or lose a neutral mass (ricerca-frammento.js, lazy)
const RIC_FRAG = /^\s*(?:frag(?:ment)?s?|product|nl|loss(?:es)?)\s+\S/i;
// ion names with the subscript counts and the charge as a superscript, the one formatter of the page (fmtAdduct, explore.js)
const ricAd = (/** @type {string} */ a) => (typeof window.fmtAdduct === "function" ? window.fmtAdduct(a) : EH(a));
const ricF = (/** @type {string} */ f) => (typeof window.fmtFormula === "function" ? window.fmtFormula(f) : EH(f));
/** A message whose values are already html (formulas, ions): the text around them is escaped, the values are put in after. */
function ricTH(/** @type {string} */ k, /** @type {Record<string, string>} */ vals) {
  const keys = Object.keys(vals), ph = Object.fromEntries(keys.map((x, i) => [x, `\u0001${i}\u0002`]));
  return EH(ricT(k, ph)).replace(/\u0001(\d+)\u0002/g, (_, i) => vals[keys[+i]]);
}

// ------------------------------------------------------------------ the state of the page the engine needs
const ricHasScans = () => typeof window.hasScanData === "function" && !!window.hasScanData();
const ricChrom = () => { const a = typeof E !== "undefined" ? E.active : null; return a && a.type === "chrom" && E.panels.includes(a) ? a : typeof E !== "undefined" ? E.panels.find((/** @type {any} */ q) => q.type === "chrom" && q._a && q._a.sr && q._a.sr.length) || null : null; };
const ricFiles = () => (typeof E !== "undefined" ? E.files.filter((/** @type {any} */ f) => !f.gone) : []);
/** The request without the two lists: text, resolution of the files (null = none open), polarity, scans, RT range and the feature table. */
function ricHead(/** @type {string} */ q) {
  const fs = ricFiles(), c = ricChrom(), tb = typeof TABELLA !== "undefined" && typeof PROFILO !== "undefined" ? TABELLA.table : null;
  return {
    text: q, hr: fs.length && typeof window.TBL_HR === "function" ? !!window.TBL_HR() : null,
    pol: fs.some((/** @type {any} */ f) => f.polarity === "negative") && !fs.some((/** @type {any} */ f) => f.polarity === "positive") ? "-" : "+",
    scans: ricHasScans(), rt_range: c && c._a ? c._a.full : null,
    files: fs.map((/** @type {any} */ f) => ({ k: f.k, name: f.label || f.name || "" })),
    table: tb ? tb.features.map((/** @type {any} */ f) => ({ id: String(f.id), mz: f.mz, rt: f.rt })) : null
  };
}
// the two lists travel as JSON text made once: the contaminants of the built-in lists (numbers) and the names of the active lists (words)
/** @type {Promise<string> | null} */
let ricContP = null;
const ricContaminants = () => ricContP || (ricContP = fetch("api/contaminants").then(r => r.json())
  .then(j => JSON.stringify((j.lists || []).flatMap((/** @type {any} */ l) => l.items || []).map((/** @type {any} */ i) => ({ name: i.name || "", adduct: i.adduct || "", mz: i.mz, pol: i.pol || 0 }))))
  .catch(() => { ricContP = null; return "[]"; }));
/** @type {Promise<string> | null} */
let ricCatP = null;
/** The compound catalogue as one JSON string of its CSV text: asked for by a text that may name a compound. */
const ricCatalogue = () => ricCatP || (ricCatP = fetch("static/molecules/catalogue.csv").then(r => r.text()).then(t => JSON.stringify(t)).catch(() => { ricCatP = null; return '""'; }));
/** @type {{idx: any, text: string}} */
let ricNames = { idx: null, text: "" };
async function ricNameList() {
  if (typeof LISTE === "undefined") return "[]";
  await LISTE.ready();
  const idx = LISTE.ensure();
  if (!idx) return "[]";
  if (ricNames.idx !== idx) ricNames = { idx, text: JSON.stringify([...idx.pos, ...idx.neg].map((/** @type {any} */ x) => ({ name: x.name || "", formula: x.formula || "", adduct: x.adduct || "" }))) };
  return ricNames.text;
}
/** One question to the engine: the head, plus the lists it asked for. */
async function ricAsk(/** @type {string} */ q) {
  const head = JSON.stringify(ricHead(MOLUI.formulaInput(q)));
  const call = async (/** @type {string} */ extra) => (await fetch("api/search", { method: "POST", body: head.slice(0, -1) + extra + "}" })).json();
  let r = await call(""), lists = "";
  const needs = r && Array.isArray(r.needs) ? r.needs : [];
  if (needs.length) {
    const parts = await Promise.all(needs.map((/** @type {string} */ n) => (n === "contam" ? ricContaminants() : n === "catalogue" ? ricCatalogue() : ricNameList()).then(t => `,${JSON.stringify(n)}:${t}`)));
    lists = parts.join("");
    r = await call(lists);
  }
  if (r && !r.error && r.mz != null) {                                      // a number is asked about: the open spectrum is searched too, sent only now
    const sp = ricSpectrum();
    if (sp) { const r2 = await call(`${lists},"spectrum":${sp}`).catch(() => null); if (r2 && !r2.error) r = r2; }
  }
  return r && !r.error ? r : null;
}
/** The spectrum panel to search: the active one, else the first that is drawn. */
const ricSpec = () => { const a = typeof E !== "undefined" ? E.active : null; return a && a.type === "spec" && E.panels.includes(a) && a._a && a._a.data && a._a.data.length ? a : typeof E !== "undefined" ? E.panels.find((/** @type {any} */ q) => q.type === "spec" && q._a && q._a.data && q._a.data.length) || null : null; };
/** The peaks of that spectrum as the JSON the engine reads (`{mz, y}`), cut to 20 000 points. */
function ricSpectrum() {
  const p = ricSpec(); if (!p) return null;
  const d = p._a.data[0].d, n = Math.min(d.mz.length, 20000);
  return JSON.stringify({ mz: Array.from(d.mz).slice(0, n), y: Array.from(d.y).slice(0, n) });
}

// ------------------------------------------------------------------ the action verbs: the calls of the panels
/** The cursor of the chromatogram to this RT (minutes), clamped to the data; the linked spectra follow. */
function ricGoRt(/** @type {number} */ rt, /** @type {any} */ panel = null) {
  const p = panel || ricChrom(); if (!p || !p._a) return;
  const f = p._a.full, t = Math.min(Math.max(rt, f[0]), f[1]), k = p._sk != null ? p._sk : E.cur, s = typeof scanStep === "function" ? scanStep(k) : 0.01;
  p.cur = t;
  setActive(p);
  if (p.zoom && (t < p.zoom[0] || t > p.zoom[1])) { const w = p.zoom[1] - p.zoom[0]; zoomTo(p, t - w / 2, t + w / 2); } else draw(p);      // zoomTo redraws
  pushLinked(p, t - s / 2, t + s / 2, k, true, {});
}
/** The scan N (the number of the file, any MS level) of a file: the cursor at its time and its spectrum in the linked spectrum panel (opened if none). */
async function ricGoScan(/** @type {any} */ a) {
  const p = ricChrom(), k = a.k != null ? a.k : (typeof E !== "undefined" ? E.cur : 0);
  if (!p || !p._a || !E.files[k]) return;
  let lo = Infinity, hi = 0, ref = null;
  for (let lv = 1; lv <= 4; lv++) {
    const t = await fetch(`api/scanlist?k=${k}&level=${lv}`).then(r => r.json()).catch(() => null);
    if (!t || !t.no) continue;
    // the lock mass scans number from 1 too: a scan of the sample of that number comes first, whatever its level, as on the command line
    const lock = new Set(t.lock || []), i = t.no.findIndex((/** @type {number} */ n, /** @type {number} */ j) => n === a.n && !lock.has(j));
    if (i < 0 && ref == null && t.no.includes(a.n)) ref = t.rt[t.no.indexOf(a.n)];
    if (i >= 0) {
      // an MS2 scan of a file with survey scans shows in the MS2 panel, with its parent scan beside it (lock mass scans are no survey: a product ion run has no such view)
      const D = lv === 2 && window.DDA && !ESP.unico(E.files[k]) && DDA.trio(E.files[k]) ? await DDA.preload(k) : null, j = D?.idx.get(t.sid[i]);
      if (j != null) {
        DDA.ensure(p); await DDA.showMs2(D, D.name[j], j, k);
        E.panels.find((/** @type {any} */ q) => q.dda && q.sid === t.sid[i])?.el.scrollIntoView({ block: "center", behavior: FRAME.behavior() });
      } else ricShowScan(p, t.rt[i], k);
      return;
    }
    for (const n of t.no) { lo = Math.min(lo, n); hi = Math.max(hi, n); }
  }
  if (ref != null) return ricShowScan(p, ref, k);
  if (typeof window.toast === "function") window.toast(hi ? ricT("pal.scan.range", { a: String(lo), b: String(hi) }) : ricT("pal.scan.none"));
}
function ricShowScan(/** @type {any} */ p, /** @type {number} */ rt, /** @type {number} */ k) {
  ricGoRt(rt, p);
  const d = 0.0005;
  if (E.panels.some((/** @type {any} */ q) => q.type === "spec" && q.link === p.id)) pushLinked(p, rt - d, rt + d, k, true, {});
  else if (typeof newSpec === "function") reveal(newSpec(p, rt - d, rt + d, k));
}
/** A file of the open ones: it becomes the active file and is shown, as a click on its row of the list does. */
function ricPickFile(/** @type {number} */ k) {
  const nm = document.querySelector(`#flst .fl .nm[data-k="${k}"]`);
  if (nm) /** @type {HTMLElement} */ (nm).click();
}
/** The tab of the side panel: losses or lists with the number, the adducts with the formula typed in the calculator. */
function ricOpenTab(/** @type {any} */ a, /** @type {boolean} */ hr) {
  if (a.tab === "lists") { if (window.LISTE) LISTE.open({ mz: a.mz, hr }); return; }
  if (!window.BARRA) return;
  const kmdPin = a.tab === "stat" && a.mz != null && a.km != null && a.kmd != null
    ? { unit: String(a.unit || ""), mz: +a.mz, km: +a.km, kmd: +a.kmd } : null;
  if (a.tab === "stat" && (a.unit || kmdPin)) {
    if (window.KMD) {
      if (a.unit) KMD.setUnit(a.unit);
      if (kmdPin && KMD.setPin) KMD.setPin(kmdPin);
    } else {
      /** @type {any} */ (window)._kmdOpen = { unit: a.unit || "", pin: kmdPin };
    }
  }
  BARRA.setTab(a.tab, a.q != null ? { q: a.q } : {});
  if (a.f) setTimeout(() => { const i = /** @type {HTMLInputElement | null} */ (document.querySelector("#calcin")); if (i) { i.value = a.f; i.dispatchEvent(new Event("input", { bubbles: true })); } }, 120);
}
/** A calculated value to the clipboard, with a short message. */
function ricCopy(/** @type {string} */ text) {
  navigator.clipboard.writeText(text).then(() => { if (typeof window.toast === "function") window.toast(ricT("pal.copied")); }, () => { if (typeof window.toast === "function") window.toast(ricT("pal.copyfail")); });
}
/** The mass-defect-filtered chromatogram (`mdf 0.90-0.99 m/z 200-800`) as an XIC panel: one trace, drawn for every file by `api/mdf` (grafici.js, getMdf). */
function ricOpenMdf(/** @type {any} */ a) {
  const md = `${a.md[0].toFixed(2)}-${a.md[1].toFixed(2)}`;
  const p = addPanel("xic", { traces: [{ id: E.seq++, mdf: a.md, mzr: a.mz, mz: a.md[0], ion: false, label: ricT("pal.mdf.trace", { md }) }] });
  reveal(p);
}
/** `xic 305.1234 5 ppm`: one XIC panel with that window (half-width `a.w` in Da, the same for every file), as a classic trace of the XIC dialog. */
function ricOpenXicWindow(/** @type {any} */ a) {
  const lo = a.mz - a.w, hi = a.mz + a.w, f = (/** @type {number} */ v) => String(Number(v.toFixed(5)));   // not fmz: it rounds to the resolution of the file and would hide the window
  const p = openWithUndo(addPanel("xic", { traces: [{ id: E.seq++, mz: a.mz, w: a.w, label: `m/z ${f(lo)}\u2013${f(hi)}` }], tab: suTab(tabNuovo(true)) }));
  reveal(p);
}
/** `spectrum 4.2` / `spectrum 4.1-4.3`: the cursor at that time and the linked spectrum at it (one point, or averaged over the range). */
function ricSpectrumAt(/** @type {any} */ a) {
  const p = ricChrom(), k = p && p._sk != null ? p._sk : E.cur;
  if (!p || !p._a) return;
  const average = a.rt1 > a.rt0, mid = (a.rt0 + a.rt1) / 2, d = average ? 0 : 0.0005, r0 = a.rt0 - d, r1 = a.rt1 + d;
  ricGoRt(mid, p);
  if (E.panels.some((/** @type {any} */ q) => q.type === "spec" && q.link === p.id)) pushLinked(p, r0, r1, k, true, { average });
  else if (typeof newSpec === "function") reveal(newSpec(p, r0, r1, k, p.id, { averageWindow: average ? [r0, r1] : undefined }));
}
/** `map 250-400`: a new RT x m/z map of the first visible scan file, zoomed on that m/z range. */
function ricOpenMap(/** @type {any} */ a) {
  const f = scanFiles(tabFiles("full").filter((/** @type {any} */ x) => x.vis))[0] || scanFiles(tabFiles("full"))[0];
  reveal(openWithUndo(addPanel("map", { k: f?.k ?? 0, tab: "full", zoomY: [a.mz0, a.mz1] })));
}
/** `3d`: a map panel of the first visible scan file, opened straight in the 3D viewer (whole file, as the viewer does). */
async function ricOpen3d() {
  const f = scanFiles(tabFiles("full").filter((/** @type {any} */ x) => x.vis))[0] || scanFiles(tabFiles("full"))[0];
  const p = openWithUndo(addPanel("map", { k: f?.k ?? 0, tab: "full" }));
  reveal(p);
  // the viewer needs the drawn map (p._a.f): wait for the first draw, at most 20 s
  for (let i = 0; i < 200 && !(p && p._a && p._a.f); i++) await new Promise(r => setTimeout(r, 100));
  if (p && p._a && p._a.f && window.MAPPA && MAPPA.open3d) MAPPA.open3d(p, p.el);
}
/** `export table csv` / `export mzml`: presses the button the page already has (the CSV of the points table under the active map, the save-all of the converted mzML files); a toast when it is not there. */
function ricExport(/** @type {any} */ a) {
  const root = a.what === "table" ? E.active && E.active.el : document;
  const b = /** @type {HTMLButtonElement | null} */ (root && root.querySelector(a.what === "table" ? '[data-t="csv"]' : "#saveall"));
  if (!b || b.disabled) { if (typeof window.toast === "function") window.toast(ricT("pal.export.none")); return; }
  b.click();
}
/** `zoom rt 3-5`, `zoom mz 300-310` on the active panel: RT on a chromatogram or map, m/z on a spectrum. */
function ricZoom(/** @type {any} */ a) {
  const p = E.active; if (!p || !p._a) { if (typeof window.toast === "function") window.toast(ricT("pal.zoom.none")); return; }
  const t = p.type, ok = a.axis === "rt" ? ["chrom", "xic", "mrm", "map"].includes(t) : t === "spec";
  if (!ok) { if (typeof window.toast === "function") window.toast(ricT("pal.zoom.none")); return; }
  zoomTo(p, a.a, a.b);
}
function ricRun(/** @type {any} */ act, /** @type {boolean} */ hr) {
  const a = act.args || {};
  return () => {
    if (act.verb === "copy") ricCopy(String(a.text));
    else if (act.verb === "xic" && a.w > 0) ricOpenXicWindow(a);
    else if (act.verb === "xic") openXic(null, a.mz != null ? { mz: a.mz, ...(a.mzs ? { mzs: a.mzs } : {}), diretto: true } : { formula: a.formula, adduct: a.adducts[0], adducts: a.adducts, diretto: true });
    else if (act.verb === "mdf") ricOpenMdf(a);
    else if (act.verb === "peak") { const p = ricSpec(); if (p && a.mz != null && typeof measSet === "function") { setActive(p); measSet(p, a.mz); } }
    else if (act.verb === "go_rt") ricGoRt(a.rt);
    else if (act.verb === "go_scan") ricGoScan(a);
    else if (act.verb === "cmd_spec") ricSpectrumAt(a);
    else if (act.verb === "cmd_map") ricOpenMap(a);
    else if (act.verb === "cmd_zoom") ricZoom(a);
    else if (act.verb === "cmd_3d") ricOpen3d();
    else if (act.verb === "cmd_export") ricExport(a);
    else if (act.verb === "file_pick") ricPickFile(a.k);
    else if (act.verb === "profile") PROFILO.show(a.mz, a.rt);
    else if (act.verb === "open_tab") ricOpenTab(a, hr);
    else if (act.verb === "link") { if (a.url) window.open(a.url, "_blank", "noopener"); else if (window.openBT) window.openBT(); }
  };
}

// ------------------------------------------------------------------ drawing the rows
const RIC_CHIP = /** @type {Record<string, [string, string]>} */ ({ loss: ["loss", "pal.k.loss"], adduct: ["adduct", "pal.k.adduct"], contaminant: ["cont", "pal.k.cont"], more: ["cont", "pal.k.cont"], xic: ["xic", "pal.k.xic"], file: ["xic", "pal.k.file"], where: ["xic", "pal.k.where"], calc: ["calc", "pal.k.calc"], go_rt: ["rt", "pal.k.go"], feature: ["feature", "pal.k.feat"], formula: ["formula", "pal.k.formula"], ion: ["formula", "pal.k.ion"], pattern: ["pattern", "pal.k.iso"], link: ["ext", "pal.k.link"] });
const ricD = (/** @type {string} */ t) => ` <span class="pal-d">${t}</span>`;
/** The isotope pattern as a small stick spectrum, one slot per mass step: sticks as high as the abundance, the % above, M, M+1, M+2… and the m/z below. */
function ricSticks(/** @type {any} */ v) {
  const mzs = (v.mzs || []).map(Number), m0 = mzs[0], SW = 66, H0 = 40, TOP = 14;
  const slots = mzs.reduce((/** @type {number} */ m, /** @type {number} */ x) => Math.max(m, Math.round(x - m0) + 1), 3);
  const sticks = v.pcts.map((/** @type {number} */ a, /** @type {number} */ i) => {
    const k = Math.max(0, Math.round(mzs[i] - m0)), x = k * SW + SW / 2, h = Math.max(2, Math.round(H0 * a / 100)), y = TOP + H0 - h;
    return `<line x1="${x}" x2="${x}" y1="${TOP + H0}" y2="${y}" stroke="var(--accent)" stroke-width="3" stroke-linecap="round"/>` +
      `<text x="${x}" y="${y - 3}" text-anchor="middle" class="pal-sp-a">${a.toFixed(a < 10 ? 1 : 0)}%</text>` +
      `<text x="${x}" y="${TOP + H0 + 13}" text-anchor="middle" class="pal-sp-n">${k ? "M+" + k : "M"}</text><text x="${x}" y="${TOP + H0 + 25}" text-anchor="middle" class="pal-sp-m">${EH(v.mzs[i])}</text>`;
  }).join("");
  return `<svg class="pal-sp" width="${slots * SW}" height="${TOP + H0 + 30}" viewBox="0 0 ${slots * SW} ${TOP + H0 + 30}" aria-hidden="true" focusable="false"><line x1="0" x2="${slots * SW}" y1="${TOP + H0}" y2="${TOP + H0}" stroke="var(--line)"/>${sticks}</svg>`;
}
/** The html and detail of one row of the engine. */
function ricHtml(/** @type {any} */ r) {
  const v = r.values || {}, det = r.detail_key === "pal.d.hr" ? ricT("pal.d.hr", { d: v.d, ppm: v.ppm }) : r.detail_key === "pal.d.lr" ? ricT("pal.d.lr") : r.kind === "calc" && r.detail_key ? ricT(r.detail_key, v) : "";
  switch (r.kind) {
    case "loss": { const nm = ricT(r.label_key); return [ricF(v.formula) + (nm && nm !== r.label_key ? ricD(EH(nm)) : ""), det]; }
    case "adduct": return [EH(v.name) + (v.shift ? ricD(v.shift) : ""), det];
    case "contaminant": return [EH(v.name) + ricD(`${ricAd(v.adduct)} m/z ${v.mz}`), det];
    case "feature": return [`${v.label ? EH(v.label) + " · " : ""}${EH(ricT(r.label_key, { id: v.id }))}${ricD(EH(ricT(r.detail_key, { mz: v.mz, rt: v.rt })))}`, ""];
    case "formula": return [ricF(v.formula) + ricD(EH(ricT(r.label_key, { m: v.mass }))), ""];
    case "ion": return v.formula ? [`${v.name ? EH(v.name) + ", " : ""}${ricF(v.formula)}${ricD(ricAd(v.adduct))}, m/z <b>${v.mz}</b>`, ricT(r.detail_key, { adduct: v.adduct })] : [`${ricAd(v.adduct)}, m/z <b>${v.mz}</b>`, r.detail_key ? ricT(r.detail_key, v) : ""];
    case "pattern": return [`<span class="pal-iso" role="group" aria-label="${EH(ricT("pal.iso.label", { list: v.list }))}">${ricAd(v.adduct)}${ricD(`m/z ${v.mz}, ${EH(ricT(r.label_key, { n: v.n }))}`)}${ricSticks(v)}</span>`, ""];
    case "xic": return [!r.label_key ? `${EH(v.name)}${ricD(ricF(v.formula))}` : v.f != null ? ricTH(r.label_key, { ...v, f: ricF(v.f), ad: String(v.ad || "").split(", ").map(ricAd).join(", ") }) : EH(ricT(r.label_key, v)), ""];
    case "link": return [ricTH(r.label_key, { f: ricF(v.f || "") }), ""];
    default: return [EH(ricT(r.label_key, v)), det];
  }
}
/** The rows of one group; the common ions of a formula (ion rows without a formula) show the first, the others behind one row shown when it is chosen. */
function ricRows(/** @type {any[]} */ rows, /** @type {boolean} */ hr) {
  /** @type {RicRow[]} */
  const out = [], more = [];
  let first = -1;
  for (const r of rows) {
    const [ic, chip] = RIC_CHIP[r.kind] || RIC_CHIP.link, [html, detail] = ricHtml(r);
    const row = { ic: RIC_ICON[/** @type {keyof typeof RIC_ICON} */ (ic)], chip: ricT(chip), html, detail, run: ricRun(r.action, hr), raw: r };
    if (r.kind !== "ion" || (r.values || {}).formula) out.push(row);
    else if (first < 0) { first = out.length; out.push({ ...row, ic: RIC_ICON.adduct }); }
    else more.push({ ...row, ic: RIC_ICON.adduct });
  }
  if (more.length) out.splice(first + 1, 0, ricMoreRow(more));
  return out;
}
/** @param {RicRow[]} more  @returns {RicRow} */
function ricMoreRow(more) {
  return { ic: RIC_ICON.adduct, chip: "", html: `<span class="pal-d">${EH(ricT("pal.more.ions", { n: more.length }))}</span>`, detail: "", run: () => { /* replaced by the rows below */ }, expand: more };
}
/** «In the open files» of an m/z (ricerca-dove.js, loaded on demand): no group without scan files or when the engine does not answer. */
async function ricWhere(/** @type {number | null} */ mz) {
  if (!ricHasScans() || !(mz != null && mz > 0)) return [];
  try { await loadScript("ricerca-dove.js"); return /** @type {RicGroup[]} */ (await RICDOVE.groups(mz)); } catch (_) { return []; }
}
/** «In the open files» for every member of a series (ricerca-dove.js). */
async function ricMembers(/** @type {number[]} */ mzs, /** @type {boolean} */ hr) {
  if (!ricHasScans() || !mzs.length) return [];
  try { await loadScript("ricerca-dove.js"); return /** @type {RicGroup[]} */ (await RICDOVE.members(mzs, hr)); } catch (_) { return []; }
}
/** The help notes a question finds (ricerca-aiuto.js, loaded on demand): only a text of two words or more, or «cite». */
async function ricHelp(/** @type {string} */ q) {
  const t = q.trim();
  if (!(t.split(/\s+/).length >= 2 || /^(cite|citation|bibtex)$/i.test(t)) || /^[\d\s.,+\-]+$/.test(t)) return [];
  try {
    await loadScript("ricerca-aiuto.js");
    const rows = /** @type {RicRow[]} */ (RICHELP.rows(t, EH, ricT("pal.k.help"), RIC_ICON.ext, ricCopy));
    return rows.length ? [{ id: "help", title: ricT("pal.res.help"), rows }] : [];
  } catch (_) { return []; }
}
/** The settings of the panel that the words name (ricerca-impostazioni.js, loaded on demand): no group for a number or a short text. */
async function ricSettings(/** @type {string} */ q) {
  if (q.trim().length < 3 || /^[\d\s.,+\-]+$/.test(q) || typeof uipDo !== "function") return [];
  try {
    await loadScript("ricerca-impostazioni.js");
    const rows = /** @type {RicRow[]} */ (RICSET.rows(q, EH, ricT("pal.k.set"), RIC_ICON.calc));
    return rows.length ? [{ id: "settings", title: ricT("pal.res.settings"), rows }] : [];
  } catch (_) { return []; }
}
/** @param {any} res  @returns {Promise<RicGroup[]>} */
async function ricGroups(res) {
  /** @type {RicGroup[]} */
  const gs = (res.groups || []).map((/** @type {any} */ g) => ({ id: g.id, title: ricT(g.title_key), rows: ricRows(g.rows, res.hr) }));
  // the files that hold the m/z of the question go before the features of the table
  const where = Array.isArray(res.mzs) ? await ricMembers(res.mzs, !!res.hr) : await ricWhere(res.mz), k = gs.findIndex(g => g.id === "table");
  gs.splice(k < 0 ? gs.length : k, 0, ...where);
  return gs;
}

/** What the text is compatible with, as groups of rows; the palette shows them above or below the commands. A failure is an empty answer.
 * @param {string} q  @returns {Promise<{kind: string, groups: RicGroup[]}>} */
async function ricRisultati(q) {
  try {
    if (RIC_FRAG.test(q) && ricHasScans()) {
      // the engine of the search box turns formulas (`frag C7H7+`, `nl CO2`) into the numbers `op=find` reads
      const r0 = await ricAsk(q.trim()).catch(() => null);
      await loadScript("ricerca-frammento-marche.js"); await loadScript("ricerca-frammento-campi.js"); await loadScript("ricerca-frammento.js");
      return { kind: "jump", groups: await RICFRAG.groups(r0 && r0.ms2 ? r0.ms2 : q) };
    }
    const r = await ricAsk(q.trim());
    if (r) return { kind: r.kind, groups: [...(await ricGroups(r)), ...(await ricSettings(q)), ...(await ricHelp(q))] };
  } catch (_) { /* no engine for this route: no results, the commands remain */ }
  return { kind: "word", groups: [] };
}

const RICERCA = { risultati: ricRisultati, goScan: ricGoScan };

if (typeof window !== "undefined") window.RICERCA = RICERCA;
