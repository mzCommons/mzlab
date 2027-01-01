// @ts-strict
"use strict";
// Tools for the mass spectrum (Full Scan and MS2) and for the time axes. Classic script, loaded after scroll.js: it uses the globals of explore.js
// (E, Q, EH, M, css, fmt, draw, uiSave, ctl, big, dlx, info, shown, tabPanels, IC_DL).
//  - ruler: difference of m/z between two peaks (the program only subtracts; what the difference means is for the student)
//  - "Spectrum parameters": absolute / % axis, threshold and number of the m/z labels, decimals
//  - table of the peaks, ready for Excel (copy as TSV + HTML, or .xlsx)
//  - zoom history (Ctrl/Cmd+Z), whole view (Backspace), linked time axes, one-line description of the scan

/** The ion mobility box, loaded at first use. Here for azioni-barra.js: a script with an import() of its own leaves the start-up packs. */
const imsMap = async () => /** @type {any} */ (window).IMSMAP ||= await import("./ims-map.js");
/** The image of an ion over the pixels of an imaging run, loaded at first use like the box above. */
const ionImage = async () => /** @type {any} */ (window).IONIMG ||= await import("./ion-image.js");
/** The image follows its panel; an imaging file without times opens it once by itself, in place of a chart with nothing to draw. @param {Bag} p */
const imageSync = p => {
  if (p._ionImg) /** @type {any} */ (window).IONIMG.sync(p);
  else if (!p._ionSeen && !p._a && ["chrom", "xic"].includes(p.type) && tabFiles(p.tab || E.tab).some(f => f.vis && f.pixels && f.no_times)) { p._ionSeen = true; ionImage().then(m => m.open(p, true)); }
};
const IC_RULER = '<svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><rect x="1.5" y="5" width="13" height="6" rx="1"/><path d="M4.5 5v2.4M7.5 5v3.2M10.5 5v2.4M13 5v1.6"/></svg>';
// linked chromatograms: two traces crossed by one cursor line (same zoom and cursor)
const IC_SYNC = '<svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M1 6.5h2C4.5 6.5 4.5 2 6 2s1.5 4.5 3 4.5h6M1 14h2c1.5 0 1.5-4.5 3-4.5S7.5 14 9 14h6" stroke-width="1.2"/><path d="M11.5 1v14" stroke-width="1.8"/></svg>';

// y axis in % of the highest peak: p.rel unset (null) follows the level: % for MSn (level >= 2: the relative intensities of the fragments are what is compared),
// absolute for MS1; once the user toggles it, p.rel is a boolean and stays whatever the level, zoom or scan
const specRel = p => p.rel ?? (!p.uv && p.level >= 2);
const SPEC_DEF = { thr: 5, nlab: 10, dec: 1 };

// ---------------------------------------------------------------- ruler: p.meas = { ref: m/z | null, list: [{a, b}] }
// a measure belongs to one view of one spectrum: a new zoom of the m/z axis, another scan or another file/level cancels it
const measKey = p => JSON.stringify([p.zoom, p.r0, p.r1, p.k, p.level, p.si, p.prec, p.all]);
// the ruler is one undoable action (commands.js): the snapshot is p.meas and the state of the ruler button
COMMANDS.handler("spec.ruler", {
  read: p => JSON.stringify([p.meas || null, !!p.rul]),
  apply: (p, snap) => { const [m, r] = JSON.parse(snap); p.meas = m; p.rul = r; AZIONI.refresh({ view: p.type, p }); },
});
// the isotope simulation with the zoom it sets is one undoable action
COMMANDS.handler("spec.isotopes", {
  read: p => JSON.stringify([p.iso || null, p.zoom || null, p.zoomY || null]),
  apply: (p, snap) => { const [i, z, y] = JSON.parse(snap); p.iso = i; p.zoom = z; p.zoomY = y; },
});
// The loss readout and the related ions live in spettro-perdita.js (lazy): the first measure or request loads it, the line is written once it is there
function lossNote(p) {
  if (!(p.rul || p.meas)) return "";
  if (!window.SPECLOSS) { if (!p._lossLoad) { p._lossLoad = true; loadScript("spettro-perdita.js").then(() => draw(p), () => { p._lossLoad = false; }); } return ""; }
  return p.meas && p.meas.list.length ? SPECLOSS.line(p) : "";
}
function lossDo(p, fn) { return (window.SPECLOSS ? Promise.resolve() : loadScript("spettro-perdita.js")).then(() => fn(window.SPECLOSS)); }
// a measure from the peak a to the peak b at once (a drag between two peaks, spettro-perdita.js)
function measPair(p, a, b) {
  COMMANDS.run("spec.ruler", p, () => { p.meas = p.meas || { ref: null, list: [], key: measKey(p) }; p.meas.list.push({ a, b }); });
  draw(p); uiSave();
}
function measClick(p, m) {
  COMMANDS.run("spec.ruler", p, () => {
    p.meas = p.meas || { ref: null, list: [], key: measKey(p) };
    if (p.meas.ref == null) p.meas.ref = m;
    // one more measure from the same reference
    else if (Math.abs(m - p.meas.ref) > (p._a && p._a.hrp ? 0.001 : 0.04)) p.meas.list.push({ a: p.meas.ref, b: m });
  });
  draw(p); uiSave();
}
function measSet(p, m) { COMMANDS.run("spec.ruler", p, () => { p.meas = p.meas || { ref: null, list: [], key: measKey(p) }; p.meas.ref = m; }); draw(p); uiSave(); }
const measAperta = p => !!p && p.type === "spec" && !!(p.meas || p.rul);
function measClear(p) { COMMANDS.run("spec.ruler", p, () => { p.meas = null; p.rul = false; AZIONI.refresh({ view: p.type, p }); }); draw(p); uiSave(); }
// Adduct exchanges between two peaks: the short symbol on the chart, the full form in the tooltip. One list for the spectrum ruler and the map (mappa.js).
const AD_PAIRS = /** @type {Record<string, [number, string, string][]>} */ ({
  positive: [[21.9819, "Na⁺/H⁺", "[M+Na]⁺ / [M+H]⁺"], [17.0265, "NH₄⁺/H⁺", "[M+NH₄]⁺ / [M+H]⁺"], [37.9559, "K⁺/H⁺", "[M+K]⁺ / [M+H]⁺"]],
  negative: [[35.9767, "[M+Cl]⁻/[M−H]⁻", "[M+Cl]⁻ / [M−H]⁻"], [46.0055, "[M+HCOO]⁻/[M−H]⁻", "[M+HCOO]⁻ / [M−H]⁻"]]
});
/** @param {number} dm difference in m/z @param {boolean} hr @param {string=} polarity "positive" | "negative" | unknown (then the positive list, as the map always did) */
function adductPair(dm, hr, polarity) {
  const v = Math.abs(dm), tol = hr ? 0.003 : 0.5, hit = (AD_PAIRS[polarity === "negative" ? "negative" : "positive"]).find(a => Math.abs(v - a[0]) <= tol);
  return hit ? { short: hit[1], full: hit[2] } : null;
}
const specPol = p => { const f = p._a && p._a.data && p._a.data[0] && p._a.data[0].f; return f ? f.polarity : undefined; };
// opens the sidebar tab of the neutral losses filtered on |dm|, or the adducts when dm is a usual adduct exchange
function dmOpen(dm, hr, polarity, losses) {
  const ad = !losses && !!adductPair(dm, hr, polarity), q = String(+Math.abs(dm).toFixed(hr ? 4 : 1));
  if (ad) CALCADD.showDelta(+Math.abs(dm).toFixed(hr ? 4 : 1));            // the Adducts tab, the differences open
  else if (window.BARRA) BARRA.setTab("losses", { q });
}
/** right click on the label of a measure: straight to the losses or adducts tab; true when the click was on a label */
function measCtx(p, px, py) {
  const l = (p._a && p._a.lbls || []).find(b => b.dm != null && px >= b.x && px <= b.x + b.w && py >= b.y && py <= b.y + b.h);
  if (l) dmOpen(l.dm, l.hr, specPol(p));
  return !!l;
}
function drawMeas(p, g, X, Y, W) {
  const m = p.meas; if (!m || p._exp && false) return;
  // zoom or scan changed: the measure is cancelled
  if (m.key == null) m.key = measKey(p); else if (m.key !== measKey(p)) { p.meas = null; return; }
  const ac = ecss("--accent"), x0 = M.l, x1 = W - M.r, hr = !!(p._a && p._a.hrp), lh = 13 * fz();
  g.save(); g.beginPath(); g.rect(x0, M.t - 1, x1 - x0, 400); g.clip();
  g.strokeStyle = g.fillStyle = ac; g.lineWidth = 1; g.font = fpx(12); g.textAlign = "center";
  const refIn = m.ref != null && X(m.ref) >= x0 && X(m.ref) <= x1, refW = g.measureText("ref.").width;
  // the labels of the peaks (already drawn) keep their place; the ruler looks for free ones
  const items = m.list.map((/** @type {Record<string, any>} */ q) => {
    const dd = Math.abs(q.b - q.a), ap = adductPair(dd, hr, specPol(p));
    const num = dd.toFixed(hr ? p._a.dec : 1);
    // «m/z» is a symbol of a quantity: italic, with the Δ and the number upright
    /** @type {[string, string][]} */ const parts = ap ? [[ap.short, ""]] : [["Δ", ""], ["m/z", "italic "], [" " + num, ""]];
    const ws = parts.map(([t, st]) => { g.font = fpx(12, st); return g.measureText(t).width; });
    return { q, dd, ap, num, parts, ws, w: ws.reduce((u, v) => u + v, 0) };
  });
  g.font = fpx(12);
  const obs = (p._a.lbls || []).filter((/** @type {Record<string, any>} */ l) => l.m != null).map((/** @type {Record<string, any>} */ l) => ({ x: l.x, y: l.y, w: l.w, h: l.h }));
  const L = RIGHELLO.layout({ obs, x0, x1, top: M.t, base: Y(0), lh, ref: refIn ? { x: X(m.ref), w: refW } : null, items: items.map(it => ({ xa: X(it.q.a), xb: X(it.q.b), w: it.w })) });
  const vert = (/** @type {number} */ x, /** @type {[number, number][]} */ segs) => { g.beginPath(); for (const [a, b] of segs) { g.moveTo(x, a); g.lineTo(x, b); } g.stroke(); };
  if (refIn && L.ref) {
    g.setLineDash([4, 3]); vert(X(m.ref), RIGHELLO.pieces(X(m.ref), M.t + 2, Y(0), obs)); g.setLineDash([]);
    g.textAlign = "left"; g.fillText("ref.", L.ref.x, L.ref.y);
  }
  items.forEach((it, i) => {
    const q = it.q, xa = X(q.a), xb = X(q.b), { y, bx, va, vb } = L.items[i];
    g.setLineDash([2, 3]); g.globalAlpha = .55; vert(xa, va); vert(xb, vb); g.setLineDash([]); g.globalAlpha = 1;
    g.lineWidth = 1.4; g.beginPath(); g.moveTo(xa, y - 4); g.lineTo(xa, y + 4); g.moveTo(xa, y); g.lineTo(xb, y); g.moveTo(xb, y - 4); g.lineTo(xb, y + 4); g.stroke(); g.lineWidth = 1;
    let cx = bx; g.textAlign = "left"; g.lineJoin = "round";
    it.parts.forEach(([t, st], j) => { g.font = fpx(12, st); g.lineWidth = 3; g.strokeStyle = ecss("--panel"); g.strokeText(t, cx, y - 5); g.fillStyle = ac; g.fillText(t, cx, y - 5); cx += it.ws[j]; });
    g.font = fpx(12); g.strokeStyle = ac; g.lineWidth = 1;
    // the label is a target of the hover box and of the right click (eventi.js)
    const fv = `<i>m/z</i> ${it.num}`;
    (p._a.lbls = p._a.lbls || []).push({ x: bx - 3, y: y - 5 - 13 * fz(), w: it.w + 6, h: 5 + 13 * fz(), dm: it.dd, ap: it.ap, hr, tip: it.ap ? `<b>${it.ap.full}</b>, Δ${fv}<div class="sm">${I18N.t("spec.dm.tip.ad")}</div>` : `Δ${fv}<div class="sm">${I18N.t("spec.dm.tip.ls")}</div>` });
  });
  g.restore();
}
// a click on the spectrum (no drag): the ruler picks the nearest visible label, else the nearest peak
function specClick(p, px, py) {
  if (p.uv) return;
  if (window.XICBTN && XICBTN.click(p, px, py)) return;
  if (!p._a || !p._a.snap) return;
  if (!(p.rul || (p.meas && p.meas.ref != null))) { if (window.PEAKINFO) PEAKINFO.click(p, px, py); return; }      // no ruler: a click on a peak pins or removes its label
  // the m/z labels are the targets (start and end alike): the nearest one within 34 px, whatever the height of the click
  /** @type {any} */ let lb = null, bd = 34;
  (p._a.lbls || []).forEach(l => { if (l.m == null) return; const d = Math.abs(l.x + l.w / 2 - px); if (d < bd) { bd = d; lb = l; } });
  if (lb) { measClick(p, lb.m); return; }
  const s = p._a.snap(px); if (s) measClick(p, s.m);
}
function measMenu(p, m) {                          // entries of the right-click menu of the spectrum
  const out = [{ label: I18N.t("spec.measure"), fn: () => measSet(p, m) }];
  if (p.meas && p.meas.list.length) p.meas.list.slice(-3).forEach(q => {
    const d = Math.abs(q.b - q.a).toFixed(p._a && p._a.hrp ? Math.min(4, p._a.dec) : 1);
    out.push({
      label: I18N.t("spec.measure.toLosses", { d }),
      tip: I18N.t("spec.measure.toLosses.tip"),
      fn: () => dmOpen(Math.abs(q.b - q.a), !!(p._a && p._a.hrp), specPol(p), true)
    });
  });
  if (p.meas && p.meas.list.length) for (const z of [1, 2, 3, 0]) out.push({ label: I18N.t(z ? "spec.loss.z" : "spec.loss.zUnk", { z }), fn: () => lossDo(p, L => L.setCharge(p, z)) });
  if (p.level === 1 && !p.uv && m != null && (p.rul || p.meas)) out.push({ label: I18N.t("spec.rel.open", { mz: m.toFixed(p._a && p._a.hrp ? Math.min(4, p._a.dec) : 1) }), fn: () => lossDo(p, L => L.related(p, m)) });
  if (p.meas) out.push({ label: I18N.t("spec.measure.clear"), fn: () => measClear(p) });
  return out;
}

// ---------------------------------------------------------------- parameters of the spectrum
function specParams(p, btn, fromMenu = false) {
  const old = p.el.querySelector(".sp-pop"); if (old) { old.remove(); return; }
  const pop = document.createElement("div"); pop.className = "sp-pop";
  const cur = { rel: specRel(p), thr: p.thr ?? SPEC_DEF.thr, nlab: p.nlab ?? SPEC_DEF.nlab, dec: p.dec ?? (p._a ? p._a.dec : SPEC_DEF.dec) };
  pop.innerHTML = `<label title="${I18N.t("spec.par.thr.title")}">${I18N.t("spec.par.thr", { input: `<input data-s="thr" data-num="0:100" value="${cur.thr}">` })}</label>
    <label title="${I18N.t("spec.par.nlab.title")}">${I18N.t("spec.par.nlab", { input: `<input data-s="nlab" data-num="1:60 i" value="${cur.nlab}">` })}</label>
    <label title="${I18N.t("spec.par.ymax.title")}">${I18N.t("spec.par.ymax", { input: `<input data-s="ymaxFix" data-num=">0 v" inputmode="decimal" placeholder="${I18N.t("spec.par.ymax.auto")}" value="${p.ymaxFix || ""}">` })}</label>
    <label>${I18N.t("spec.par.dec", { select: `<select data-s="dec">${(p._a && p._a.hrp ? [0, 1, 2, 3, 4, 5] : [0, 1, 2]).map(n => `<option ${cur.dec === n ? "selected" : ""}>${n}</option>`).join("")}</select>` })}</label>
    <label title="${I18N.t("spec.par.sticks.title")}">${I18N.t("spec.par.sticks", { select: `<select data-s="sty">${Object.keys(STY_KEYS).map(k => `<option value="${k}" ${(specStyle(p) || "auto") === k ? "selected" : ""}>${I18N.t(STY_KEYS[k])}</option>`).join("")}</select>` })}</label>
    <fieldset class="rdg"${cur.rel ? "" : ` title="${I18N.t("spec.nrm.why")}"`}><legend>${I18N.t("spec.nrm.label")}</legend>${Object.keys(NRM_KEYS).map(k => `<label><input type="radio" name="nrm" data-s="nrm" value="${k}" ${(p.nrm || "auto") === k ? "checked" : ""}${cur.rel ? "" : " disabled"}> ${I18N.t(NRM_KEYS[k])}</label>`).join("")}</fieldset>
    <label title="${I18N.t("disp.dots.title")}"><input data-s="dots" type="checkbox" ${p.dots ? "checked" : ""}> ${I18N.t("disp.dots")}</label>
    <output class="sp-count" aria-live="polite"></output>
    <button data-s="reset" title="${I18N.t("spec.par.reset.title")}">${I18N.t("spec.par.reset")}</button>`;
  const pr = p.el.getBoundingClientRect(), br = btn.getBoundingClientRect();
  p.el.appendChild(pop); pop.style.left = Math.max(4, Math.min(br.left - pr.left, p.el.clientWidth - pop.offsetWidth - 6)) + "px"; pop.style.top = br.bottom - pr.top + 4 + "px";
  const count = pop.querySelector(".sp-count");
  const showCount = () => { const n = p._a && p._a.lblN; if (count) count.textContent = n ? I18N.t("spec.par.count", { shown: n[0], total: n[1] }) : ""; };
  const apply = () => { Promise.resolve(draw(p)).then(showCount); uiSave(); };     // draw is async: the count is read once the labels exist
  showCount();
  pop.querySelectorAll("[data-s]").forEach(x => {
    const k = x.dataset.s;
    if (k === "reset") x.onclick = () => { COMMANDS.run("spec.display", p, () => { p.sticks = false; p.sty = null; p.nrm = null; p.dots = false; p.thr = SPEC_DEF.thr; p.nlab = SPEC_DEF.nlab; p.dec = null; p.ymaxFix = null; }); pop.remove(); specParams(p, btn, fromMenu); apply(); };
    else x.onchange = () => {
      COMMANDS.run("spec.display", p, () => {
        if (k === "sty") { p.sty = x.value === "auto" ? null : x.value; p.sticks = false; }
        else if (k === "nrm") p.nrm = x.value === "auto" ? null : x.value;
        else if (k === "dots") p.dots = x.checked;
        else if (k === "ymaxFix") { const v = CAMPI.num(x.value); p.ymaxFix = v && v > 0 ? v : null; if (p.ymaxFix) p.lock = null; AZIONI.refresh({ view: p.type, p }); }      // typed top of the intensity axis; empty = automatic
        else p[k] = Math.max(k === "nlab" ? 1 : 0, Math.min(k === "thr" ? 100 : k === "nlab" ? 60 : 5, Math.round(numIt(x.value) || 0)));
      });
      apply();
    };
  });
  closeOutside(pop, e => btn.contains(e.target), undefined, true);
  window.CLOSABLE?.add(pop, () => pop.remove(), btn); pop.addEventListener("restored", () => { const f = pop.contains(document.activeElement); pop.remove(); if (f) btn.focus({ preventScroll: true }); });
  // Reset builds a fresh popup. Carry the keyboard policy only for the graph menu.
  const focusFromMenu = () => {
    fromMenu = true;
    const threshold = pop.querySelector('[data-s="thr"]');
    if (threshold instanceof HTMLInputElement) threshold.focus({ preventScroll: true });
    pop.addEventListener("keydown", e => {
      if (e.key === "Escape" && !e.defaultPrevented && !e.isComposing) p.cv.focus({ preventScroll: true });
    });
  };
  if (fromMenu) focusFromMenu();
  return { focusFromMenu };
}

// ---------------------------------------------------------------- linked time axes: the panels with the chain on share the interval of time
function syncT(p) {
  const key = JSON.stringify(p.zoom || null); if (p._zs === key) return; p._zs = key;
  if (fsPanel()) return;                                         // full screen: the other panels keep their zoom
  tabPanels().filter(q => q !== p && q.tl && q.type !== "spec" && q.type !== "map" && JSON.stringify(q.zoom || null) !== key)
    .forEach(q => { q.zoom = p.zoom ? [...p.zoom] : null; q._zs = key; draw(q); });
}
function toggleTl(p) {
  p.tl = !p.tl; AZIONI.refresh({ view: p.type, p });
  if (p.tl) { const o = tabPanels().find(q => q !== p && q.tl && q.type !== "spec" && q.type !== "map"); if (o) { p.zoom = o.zoom ? [...o.zoom] : null; p._zs = JSON.stringify(p.zoom || null); takeDelay(p); if (window.DISP && DISP.pdaHere(p)) ctl(p); draw(p); } }
  uiSave();
}

// ---------------------------------------------------------------- the isolation window of the MS2 shown
// One MS2 scan: a light band over its isolation window and a dashed line on its precursor, read from `/api/scan` (the engine's answer, cached by
// file and scan). More than one scan (an average): no band, the windows may differ.
// While the answer is on its way the map holds the set of the panels that wait for it.
const WIN_CACHE = /** @type {Map<string, Bag | Set<Bag>>} */ (new Map());
/** @param {Bag} p @param {CanvasRenderingContext2D} g @param {(v: number) => number} X @param {Bag} d0 @param {Bag} f @param {number} H */
function drawWindow(p, g, X, d0, f, H) {
  p._win = null; p._prec = null;
  if (!(p.level > 1) || d0.scans !== 1 || d0.sid == null || !f) return;
  const key = FILEMEM.id(f) + "|" + d0.sid, j = d0.scan || WIN_CACHE.get(key);
  if (!j) {
    const wait = new Set([p]); WIN_CACHE.set(key, wait);
    J(`api/scan?k=${f.k}&sid=${d0.sid}` + (window.HR ? HR.q() : "")).then((/** @type {Bag} */ r) => { WIN_CACHE.set(key, r); wait.forEach(q => draw(q)); }, () => WIN_CACHE.delete(key));
    return;
  }
  if (j instanceof Set) { j.add(p); return; }
  const product = window.TITOLI?.fixedScan(f) === "PREC";          // the file states the fixed product where a product-ion scan has its precursor
  if (j.prec > 0 && !product) p._prec = j.ion ?? j.prec;          // the library search needs it (LIB.queryOf) when neither the scan nor the panel names a precursor
  if (j.lo == null || j.hi == null) return;
  p._win = j;
  if (product) return;
  const a = p._a, x0 = Math.max(j.lo, a.x0), x1 = Math.min(j.hi, a.x1);
  g.save();
  if (x1 > x0) { g.globalAlpha = 0.12; g.fillStyle = ecss("--accent"); g.fillRect(X(x0), M.t, Math.max(1, X(x1) - X(x0)), H - M.b - M.t); }
  g.restore();
  if (j.lo > a.x1 || j.hi < a.x0) {          // the window is outside the view: a mark on the edge that points to it, with its limits
    const right = j.lo > a.x1, t = (right ? "" : "◀ ") + j.lo + "–" + j.hi + (right ? " ▶" : "");
    g.save(); g.font = fpx(10); g.fillStyle = ecss("--accent"); g.textAlign = right ? "right" : "left";
    // Try the nearest gap to the edge on the same row before stepping down below a peak label.
    const m = g.measureText(t), left = X(a.x0) + 4, end = X(a.x1) - 4;
    /** @type {Bag[]} */ const labels = [...a.lbls].sort((u, v) => right ? v.x - u.x : u.x - v.x);
    let x = right ? end : left, y = M.t + 12;
    for (let row = 0; row <= labels.length; row++) {
      x = right ? end : left;
      let below = Infinity;
      for (const l of labels) {
        if (l.y >= y + m.actualBoundingBoxDescent || l.y + l.h <= y - m.actualBoundingBoxAscent) continue;
        if (x + m.actualBoundingBoxRight <= l.x || x - m.actualBoundingBoxLeft >= l.x + l.w) continue;
        x = right ? l.x - m.actualBoundingBoxRight - 3 : l.x + l.w + m.actualBoundingBoxLeft + 3;
        below = Math.min(below, l.y + l.h + m.actualBoundingBoxAscent + 3);
      }
      if (right ? x - m.width >= left : x + m.width <= end) break;
      if (below + m.actualBoundingBoxDescent > H - M.b) { x = right ? end : left; break; }
      y = below;
    }
    g.fillText(t, x, y); g.restore();
  }
  const mid = (j.lo + j.hi) / 2;          // what the instrument isolated is the centre of its window, not the «selected ion» of the trailer (it may differ by an isotope)
  if (!f.dda && j.prec != null && mid >= a.x0 && mid <= a.x1) {          // a DDA panel draws its precursor line itself (dda-marcatori.js)
    g.save(); g.strokeStyle = ecss("--accent"); g.lineWidth = 1; g.setLineDash([4, 3]); g.beginPath(); g.moveTo(X(mid), H - M.b); g.lineTo(X(mid), M.t); g.stroke(); g.restore();
  }
}

// The list can change while a spectrum is on its way (the session replaces the provisional trace, a file is removed): its number then means another file, or none.
const stillOpen = (/** @type {Bag} */ f) => E.files[f.k]?.file === f.file;
// The spectrum of one of the files drawn. The window of the panel is the one of the file clicked, for a single high-resolution scan thinner than the time between two scans: the other files of an overlay
// have no scan in it, so each gives its nearest one, if its run covers that time. An average chosen by the user keeps its interval.
async function specOfFile(p, q, several, bg) {
  const { r0, r1, level, averageWindow: w } = p, pr = prk(q.prec, p.filt), t = (r0 + r1) / 2, f = q.f;
  const flt = (q.prec != null && q.prec !== "" ? `&precursor=${q.prec}` : "") + (p.filt ? `&filter=${encodeURIComponent(p.filt)}` : "");
  if (f.no_times && p.sid != null) {          // no time tells the scans of this file apart: the row of the scan does (banco-scans.js)
    const own = await getSpec(f.k, r0, r1, level, pr, bg, p.sid);
    if (own.scans) return own;                // another level or another file was chosen since: that row is not in it
  }
  const d = await getSpec(f.k, r0, r1, level, pr, bg);
  if (!several || d.scans !== 0 || w?.[0] === r0 && w?.[1] === r1 || t < f.rt_min - NEAR || t > f.rt_max + NEAR || !stillOpen(f)) return d;
  const n = await J(`api/nearest_scan?k=${f.k}&rt=${t}&level=${level || 1}${flt}`).catch(() => null);
  return n?.rt == null ? d : getSpec(f.k, n.rt - NEAR, n.rt + NEAR, level, pr, bg);
}

// ---------------------------------------------------------------- one line under the spectrum: which scan it is
/** The number of the instrument (`no`, the one the MS2 beside it calls its parent) and the place `i` among the `n` scans drawn; the place alone when the two are the same.
 * @param {number | undefined} no @param {number} i @param {number} [n] */
function scanPlace(no, i, n) {
  const at = { i: i + 1, of: n ? "/" + n : "" };
  return no != null && no !== i + 1 ? I18N.t("spec.scanLine.no", { no, ...at }) : I18N.t("spec.scanLine.one", at);
}
function scanLine(p, data, d0) {
  // only what the title does not say: which scan(s), and for MSn the collision energy (the title already names the precursor)
  if (d0.scans === 0) d0 = (data.find(x => x.d.scans) || data[0]).d;          // overlaid files: the first one can have no scan at this time
  const f = data[0].f, parts = [], i = p.si != null ? p.si : d0.i0, n = d0.n;
  parts.push(d0.scans === 1 && i != null ? scanPlace(d0.no, i, n) : I18N.t("spec.scanLine.avg", { n: d0.scans }));
  if (p.level > 1) { const ce = p.prec != null ? ((f.ms2_exps || []).find(x => Math.abs(x.prec - p.prec) < 0.6) || {}).ce : null; if (ce != null) parts.push(I18N.t("spec.scanLine.ce", { ce: +(+ce).toFixed(2) })); }
  const w = p._win; if (w) parts.push(I18N.t(window.TITOLI?.fixedScan(f) === "PREC" ? "spec.scanLine.prod" : "spec.scanLine.win", { lo: w.lo, hi: w.hi }));
  return parts.join(" · ") + lossNote(p);          // the measure of the ruler, after the scan (spettro-perdita.js)
}

// Only MS² loads the annotation UI. Drawing and the ruler work even if the module is unavailable.
/** @type {typeof import("./ms2-annotations.js") | undefined} */
let ms2Annotations;
/** @param {Pannello} p */
function ms2Prepare(p) {
  if (p.level > 1) window.SPIDENT ? SPIDENT.sync(p) : loadScript("m:spettro-ident.js");      // «Identify in library» and its first answer follow the scan (spettro-ident.js, loaded with the first MS² panel)
  if (p.level !== 2 || p.uv) return;
  if (ms2Annotations) return ms2Annotations.prepare(p);
  const a = p._a, token = p._tok;
  import("./ms2-annotations.js").then(m => {
    ms2Annotations = m;
    if (p._a === a && p._tok === token && p.level === 2 && !p.uv) m.prepare(p);
  }, () => {});
}

// The two lines of each label share one hit target. Reserve the wider line first,
// so a weak neighbour can never cover the formula of a stronger peak.
/** @param {Pannello} p @param {CanvasRenderingContext2D} g @param {(m:number) => number} AK
 * @param {boolean} lk @param {((j:number) => boolean) | null} hid0 @param {Map<number,string> | undefined} chem */
function spectrumPeakLabels(p, g, AK, lk, hid0, chem) {
  const { data, X, Y, W, x0, x1, ymin, ymax, dec: DEC } = p._a, d0 = data[0].d, /** @type {[number, number][]} */ pk = [];
  const top0 = topAbs(d0.y), thr = (p.thr ?? 5) / 100 * top0, NL = p.nlab ?? 10;       // labels: only the peaks above the threshold, at most NL
  { const lab = (/** @type {number} */ j) => { const m = d0.mz[j]; if (m >= x0 && m <= x1 && Math.abs(d0.y[j]) >= thr && d0.y[j] <= ymax && d0.y[j] >= ymin && !(hid0 && hid0(j))) pk.push([m, d0.y[j]]); };
    if (data[0].tall && !p.zoomY && !lk) data[0].tall.forEach(lab); else { const [a0, a1] = spanOf(d0.mz, x0, x1); for (let j = a0; j < a1; j++) lab(j); } }      // too many peaks: the tallest of each column hold every label (a shorter one shares its pixel)
  // optional second-line fields (display options «charge», «resolution»): the engine's answer for this spectrum, asked once; the panel is drawn again when it arrives
  /** @type {{ z: Map<string, number>, r: Map<string, number> } | null} */ let lf = null;
  if ((p.lblz || p.lblr) && p._a.hrp && !p.uv) {
    if (window.SPECDC) lf = SPECDC.fields(p);
    else if (!p._lfLoad) { p._lfLoad = true; loadScript("spec-deconv.js").then(() => draw(p), () => { p._lfLoad = false; }); }
  }
  const pinned = window.PEAKINFO ? PEAKINFO.pinned(p, pk, d0, x0, x1, ymin, ymax) : []; pk.sort((a, b) => Math.abs(b[1]) - Math.abs(a[1]));
  /** @type {{ x: number, w: number }[]} */ const used = [];
  g.fillStyle = ecss("--ink"); g.textAlign = "center"; g.font = fpx(12);
  const figurePaint = { l:M.l, r:M.r, t:M.t, b:M.b, ink:g.fillStyle, size:parseFloat(g.font) };
  /** @type {Bag[]} */ const lbls = []; p._a.lbls = lbls;                      // clickable labels: hover draws a small box, right click opens the menu
  for (const [m, y] of [...pinned, ...pk.slice(0, 40)]) {
    const px = X(m), t = m.toFixed(DEC), pin = pinned.some((/** @type {number[]} */ v) => v[0] === m);
    const key = m.toFixed(5), zz = lf && p.lblz ? lf.z.get(key) : undefined, rr = lf && p.lblr ? lf.r.get(key) : undefined;
    const fo = [subText(chem ? chem.get(m) : p.fm?.find((/** @type {Bag} */ z) => Math.abs(z.m - m) < 1e-4)?.text), zz ? I18N.t("lblf.z.short", { z: zz }) : "", rr ? I18N.t("lblf.r.short", { r: I18N.num(rr, 0) }) : ""].filter(Boolean).join(", "), up = fo ? 13 * fz() : 0;
    let w = g.measureText(t).width;
    if (fo) { g.font = fpx(11, "italic "); w = Math.max(w, g.measureText(fo).width); g.font = fpx(12); }
    const tx = Math.max(M.l + w / 2 + 2, Math.min(W - M.r - w / 2 - 2, px));      // the text stays inside the plot: at the edge it would cover the numbers of the axis
    if ((!pin && used.length - pinned.length >= NL) || ((!pin || chem) && used.some(u => Math.abs(u.x - tx) < (u.w + w) / 2 + 8))) continue;
    if (chem && (px - w / 2 < 0 || px + w / 2 > W)) continue;
    used.push({ x: tx, w });
    // the label clears the tallest bar under its own width (a taller neighbour must not cross the text)
    let yb = Y(y > 0 ? Math.min(y * AK(m), ymax) : y); if (y > 0) { const sx = (/** @type {number} */ a0, /** @type {number} */ a1) => { let lo = a0, hi = a1; while (lo < hi) { const mid = (lo + hi) >> 1; if (X(d0.mz[mid]) < tx - w / 2 - 3) lo = mid + 1; else hi = mid; } return lo; }; const [s0, s1] = spanOf(d0.mz, x0, x1); for (let j = sx(s0, s1); j < s1 && X(d0.mz[j]) <= tx + w / 2 + 3; j++) { const yy = Y(Math.min(d0.y[j] * AK(d0.mz[j]), ymax)); if (d0.y[j] > 0 && yy < yb) yb = yy; } }
    if (fo) yb = Math.max(yb, 4 + up + 12 * fz());
    const ly = y < 0 ? Y(y) + 15 : yb - 4 - up;
    if (y >= 0) { g.save(); g.lineJoin = "round"; g.lineWidth = 3; g.strokeStyle = ecss("--panel"); g.strokeText(t, tx, ly); g.restore(); }   // halo: keeps the digits legible where a trace passes near
    g.fillText(t, tx, ly);
    if (fo) { g.save(); g.font = fpx(11, "italic "); g.fillStyle = ecss("--accent"); g.lineWidth = 3; g.strokeStyle = ecss("--panel"); g.strokeText(fo, tx, yb - 4); g.fillText(fo, tx, yb - 4); g.restore(); }
    lbls.push({ m, x: tx - w / 2 - 3, y: y < 0 ? Y(y) + 3 : yb - 4 - up - 12 * fz(), w: w + 6, h: 3 + up + 12 * fz(), formula: fo, tip: (spectrumPeakTip(p, px) || { html: "" }).html }); }
  g.font = fpx(12);
  p._a.lblN = [lbls.length, pk.length + pinned.length];                    // shown of candidates: the parameters popup reports it
  return figurePaint;
}

// Build MS² submenus from the resolved registry rows so each command keeps the
// picked peak, shortcut and disabled reason. Never infer a loss from a delta.
/** @param {any[]} items @param {string} lab */
function ms2MenuRows(items, lab) {
  if (!window.MENUSUB) return items;
  const rows = items.filter(it => it !== "-" && !it.off);
  const out = /** @type {any[]} */ ([]), used = new Set();
  const take = (/** @type {string} */ id) => {
    for (const row of rows) if (row.id === id) { out.push(row); used.add(row); }
  };
  /** @param {string} id @param {string} label @param {string} icon @param {any[]} children */
  const group = (id, label, icon, children) => {
    if (!children.length) return;
    children.forEach(it => used.add(it));
    const ruler = children.findIndex(x => x.id === "spec.measure");
    out.push({ id, label, scope: id === "menu.more" ? "panel" : "point", icon: AZIONI_ICONE.svg(icon),
      sub: () => children.map((item, index) => ms2Subcommand(item, index === ruler ? lab : "")) });
  };
  take("spec.lib");
  const note = rows.find(it => it.id === "spec.annotate");
  if (note) note.aria = note.label = I18N.t("ctx.ms2.note");
  out.push("-");
  group("menu.ms2Formulas", I18N.t("ctx.ms2.formulas"), "formula", rows.filter(it => ["spec.ms2Formulas", "spec.generate", "spec.glycan", "spec.fmClear", "spec.iso", "spec.deconv"].includes(it.id)));
  group("menu.ms2Losses", I18N.t("ctx.spec.losses"), "measure", rows.filter(it => it.id === "spec.ms2Losses" || it.id === "spec.measure"));
  // Active isotope controls stay directly accessible until the overlay is removed.
  ["spec.isoView", "spec.isoOff", "spec.cont"].forEach(take);
  out.push("-");
  take("panel.dl");
  take("spec.disp");
  const extra = rows.filter(it => !used.has(it));
  out.push(...extra.filter(it => it.sub));
  group("menu.more", I18N.t("ctx.spec.more"), "list", extra.filter(it => !it.sub).flatMap(it => it.fila ? it.fila.filter((/** @type {any} */ r) => !r.off) : [it]));
  return out;
}

// Only the first ruler command sets a reference. Later rows look up existing differences.
/** @param {any} item @param {string} lab */
function ms2Subcommand(item, lab) {
  const measure = lab && item.id === "spec.measure";
  const name = measure ? I18N.t("ctx.spec.measureFrom", { mz: lab }) : item.label;
  return { id: item.id, name, aria: measure ? name : item.aria, key: item.key, run: item.fn,
    dis: item.dim ? item.tip || name : "", ...(item.check == null ? {} : { check: item.check }) };
}

// ---------------------------------------------------------------- actions of the right-click menu of the spectrum (registry actions/1, azioni.js)
// c = { view: "spec", p, a: p._a, m: the picked m/z or null, has, lab: m/z as text, e: the event, px, py, pol }; the modules add theirs (dda.js, liste.js, libreria.js…)
/** @typedef {{ view: string, p: any, a: any, m: number, has: boolean, lab: string, e: any, px: number, py: number, pol: any }} CtxSpec */
(() => {
  const S = ["spec"], T = I18N.t.bind(I18N);
  /** @param {any} o */
  const reg = o => AZIONI.register({ views: S, ...o });
  for (const [id, iconKey] of [["spec.ms2Formulas", "formula"], ["spec.ms2Losses", "measure"]]) {
    reg({ id, iconKey, group: "gen", order: -1, visible: (/** @type {CtxSpec} */ c) => c.p.level === 2 && !c.p.uv && !!window.MENUSUB,
      rows: (/** @type {CtxSpec} */ c) => ms2Annotations?.commands(c, id) || [] });
  }
  // glycan compositions of the picked peak, or of the precursor of an MS² scan (glycan.js, loaded at the first use);
  // a rare command: in the last group, so a long menu keeps the frequent ones («Average MS2 of ion») on its first level
  reg({ id: "spec.glycan", iconKey: "formula", group: "learn", visible: (/** @type {CtxSpec} */ c) => !!c.a?.hrp && !c.p.uv && c.p.level < 3,
    available: (/** @type {any} */ c) => c.has || c.p.level === 2, name: () => T("ctx.gly.open"), tip: () => T("ctx.gly.tip"),
    run: (/** @type {any} */ c) => import("./glycan.js").then(m => m.open(c), () => info(T("err.glycan.load"))) });
  reg({ id: "spec.copy", group: "value", available: /** @param {any} c */ c => c.has, tip: /** @param {any} c */ c => c.has ? "" : T("ctx.spec.nopeak"),
    name: () => T("ctx.spec.copy"), aria: /** @param {any} c */ c => T("ctx.spec.copy.aria", { mz: c.lab }), run: /** @param {any} c */ c => { clipboardCopy({ "text/plain": c.lab }).then(() => nearMsg(T("int.copy.done")), () => nearMsg(T("mapnav.copyFail"))); } });
  // low resolution: the product-ion spectrum of a precursor peak of the Full Scan
  reg({ id: "spec.extractMs2", group: "xic", visible: /** @param {any} c */ c => c.p.level === 1 && !c.a?.hrp, needs: "ms2lr", available: /** @param {any} c */ c => c.has && !!ms2OfPeak(c.p, c.m), name: () => T("ctx.spec.extractMs2"), aria: /** @param {any} c */ c => T("ctx.spec.extractMs2.aria", { mz: c.lab }),
    run: /** @param {any} c */ c => { const e2 = ms2OfPeak(c.p, c.m); if (e2) extractMs2(c.p, e2); } });
  reg({ id: "spec.xic", group: "xic", shortcut: { key: "x", where: "chart", label: "scorc.xic" }, available: /** @param {any} c */ c => c.has, tip: /** @param {any} c */ c => c.has ? "" : T("ctx.spec.nopeak"), name: /** @param {any} c */ c => T("ctx.spec.xic", { mz: c.lab }), run: /** @param {any} c */ c => xicDirect(c.m, c.p) });
  // the double click on a peak: its MS2 when a scan of that precursor exists (tolerance of the Banco in HR, 0.6 in unit resolution), otherwise its XIC (not a menu entry)
  reg({ id: "spec.peak", group: "xic", menu: false, shortcut: { key: "Enter", where: "chart", label: "scorc.picco" }, available: /** @param {any} c */ c => !!c.has, doubleClick: /** @param {any} c */ c => !!c.has, doubleClickOrder: 6, run: /** @param {any} c */ c => {
    const id = c.a?.hrp ? "spec.ms2" : "spec.extractMs2", a = AZIONI.get(id);
    if (a && AZIONI.ready(a, c)) AZIONI.run(id, c); else AZIONI.run("spec.xic", c);
  } });
  // the m/z on an XIC already open: one row per XIC, or one row that lists them when they are more than 3
  reg({ id: "spec.overlay", group: "xic", rows: /** @param {any} c */ c => {
    const xs = tabPanels().filter(q => q.type === "xic"), tip = T("ctx.spec.overlay.tip");
    /** @param {any} q */
    const ov = q => ({ name: T("ctx.spec.overlay", { name: xicName(q), n: q.num || "?" }), tip, dim: !c.has, run: () => xicDirect(c.m, c.p, q) });
    if (xs.length > 3) return [{ name: T("ctx.spec.overlayMany"), tip, dim: !c.has, run: () => menu({ preventDefault() {}, clientX: c.e.clientX, clientY: c.e.clientY }, xs.map(ov).map(o => ({ label: o.name, tip, fn: o.run }))) }];
    return xs.map(ov);
  } });
  reg({ id: "spec.measure", group: "tools", rows: /** @param {any} c */ c => measMenu(c.p, c.m).map((o, i) => ({ name: o.label, tip: o.tip, dim: i === 0 && !c.has, run: o.fn })) });
  // the m/z in the Lists panel (contaminants and other lists), with the polarity and resolution of the spectrum
  reg({ id: "spec.cont", group: "cont", order: 0, visible: () => !!window.BARRA, available: /** @param {any} c */ c => c.has, name: () => T("ctx.spec.cont"), aria: /** @param {any} c */ c => T("ctx.spec.cont.aria", { mz: c.lab }),
    run: /** @param {any} c */ c => { if (window.LISTE) LISTE.open({ mz: c.m, polarity: c.pol, hr: !!c.a?.hrp }); } });
  reg({ id: "spec.annotate", group: "tools", available: /** @param {any} c */ c => c.has, name: () => T("ctx.spec.annotate"),
    run: /** @param {any} c */ async c => { const v = await ask(T("ctx.spec.annotate.prompt", { mz: c.lab }), ""); if (v) { COMMANDS.run("spec.annotation", c.p, () => c.p.anns.push({ x: c.m, text: v })); draw(c.p); } } });
  reg({ id: "spec.iso", group: "tools", name: () => T("ctx.spec.iso"), run: /** @param {any} c */ c => isoAsk(c.p, c.e) });
  reg({ id: "spec.isoView", group: "tools", available: /** @param {any} c */ c => !!c.p.iso && !c.p.iso.only, name: /** @param {any} c */ c => T(c.p.iso && c.p.iso.view === "mirror" ? "ctx.spec.isoOver" : "ctx.spec.isoMirror"), run: /** @param {any} c */ c => { COMMANDS.run("spec.isotopes", c.p, () => { c.p.iso.view = c.p.iso.view === "mirror" ? "overlay" : "mirror"; }); draw(c.p); } });
  reg({ id: "spec.isoTable", group: "tools", available: /** @param {any} c */ c => !!c.p.iso && !c.p.iso.only && !!c.p._isoFit, name: () => T("ctx.spec.isoTable"), run: /** @param {any} c */ async c => { await loadScript("iso-table.js"); ISOTAB.open(c.p); } });
  reg({ id: "spec.isoCsv", group: "tools", menu: false, download: true, available: /** @param {any} c */ c => !!c.p.iso && !c.p.iso.only && !!c.p._isoFit, name: () => T("iso.tab.dl"), run: /** @param {any} c */ async c => { await loadScript("iso-table.js"); await ISOTAB.save(c.p); } });
  reg({ id: "spec.deconv", group: "tools", visible: /** @param {any} c */ c => !!c.a?.hrp && !c.p.uv, name: () => T("ctx.spec.deconv"), tip: () => T("ctx.spec.deconv.tip"), run: /** @param {any} c */ async c => { await loadScript("spec-deconv.js"); SPECDC.open(c.p); } });
  for (const [id, f] of /** @type {[string, "xlsx" | "svg"][]} */ ([["spec.isoXlsx", "xlsx"], ["spec.isoSvg", "svg"]])) reg({ id, group: "tools", menu: false, download: true, available: /** @param {any} c */ c => !!c.p.iso && !c.p.iso.only && !!c.p._isoFit, name: () => T(f === "svg" ? "iso.tab.dl.svg" : "iso.tab.dl.xlsx"), run: /** @param {any} c */ async c => { await loadScript("iso-table.js"); await ISOTAB.file(c.p, f); } });
  reg({ id: "spec.isoOff", group: "tools", available: /** @param {any} c */ c => !!c.p.iso, name: () => T("ctx.spec.isoOff"), run: /** @param {any} c */ c => { COMMANDS.run("spec.isotopes", c.p, () => { c.p.iso = null; }); draw(c.p); } });
  // a spectrum that follows its chromatogram can be frozen; a frozen one can follow it again
  /** @param {any} p */
  const srcOf = p => p.src && E.panels.find(q => q.id === p.src && q.el);
  // the double click on a spectrum that is not zoomed: the whole spectrum, free axes, no measures (not a menu entry)
  reg({ id: "spec.full", group: "zoom", menu: false, doubleClick: () => true, doubleClickOrder: 9, run: /** @param {any} c */ c => {
    const p = c.p; pushZh(p); p.lock = null;       // the zoom step keeps the ruler of the view (meas, rul): the undo brings it back
    if (p.meas || p.rul) { p.meas = null; p.rul = false; AZIONI.refresh({ view: p.type, p }); }
    p.zoom = null; p.zoomY = null; p.sel = null; draw(p);
  } });
  reg({ id: "spec.freeze", views: ["spec", "uv"], group: "link", order: 2, visible: /** @param {any} c */ c => !!c.p.link, name: () => T("ctx.spec.freeze"), run: /** @param {any} c */ c => { spLinkFreeze(c.p); uiSave(); } });
  reg({ id: "spec.relink", views: ["spec", "uv"], group: "link", order: 2, visible: /** @param {any} c */ c => !c.p.link && !!srcOf(c.p), name: () => T("ctx.spec.relink"), run: /** @param {any} c */ c => { const s = srcOf(c.p); if (s) spLinkFollow(c.p, s); } });
})();
// Esc, when nothing more urgent is open (azioni-esc.js): the pattern of the active spectrum goes, one undo step
ESC.registra({ id: "isotopi", prio: 60, aperto: () => S.view === "data" && !!E.active && E.active.type === "spec" && !!E.active.iso && !!E.active.el?.isConnected, chiudi: () => { const p = E.active; COMMANDS.run("spec.isotopes", p, () => { p.iso = null; }); draw(p); } });
// «Isotope pattern of formula…»: the form (iso-form.js) as a small window at the click
/** @param {any} p @param {any} [e] */
async function isoAsk(p, e) { await loadScript("iso-form.js"); ISOFORM.open(p, e); }
