// @ts-strict
// UV spectrum of the DAD / PDA (absorbance against wavelength), opened by a double click on the PDA map (mappa.js) or on the PDA trace (eventi.js).
// A "spec" panel with `uv: true`: the matrix of each file (api/map?kind=pda, read once and held with the file) is sliced in memory at r0..r1, one line per
// PDA sample shown in the source chromatogram; /api/uvspec when a reader gives the spectrum without the matrix, or when the map's matrix is a mean over blocks
// of rows (a long run): the spectrum is the one of the row asked for. Same axes machinery as the other graphs.
const T = (/** @type {string} */ k, /** @type {any} */ o = {}) => I18N.t(k, o);
// The engine flags an unknown optical scale on the TWC channel, including for derived bands.
const warned = new WeakSet();
/** @param {number[]} ks */
export const loadUvUnits = ks => Promise.all(ks.map(k => CANALI.canali(k).catch(() => null)));
/** @param {number} k */
const uvCounts = k => k != null && !!CANALI.find(k, "uv|twc")?.label.includes("(counts, unit unknown)");
/** @param {number[]} ks */
export function uvAxis(ks) {
  const counts = ks.filter(uvCounts);
  if (counts.some(k => !warned.has(E.files[k]))) {
    counts.forEach(k => warned.add(E.files[k]));
    toast(T("uv.noScale"));
  }
  return !counts.length ? T("uv.axis.y") : counts.length === ks.length ? T("uv.counts") : T("tdati.col.int");
}
/** @param {number} k @param {string} v */
const uvReading = (k, v) => uvCounts(k) ? v + " " + T("uv.counts") : T("hov.mau", { v });

/** @type {Map<string, Promise<any>>} */
const memo = new Map();

/** @param {number} k @param {number} r0 @param {number} r1 */
function load(k, r0, r1) {
  const key = `${FILEMEM.id(E.files[k])}|${r0}|${r1}`;
  if (!memo.has(key)) {
    const q = fetch(`api/uvspec?k=${k}&rt0=${r0}&rt1=${r1}`).then(async r => { const j = await r.json(); if (j.error) throw j; return j; });
    q.catch(() => memo.delete(key));
    if (memo.size > 300) memo.clear();
    memo.set(key, q);
  }
  return memo.get(key);
}
/** PDA matrix of a file already resolved: once present, any (r0, r1) is sliced in memory in the same frame (no request while a line is dragged). It belongs to the file, not to its place. @param {number} k */
const mat = k => FILEMEM.own(E.files[k]).uvMatrix;
/**
 * Mean UV spectrum of the rows with r0 <= t <= r1 of a PDA matrix (the nearest row when none falls inside); null for an empty matrix.
 * @param {any} A the object of getMap(k, "pda", "") @param {number} r0 @param {number} r1
 */
export function sliceUv(A, r0, r1) {
  if (!(A && A.nrt > 0 && A.nmz > 0 && A.m && A.m.length >= A.nrt * A.nmz)) return null;
  if (!A._nm) A._nm = Array.from({ length: A.nmz }, (_, j) => +(A.mz0 + j * A.dmz).toFixed(2));
  const lo = Math.min(r0, r1), hi = Math.max(r0, r1), t = (/** @type {number} */ i) => (A.nrt > 1 ? A.rt0 + i * (A.rt1 - A.rt0) / (A.nrt - 1) : A.rt0);
  let i0 = -1, i1 = -1;
  for (let i = 0; i < A.nrt; i++) if (t(i) >= lo && t(i) <= hi) { if (i0 < 0) i0 = i; i1 = i; }
  if (i0 < 0) { let b = 0; for (let i = 1; i < A.nrt; i++) if (Math.abs(t(i) - (lo + hi) / 2) < Math.abs(t(b) - (lo + hi) / 2)) b = i; i0 = i1 = b; }
  const n = i1 - i0 + 1, mau = new Array(A.nmz).fill(0);
  for (let i = i0; i <= i1; i++) for (let j = 0; j < A.nmz; j++) mau[j] += A.m[i * A.nmz + j];
  for (let j = 0; j < A.nmz; j++) mau[j] /= n;
  return { nm: A._nm, mau, rt0: t(i0), rt1: t(i1), n };
}
/** The trace of file k at the band nm ± hw (mean of the matrix columns inside it, one point per matrix row), from the matrix held in memory: no request. Null without a matrix or a column in the band.
 * @param {number} k @param {number} nm @param {number} hw @returns {{ rt: number[], y: number[] } | null} */
export function bandTrace(k, nm, hw) {
  const A = mat(k); if (!A || !(A.nrt > 0 && A.nmz > 0) || !A.m) return null;
  const c = []; for (let j = 0; j < A.nmz; j++) { const w = A.mz0 + j * A.dmz; if (Math.abs(w - nm) <= hw + 1e-9) c.push(j); }
  if (!c.length) return null;
  const rt = [], y = [];
  for (let i = 0; i < A.nrt; i++) { let a = 0; for (const j of c) a += A.m[i * A.nmz + j]; y.push(a / c.length); rt.push(A.nrt > 1 ? A.rt0 + i * (A.rt1 - A.rt0) / (A.nrt - 1) : A.rt0); }
  return { rt, y };
}
/** Loads the matrix of file k once; false when the file has none (a lone 1D trace, a non-wiff file). @param {number} k */
async function ensureMat(k) {
  const bag = FILEMEM.own(E.files[k]); if (bag.uvMatrix) return true;
  try { const A = await getMap(k, "pda", ""); if (A && A.nrt > 0 && A.nmz > 0) { bag.uvMatrix = A; return true; } } catch (e) { /* the uvspec request below gives the structured error */ }
  return false;
}
/** @param {any} j */
const reason = j => (j && j.error_key ? I18N.t(j.error_key, j.params || {}) : T("uv.error"));

/**
 * A new UV spectrum under the panel `from`: the mean spectrum of the times r0..r1 (minutes of the DAD) of file `k`; a message and no panel when the file has no matrix.
 * `via` ("dbl" or "menu") is only the words of the subtitle: how the spectrum was asked for.
 * @param {any} from @param {number} k @param {number} r0 @param {number} r1 @param {string} [via]
 */
export async function open(from, k, r0, r1, via) {
  // the held matrix answers at once; without it one request reads it (the engine keeps it), and api/uvspec only words a file that has none
  const slow = mat(k) || !from || typeof stepMsg !== "function" ? null : setTimeout(() => { stepMsg(from, T("uv.reading"), false, true); from.el.setAttribute("aria-busy", "true"); }, 150);
  const has = await ensureMat(k);
  if (slow) { clearTimeout(slow); if (from.el.getAttribute("aria-busy")) { stepMsg(from, "", false, false); from.el.removeAttribute("aria-busy"); } }
  if (!has) try { await load(k, r0, r1); } catch (e) { if (window.toast) toast(/** @type {any} */ (e)?.error_key === "err.pda.none" ? T("uv.none") : reason(e)); return null; }
  const link = from && ["chrom", "xic", "mrm"].includes(from.type) ? from.id : null;
  return newSpec(from, r0, r1, k, link, { uv: true, via, title: "@uv", ks: pdaKs(from, k), wl: from && from.kind === "pda" && from.mz0 != null ? [from.mz0, from.mz1 ?? from.mz0] : null });
}
/**
 * The spectrum of the UV-Vis slot of a feature (TP_Mine 48_tp_slots.js) as a UV panel of the Data view: file `k` at the UV time of the apex, fixed (no source panel),
 * the blank or T0 run overlaid, the engine's difference against it dashed (`diff`, not saved with the session), the slot's delay in the subtitle.
 * A message and no panel when the file has no DAD. @param {number} k @param {number} rt DAD time (min)
 * @param {{ id: number | null, ms: number, d: number, src: string, blank?: number | null, diff?: { nm: number[], mau: number[] } | null }} slot
 */
export async function openSlot(k, rt, slot) {
  const f = E.files[k]; if (!f) return null;
  if (typeof setView === "function") setView("data");
  if (f.kind !== E.tab && window.setTab) setTab(f.kind, true, "new-panel");
  if (!await ensureMat(k)) try { await load(k, rt, rt); } catch (e) { if (window.toast) toast(/** @type {any} */ (e)?.error_key === "err.pda.none" ? T("uv.none") : reason(e)); return null; }
  const b = slot.blank, ks = [k, ...(b != null && b !== k && E.files[b] && await ensureMat(b) ? [b] : [])];
  const p = openWithUndo(addPanel("spec", { tab: f.kind, link: null, src: null, k, r0: rt, r1: rt, level: f.lv || 1, uv: true, via: "slot", title: "@uv", ks, uvslot: { id: slot.id, ms: slot.ms, d: slot.d, src: slot.src }, uvdiff: slot.diff || null }));
  relayout(); fitHost(); return reveal(p);
}
/** Where the spectrum comes from (the boxed legend `leg2`, wrapped inside the plot): the source panel, how it was asked for and, when the source is shown later by «Align DAD and mass», the delay between the two clocks. @param {any} p @param {number} rt DAD time of the spectrum */
function provenance(p, rt) {
  const u = p.uvslot;      // a slot spectrum: the delay as the slot words it (UV time = MS time − delay, and where the delay comes from)
  if (u) return h`<span class="uvsrc">${T("uv.leg.slot", { id: u.id ?? "?", rt: rt.toFixed(3), ms: (+u.ms).toFixed(3), d: (+u.d).toFixed(3), src: /** @type {Record<string, string>} */ ({ auto: T("uv.slot.auto"), user: T("uv.slot.user"), none: T("uv.slot.none") })[u.src] || u.src })}</span>`;
  const src = p.src != null ? E.panels.find((/** @type {any} */ q) => q.id === p.src) : null;
  if (!src) return "";
  const how = p.via === "dbl" ? T("uv.how.dbl") : p.via === "menu" ? T("uv.how.menu") : "", sh = window.DISP ? DISP.pdaShift(src) : 0, live = p.link === src.id;
  const n = src.num || "?", tip = T("uv.leg.tip", { n, title: src.title && window.TITOLI ? TITOLI.di(src) : String(src.title || ""), how: how ? ` · ${how}` : "", live: T(live ? "uv.leg.live" : "uv.leg.fixed") }), where = T(live ? "uv.leg.from" : "uv.leg.unlinked", { n });      // the short subtitle; how it was asked for and whether it follows the cursor are the tooltip
  return h`<span class="uvsrc" title="${tip}">${where}</span>` + (sh ? h`<span class="uvsrc">${T("uv.leg.shift", { t: (rt + sh).toFixed(2), d: sh.toFixed(2), rt: rt.toFixed(2) })}</span>` : "");
}
/** The PDA files the panel `src` shows (its overlaid samples), `k` first; just [k] for a map or a lone file. @param {any} src @param {number} k @returns {number[]} */
function pdaKs(src, k) {
  const ks = src && src.type === "chrom" && typeof shownFor === "function" ? shownFor(src).filter((/** @type {any} */ f) => f && f.pda && !f.gone).map((/** @type {any} */ f) => f.k) : [];
  return [k, ...ks.filter((/** @type {number} */ x) => x !== k)];
}
/** The files of the UV panel `p`: while live, the PDA samples its chromatogram shows now; frozen, the ones it had. @param {any} p @returns {number[]} */
function filesOf(p) {
  const src = p.link != null ? E.panels.find((/** @type {any} */ q) => q.id === p.link) : null;
  if (src) p.ks = pdaKs(src, p.k);
  return (p.ks && p.ks.length ? p.ks : [p.k]).filter((/** @type {number} */ k) => E.files[k]);
}

/**
 * A new PDA trace at the wavelengths nm0..nm1 (the mean of the DAD channels inside) under panel `from`; a message and no panel when the file has no matrix.
 * @param {any} from @param {number} nm0 @param {number} nm1 @param {number} [k]
 */
export async function openWl(from, nm0, nm1, k) {
  const fk = k ?? E.files.findIndex(f => f.pda), q = `api/chrom?k=${Math.max(0, fk)}&kind=pda&level=1&mz0=${nm0}&mz1=${nm1}`;
  try { const j = await (await fetch(q)).json(); if (j.error) throw j; } catch (e) { if (window.toast) toast(/** @type {any} */ (e)?.error_key === "err.pda.none" ? T("uv.none") : reason(e)); return null; }
  const under = from && E.panels.includes(from) && ["chrom", "mrm"].includes(from.type), f = E.files[fk];
  // in the tab of the chromatogram it goes under: a UV spectrum of a DAD trace of an MRM file lives in another tab; when that tab has no DAD file, in the tab of the file
  const tab = under ? from.tab : f && !tabFiles().some((/** @type {any} */ x) => x.pda) ? f.kind : null;
  const np = openWithUndo(addPanel("chrom", { kind: "pda", mz0: nm0, mz1: nm1, ...(tab ? { tab } : {}) }));
  if (under) {
    np.el.classList.add("drag"); np.y = from.y + from.h; np.el.style.top = np.y + "px"; void np.el.offsetHeight; np.el.classList.remove("drag");
    stackAfter(np, from); relayout(); fitHost();
  } else reveal(np);
  return np;
}

/** @param {any} p */
const sourceOf = p => (p.link != null ? E.panels.find((/** @type {any} */ q) => q.id === p.link) : null);
/** The delay of «Align DAD and mass» moves the DAD trace under the cursor line of the chromatogram `src`: its live UV spectra go to the DAD time that is now under the line.
 * `_dly` = the delay a spectrum was asked with (unknown after a reload until the engine has measured it: then the saved time is right). @param {any} src */
export function follow(src) {
  if (!src || src.type === "spec" || !window.DISP || DISP.pdaPending(src)) return;
  const sh = DISP.pdaShift(src);
  for (const s of E.panels) if (s.uv && s.link === src.id && s.r0 != null) {
    const d = (s._dly ?? sh) - sh; s._dly = sh;
    if (d) { s.r0 += d; s.r1 += d; drawSoon(s); }
  }
}

/** @param {any} p */
export async function draw(p) {
  const tok = p._tok = (p._tok || 0) + 1;
  const { g, W, H } = setup(p.cv);
  /** @param {string} t */
  const say = async (/** @type {string} */ t, pick = false) => { g.clearRect(0, 0, W, H); p.leg.innerHTML = ""; if (p.leg2) p.leg2.innerHTML = ""; p._a = null; const w = /** @type {any} */ (window); const EH = (w.EMPTYHINT ||= await import("./empty-hint.js")); if (tok === p._tok) EH.note(p, t, pick); };
  const f = E.files[p.k];
  import("./xwc.js").then(m => (/** @type {any} */ (window).XWC = m).dressSpec(p));      // the XWC split button of the spectrum
  if (!f || p.r0 == null) return say(T("spec.pickRange"), true);
  const r0 = p.r0, r1 = p.r1;      // the time this drawing is for: the panel can be sent elsewhere while the engine answers
  /** @param {number} k @returns {Promise<any>} the slice of file k at r0..r1, or the answer of api/uvspec, or the error */
  const one = async k => {
    const bag = FILEMEM.own(E.files[k]);
    if (bag.uvMatrix || await ensureMat(k)) {
      const A = bag.uvMatrix; if (A.agg !== "mean") return sliceUv(A, r0, r1);
      // the mean of a block of rows is only a stand-in while the engine is slow to give the row (the first read of a long run)
      const q = /** @type {Promise<any>} */ (load(k, r0, r1)).catch(() => null), d = await Promise.race([q, new Promise(r => setTimeout(r, 150))]);
      if (d) return d;
      q.then(x => { if (x && tok === p._tok) drawSoon(p); });
      return { ...sliceUv(A, r0, r1), rough: true };
    }
    try { return await load(k, r0, r1); } catch (e) { return { err: e }; }
  };
  const ks = filesOf(p), [got] = await Promise.all([Promise.all(ks.map(one)), loadUvUnits(ks)]);
  if (tok !== p._tok) return false;
  /** @type {{ f: any, nm: number[], y: number[], d: any }[]} */
  const ser = []; got.forEach((d, i) => { if (d && !d.err && d.nm && d.nm.length) ser.push({ f: E.files[ks[i]], nm: d.nm, y: d.mau, d }); });
  const df = p.uvdiff;      // the slot's difference against the blank, as the engine gave it (feature-uv/1 diff.spectrum): drawn in grey, never computed here
  if (ser.length && df && df.nm && df.nm.length === (df.mau || []).length) ser.push({ f: { k: null, label: T("uv.slot.diff"), color: ecss("--muted") }, nm: df.nm, y: df.mau, d: ser[0].d });
  if (!ser.length) { const e = got[0] && got[0].err; return say(e && e.error_key !== "err.pda.none" ? reason(e) : T("uv.none")); }
  /** @type {any} */ (window).EMPTYHINT?.clear(p);
  const d = ser[0].d, nm = ser[0].nm, y = ser[0].y;
  const full = [minOf(ser.map(s => s.nm[0])), maxOf(ser.map(s => s.nm[s.nm.length - 1]))], x0 = p.zoom ? p.zoom[0] : full[0], x1 = p.zoom ? p.zoom[1] : full[1];
  let lo = 0, hi = 0; for (const s of ser) for (const v of s.y) { if (v < lo) lo = v; if (v > hi) hi = v; }
  const pad = (hi - lo || 1) * (window.ETPK && ETPK.on(p, 1) ? 0.16 : 0.06), yfull = [lo < 0 ? lo - pad : 0, (hi + pad) / (1 - (p._legPad || 0))];      // _legPad: room above the curve when no corner is free for the boxed legend (legende.js)
  if (p.lock && p.lock.pending) { p.lock.y = yfull[1]; p.lock.pending = false; }
  const y0 = p.zoomY ? p.zoomY[0] : yfull[0], y1 = p.zoomY ? p.zoomY[1] : p.ymaxFix > 0 ? p.ymaxFix : p.lock && p.lock.y != null ? p.lock.y : yfull[1];
  const pw = W - M.l - M.r, ph = H - M.t - M.b, X = (/** @type {number} */ v) => M.l + (v - x0) / (x1 - x0) * pw, Y = (/** @type {number} */ v) => H - M.b - (v - y0) / (y1 - y0) * ph;
  g.clearRect(0, 0, W, H);
  frame(g, W, H, nice(x0, x1, 8).map(t => [X(t), String(t)]), nice(y0, y1, 6).map(t => [Y(t), String(t)]), T("uv.axis.x"), uvAxis(ser.map(s => s.f.k).filter(k => k != null)));
  g.save(); g.beginPath(); g.rect(M.l, M.t, pw, ph); g.clip();
  if (p.wl) {                                        // the wavelength of the PDA trace the spectrum comes from (a band, at least 2 px)
    const a = X(Math.min(p.wl[0], p.wl[1])), b = X(Math.max(p.wl[0], p.wl[1]));
    g.globalAlpha = 0.18; g.fillStyle = ecss("--accent"); g.fillRect(Math.min(a, (a + b) / 2 - 1), M.t, Math.max(2, b - a), ph); g.globalAlpha = 1;
  }
  for (const s of ser.slice().reverse()) {          // the sample of the click on top
    g.strokeStyle = s.f.color || ecss("--ink"); g.lineWidth = s === ser[0] ? 1.6 : 1.2; g.setLineDash([]); g.beginPath();
    let pen = false; s.nm.forEach((w, i) => { if (w < x0 - 1 || w > x1 + 1) return; const px = X(w), py = Y(s.y[i]); if (pen) g.lineTo(px, py); else { g.moveTo(px, py); pen = true; } });
    g.stroke();
  }
  g.setLineDash([]); g.restore();
  const near = (/** @type {number[]} */ a, /** @type {number} */ w) => Math.max(0, Math.min(a.length - 1, Math.round((w - a[0]) / ((a[a.length - 1] - a[0]) / Math.max(1, a.length - 1)))));
  const rt = d.n > 1 ? `${d.rt0.toFixed(2)}–${d.rt1.toFixed(2)}` : d.rt0.toFixed(2);
  p._a = { x0, x1, y0, y1, ymin: y0, ymax: y1, yfull, full, W, H, X, Y, f, uvd: { nm, y, rt: d.rt0, rt1: d.rt1, n: d.n, ser: ser.map(s => ({ k: s.f.k, label: s.f.label, nm: s.nm, y: s.y, rt: s.d.rt0 })) },
    yinv: (/** @type {number} */ py) => y1 - (py - M.t) / ph * (y1 - y0),
    hov: (/** @type {number} */ px) => { const w = x0 + (px - M.l) / pw * (x1 - x0), i = near(nm, w);
      const rows = ser.length > 1 ? ser.map(s => `<div><i style="background:${s.f.color}"></i>${EH(s.f.label)} <b>${uvReading(s.f.k ?? ser[0].f.k, s.y[near(s.nm, w)].toFixed(2))}</b></div>`).join("") : `<div>${T("map.hov.mean")}: <b>${uvReading(ser[0].f.k, y[i].toFixed(2))}</b></div>`;
      return { px: X(nm[i]), html: `<b>${T("hov.nm", { v: nm[i].toFixed(0) })}</b>${rows}` }; } };
  if (window.ETPK) ETPK.drawUv(p, g, { nm, y, X, Y, x0, x1, W });       // wavelength of the absorbance maxima of the first sample (etichette-picchi.js)
  p.leg.innerHTML = h`<span class="uvfl">${raw(ser.map(s => h`<span><i style="background:${s.f.color}"></i>${s.f.label}</span>`).join(" "))}</span><span class="uvsep"> · </span><span class="uvrt">${T(d.n > 1 ? "uv.leg.mean" : "uv.leg.one", { rt, n: d.n })}</span>`;
  if (p.leg2) p.leg2.innerHTML = provenance(p, d.rt0);
  g.save(); g.font = fpx(12); const tw = g.measureText(T("uv.axis.x")).width; g.restore();      // the legend on the title row stays right of the x title; what does not fit is cut, the file names first
  p.leg.style.maxWidth = Math.max(0, W - M.r - 6 - ((M.l + W - M.r) / 2 + tw / 2 + 8)) + "px"; p.leg.classList.remove("uvnarrow");
  if ([...p.leg.children].some(c => c.scrollWidth > c.clientWidth + 1)) p.leg.classList.add("uvnarrow");
  if (!d.rough && p.r0 === r0 && p.r1 === r1) { p.r0 = d.rt0; p.r1 = d.rt1; }
  if (p._dly === undefined) follow(sourceOf(p));
}
