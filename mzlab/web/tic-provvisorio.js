// @ts-check
// The first file of a loading, drawn at once in the panels it will keep: its TIC (event mzlab-index with early_tic: idx-worker.js, tic-nativo.js for a .raw, the app from
// its own index), the scan at the apex and, for a DDA file, the first MS² it started, read straight from the file (MZLAB_LR.earlyScan: `early_scan/1`) seconds before the index.
// They are the panels of the open file (addPanel: same axes, units, labels, zoom and cursor) on the tab "pre". They draw through the usual code: provisional entries stand in
// E.files (`_pre`) and `ask` answers the page's requests about them from the file, since the engine has not opened it yet. Only the tools wait (`inert`).
// The first layout of the file takes the same panels over (tabs.js defaultLayoutTab → adopt) and spectrumAt finds the same scans in the index: nothing moves.
// An MS2, MRM or infusion file opened first, or a blank that waits for a sample, leaves them (settle, open-now.js). Lazy ES module, loaded by area-lavoro.js.
import { createXicProv } from "./xic-provvisorio.js";
const W = /** @type {any} */ (window);
const T = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
/** How long the panels wait for the first spectra (ms): made together they never change size; a slow disk still shows its TIC. */
const PATIENCE = 400;
const TOOLS = ":scope > :is(.tbs, .ctl, .ttl, .sl-host, .bt)";
/** @typedef {{ h: any, mz: number[], y: number[] }} Scan */
/** @type {Map<string, { rt: number[], y: number[] }>} */ const tics = new Map();
/** @type {any} */ let pre = null;     // the chromatogram while it waits for the index
/** @type {any} */ let sp = null;      // its linked spectrum
/** @type {any} */ let s2 = null;      // the MS² under it (a DDA file)
let shownKey = "", busy = false, turn = 0, seq = 0;
/** @type {number | null} */ let start = null;      // where the cursor stood at first
let touched = false;      // a cursor that moves with no gesture (the page laid out again) was not chosen
/** @type {number[]} */ let heights = [];           // the heights given here: a panel the user resized keeps its own
/** @type {Scan | null} */ let survey = null;
/** @type {Scan | null} */ let child = null;
/** @type {{ rt: number, d: Scan } | null} */ let seen = null;      // the last scan read
/** @type {Map<number, Scan>} */ const kids = new Map();
/** @type {Set<number>} */ const missing = new Set();                // times whose scan only the index can give
/** @type {null | { name: string, rt: number, zoom: number[] | null, sel: number[] | null, moved: boolean, survey?: any, product?: any }} */ let handed = null;      // what was shown, for the first layout of its file
// an XIC asked while the file is indexed: the field in the panel header and its panel (xic-provvisorio.js)
const XP = createXicProv({ pre: () => pre, name: () => shownKey });

// the file whose TIC is shown: the first row of the loading, in order of arrival, that is still loading and has its TIC (the session opens files in that order)
function pick() {
  const rows = CONVROWS.rows.filter((/** @type {ConvRow} */ r) => r.state !== "fail" && r.state !== "cancel" && tics.has(r.name))
    .sort((/** @type {ConvRow} */ a, /** @type {ConvRow} */ b) => CONVROWS.rank(a.name) - CONVROWS.rank(b.name));
  return rows[0] || null;
}
const trace = () => /** @type {{ rt: number[], y: number[] }} */ (tics.get(shownKey));
// the series as rawSeries gives it for the first file of a session (k 0, first colour of the palette)
function series() {
  const t = trace();
  if (typeof setPal === "function") setPal(UIP.pal);
  return { x: t.rt, y: t.y, color: PAL[0], dash: [], name: noExt(shownKey), k: 0, key: "c|0|tic", ion: "TIC", provvisorio: true };
}
const panels = () => [pre, sp, s2, XP.panel()].filter(Boolean);
// the tools of the panels and of the panel bar wait for the index; zoom, pan, cursor and arrows work on the plots
function lock(/** @type {any[]} */ ps, /** @type {boolean} */ on) {
  for (const p of ps) {
    const hd = p.el.querySelector(".hd"), set = () => hd.querySelectorAll(TOOLS).forEach((/** @type {HTMLElement} */ e) => { e.inert = on; });
    p._late?.disconnect(); delete p._late; set();
    if (on) (p._late = new MutationObserver(set)).observe(hd, { childList: true });      // some tools join the header after the first drawing
    p.el.classList.toggle("pre", on); if (on) p.el.setAttribute("aria-busy", "true"); else p.el.removeAttribute("aria-busy");
  }
  const bar = document.getElementById("pbar"); if (bar) bar.inert = on;      // the panel bar (pbar.js) holds the same tools
}

// ---- the scans read before the index
/** `early_scan/1`: the length of the JSON head, the head, then n m/z and n intensities as doubles */
function parse(/** @type {ArrayBuffer} */ buf) {
  const n0 = new DataView(buf).getUint32(0, true), h = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n0)));
  if (h.schema !== "early_scan/1" || !Number.isSafeInteger(h.n) || h.n < 0 || buf.byteLength !== 4 + n0 + 16 * h.n) throw new RangeError();
  const v = new Float64Array(buf.slice(4 + n0));
  return { h, mz: Array.from(v.subarray(0, h.n)), y: Array.from(v.subarray(h.n, 2 * h.n)) };
}
/** the scan of the provisional TIC at `rt`; null when only the index can give it */
async function readScan(/** @type {number} */ rt) {
  if (seen && seen.rt === rt) return seen.d;
  const name = shownKey;
  try {
    const buf = await W.MZLAB_LR?.earlyScan?.(name, { rt });
    if (!buf || name !== shownKey) return null;
    const d = parse(buf); seen = { rt, d };
    return d;
  } catch (_) { return null; }      // a missing or malformed scan waits for the index
}
/** An MS² started by the survey scan `p` (row `k`; without it the first one, which can come after the next survey); null unless the engine establishes the parentage. */
async function readChild(/** @type {any} */ p, /** @type {number | null} */ k = null) {
  if (p.level !== 1 || ![1, -1].includes(p.polarity) || !Number.isSafeInteger(p.k) || p.k < 0 || !Number.isSafeInteger(p.scans) || k != null && (k <= p.k || k >= p.scans)) return null;
  try {
    const raw = await W.MZLAB_LR.earlyScan(shownKey, k == null ? { parent: p.k } : { parent: p.k, k }), d = raw && parse(raw), h = d && d.h;
    if (!h || h.level !== 2 || h.parent !== p.k || !(k == null ? h.k > p.k && h.k < p.scans : h.k === k) || h.scans !== p.scans || h.sample !== p.sample || !["master", "dependent", "table"].includes(h.parentSource) ||
        h.polarity !== p.polarity || !Number.isFinite(h.rt) || !(Number.isFinite(h.prec) && h.prec > 0) || !h.n) return null;
    if ((h.lo != null || h.hi != null) && !(Number.isFinite(h.lo) && Number.isFinite(h.hi) && h.lo > 0 && h.lo < h.hi)) return null;
    h.no0 = p.no; kids.set(h.k, d);
    return d;
  } catch (_) { return null; }      // an older reader, or a request it does not know: the MS² comes with the index
}

// ---- what the page asks while the engine has no file
/** The answer to a request about a provisional file, or null (not ours). What the file alone cannot say never answers: its panel is drawn again by the layout. */
function ask(/** @type {string} */ u) {
  if (!trace() || !E.files[0]?._pre) return null;
  const at = u.indexOf("?"), path = u.slice(0, at), q = new URLSearchParams(u.slice(at + 1)), f = q.has("k") && E.files[+(/** @type {string} */ (q.get("k")))];
  if (!f || !f._pre) return null;
  const same = +(q.get("level") || 1) === E.files[0].lv && !q.get("filt") && !q.get("filter") && !q.get("precursor");
  if (path === "api/spectrum" && same && !q.has("bgk")) return spectrum(+(/** @type {string} */ (q.get("rt0"))), +(/** @type {string} */ (q.get("rt1"))));
  if (path === "api/nearest_scan" && same) { const t = trace(), i = nearIdx(t.rt, +(/** @type {string} */ (q.get("rt")))); return Promise.resolve({ rt: t.rt[i], si: i }); }
  const d = path === "api/scan" && kids.get(+(/** @type {string} */ (q.get("sid"))));
  return d ? Promise.resolve(product(d)) : new Promise(() => {});
}
/** the scans of the TIC between two times */
const inside = (/** @type {number} */ a, /** @type {number} */ b) => trace().rt.reduce((n, t) => n + (t >= a && t <= b ? 1 : 0), 0);
// as `api/spectrum`: one scan, or none between two scans or when a click holds several, in a run with many scans a second (the page then asks the nearest one)
async function spectrum(/** @type {number} */ a, /** @type {number} */ b) {
  const t = trace(), i = nearIdx(t.rt, (a + b) / 2), none = { mode: "centroid", mz: [], y: [], scans: 0, i0: null, n: t.rt.length };
  if (inside(a, b) !== 1) return none;
  const d = await readScan(t.rt[i]);
  if (!pre || t !== trace()) return none;
  if (!d) {
    if (child) { seq++; survey = child = null; showChild(); }      // the MS² of the scan shown before is not of this one
    missing.add(t.rt[i]); FRAME.next(() => { if (sp) draw(sp); }); return none;
  }
  pair(d);
  return { ...points(d), scans: 1, i0: i, n: t.rt.length, sid: d.h.k };
}
// a profile scan is drawn as its line; its peaks come with the index, its highest point stands for them
function points(/** @type {Scan} */ d) {
  if (!d.h.profile || !d.mz.length) return { mode: "centroid", mz: d.mz, y: d.y };
  const i = d.y.reduce((b, v, j) => (v > d.y[b] ? j : b), 0);
  return { mode: "profile", mz: [d.mz[i]], y: [d.y[i]], pmz: d.mz, py: d.y };
}
// as `api/scan`
function product(/** @type {Scan} */ d) {
  const h = d.h;
  return { sid: h.k, no: h.no ?? h.k + 1, parent: h.parent, parent_no: h.no0 ?? h.parent + 1, rt: h.rt, level: h.level, prec: h.prec, lo: h.lo ?? null, hi: h.hi ?? null,
    act: h.act ?? null, ce: h.ce ?? null, nce: !!h.nce, filter: h.filter, ...points(d) };
}
/** what a provisional spectrum says while only the index can answer: the average of a dragged range (`averageWindow`, set by pushLinked; a click that covers several scans takes the nearest), or a time whose scan cannot be read yet */
function late(/** @type {any} */ p) {
  if (p !== sp || p.r0 == null) return "";
  const t = trace(), mid = (p.r0 + p.r1) / 2;
  return p.averageWindow && inside(p.r0, p.r1) > 1 || missing.has(t.rt[nearIdx(t.rt, mid)]) ? T("load.sprov.pending", { rt: I18N.fix(mid, 2) }) : "";
}

// ---- the MS² of the survey scan shown
async function pair(/** @type {Scan} */ d) {
  if (survey === d) return;
  survey = d; const mine = ++seq, c = await readChild(d.h);
  if (mine !== seq || !pre) return;
  child = c; showChild();
}
const childTitle = () => { const h = /** @type {Scan} */ (child).h; return T("dda.ms2Title", { mz: h.prec.toFixed(HR.prof(E.files[1], 2).dec) }); };
function showChild() {
  if (!child && !s2) return;
  if (!E.files[1]?._pre) E.files = entries();
  if (!s2) { addChild(); return; }
  const h = child?.h;
  Object.assign(s2, { sid: h ? h.k : null, auto: !h?.manual, title: h ? childTitle() : "MS2", r0: h ? h.rt - NEAR : null, r1: h ? h.rt + NEAR : null });
  ctl(s2); draw(s2);
}
function addChild() {
  const h = /** @type {Scan} */ (child).h, [hc, hs] = W.ticSpecHeights(true);
  if (untouched()) { pre.h = hc; sp.h = hs; heights = [hc, hs]; apply(pre); apply(sp); }      // a late MS²: the room of the three panels
  s2 = addPanel("spec", { tab: "pre", level: 2, k: 1, dda: sp.id, dock: sp.id, sid: h.k, auto: true, ion: null, title: childTitle(), r0: h.rt - NEAR, r1: h.rt + NEAR, x: 0, y: sp.y, w: sp.w, h: sp.h, full: true, _pre: true });
  sp.duo = s2.id; heights[2] = s2.h; stackAfter(s2, sp); relayout(); fitHost();
  lock([s2], true); quiet(s2);
}
/** ← → on the MS² panel: the next product scan of the same survey scan; false at the ends, where the panel stays as it is */
async function stepChild(/** @type {number} */ direction) {
  if (!child || !survey || !pre || S.sess) return false;
  const mine = ++seq, d = await readChild(survey.h, child.h.k + direction);
  if (!d || mine !== seq || !pre || S.sess) return false;
  d.h.manual = true; child = d; showChild();
  return true;
}
/** a click on a peak of the provisional survey asks its XIC (xic-provvisorio.js) */
function peak(/** @type {any} */ p, /** @type {number} */ px) {
  const b = p === sp && p._a?.snap?.(px);
  if (b) XP.add(b.m);
  return true;
}
// the menus and the double click of a spectrum need the engine; a double click on a zoomed one still shows it whole
function quiet(/** @type {any} */ p) {
  const stop = (/** @type {Event} */ e) => { if (p._pre && (e.type === "contextmenu" || !p.zoom && !p.zoomY)) { e.preventDefault(); e.stopPropagation(); } };
  ["contextmenu", "dblclick"].forEach(ev => p.el.addEventListener(ev, stop, { capture: true, signal: p._ac.signal }));
}

// ---- the panels
/** the entries of the file as the session will give them, from what its TIC and its scans say */
function entries() {
  const t = trace(), n = t.rt.length, h = survey?.h, c = child?.h, win = h?.window || [null, null];
  if (typeof setPal === "function") setPal(UIP.pal);
  const e = { file: shownKey, label: noExt(shownKey), type: "sample", kind: "full", k: 0, lv: h?.level > 1 ? h.level : 1, vis: true, _pre: true, color: PAL[0], rt_min: t.rt[0], rt_max: t.rt[n - 1],
    polarity: h?.polarity === 1 ? "positive" : h?.polarity === -1 ? "negative" : "unknown", ms1: n, ms2: 0, precursors: [], ms2_exps: [], chromatograms: [], analog: [], scan_names: [],
    mz_min: win[0], mz_max: win[1], prof1: h?.prof || null, prof2: c?.prof || null, dda: !!c };
  if (!c) return /** @type {any[]} */ ([e]);
  return /** @type {any[]} */ ([{ ...e, file: shownKey + "#MS1" }, { ...e, file: shownKey + "#MS2", kind: "ms2", k: 1, lv: 2, msn_level: 2, ms1: 0, ms2: h.scans - n, mz_min: null, mz_max: null }]);
}
function apex() {
  const t = trace(); let b = -1; if (!t) return null;
  for (let i = 0; i < t.y.length; i++) {
    if (Number.isFinite(t.rt[i]) && Number.isFinite(t.y[i]) && t.y[i] > (b < 0 ? 0 : t.y[b])) b = i;
  }
  return b < 0 ? null : t.rt[b];
}
const untouched = () => pre.h === heights[0] && (!sp || sp.h === heights[1]) && (!s2 || s2.h === heights[2]);
/** reads the scan at the apex (or at the time chosen on an earlier panel of this file) and its MS², then makes the panels */
async function begin() {
  const mine = ++turn, name = shownKey, t = trace();
  FILEMEM.forget();      // the answers are kept by file number: those of the file shown before are not of this one
  if (handed && handed.name !== name) handed = null;
  const at = handed ? t.rt[nearIdx(t.rt, handed.rt)] : apex();
  if (at != null) {
    const first = (async () => {
      const d = await readScan(at), c = d && await readChild(d.h);
      if (mine === turn && !pre) { survey = d; child = c; }
    })();
    await Promise.race([first, new Promise(ok => setTimeout(ok, PATIENCE))]);
  }
  if (mine !== turn || S.sess || E.files.length || E.panels.length) return;
  create(at);
}
function create(/** @type {number | null} */ at) {
  E.files = entries();
  const trio = !!child, [hc, hs] = W.ticSpecHeights(trio), w = hostWidth();
  pre = addPanel("chrom", { tab: "pre", kind: "tic", x: 0, y: 0, w, h: hc, full: true, _pre: series });
  pre.cur = start = at; touched = false;
  ["pointerdown", "mousedown", "keydown"].forEach(ev => document.addEventListener(ev, () => { touched = true; }, { capture: true, signal: pre._ac.signal }));
  heights = [hc, hs];
  sp = addPanel("spec", { tab: "pre", link: pre.id, k: 0, level: E.files[0].lv, r0: at == null ? null : at - NEAR, r1: at == null ? null : at + NEAR, x: 0, y: hc + pnlGap(), w, h: hs, full: true, _pre: true });
  quiet(sp); const mine = sp; Object.defineProperty(mine, "_waits", { get: () => late(mine) });      // the words drawSpec says in place of the peaks
  const note = document.createElement("span"); note.className = "sr-only pre-source"; note.textContent = T("load.sprov.note", {}); pre.el.querySelector(".hd").append(note);
  if (trio) addChild();
  lock(panels(), true); XP.wire(pre);
  syncWork(); fitWidth();      // the panels take the place of the landing; the width is the real one from now on
  FRAME.next(refit);
}
// the page has its real top only once the panels took the place of the landing
function refit() {
  if (!pre || !untouched()) return;
  const [hc, hs] = W.ticSpecHeights(!!s2);
  if (hc === pre.h && hs === sp.h) return;
  heights = [hc, hs, hs]; pre.h = hc; sp.h = hs; if (s2) s2.h = hs;
  relayout(); fitHost(); panels().forEach(p => { apply(p); draw(p); });
}
/** what the first layout needs of what is on screen: the time, whether the user chose it, the scans */
function remember() {
  if (!pre || !shownKey || pre.cur == null) { handed = null; return; }
  const manual = !!child?.h.manual, current = !!survey && !late(sp);
  handed = { name: shownKey, rt: pre.cur, zoom: sp.zoom, sel: pre.sel || null, moved: manual || !!pre.sel || touched && pre.cur !== start, survey: current ? survey?.h : null, product: current ? child?.h : null };
}
function forget() {
  turn++; seq++; pre = sp = s2 = survey = child = seen = start = null; kids.clear(); missing.clear(); shownKey = "";
}
/** the panels leave: the loading was cancelled or failed, or its file did not open in them */
function drop() {
  if (!pre) { if (shownKey) forget(); return; }
  remember(); if (handed && !handed.moved) handed = null;
  const ps = [s2, sp, pre];
  lock(panels(), false);      // an infusion gets new panels: their bar must not stay locked
  XP.drop(); forget();
  ps.forEach(p => { if (p && E.panels.includes(p)) closePanel(p); });
  if (E.files.some((/** @type {any} */ f) => f._pre)) { E.files = E.files.filter((/** @type {any} */ f) => !f._pre); FILEMEM.forget(); }
  syncWork();
}
function sync() {
  if (busy) return;
  busy = true;
  try {
    const loading = (typeof UPBUSY !== "undefined" && UPBUSY > 0) || OPENNOW.busy() > 0;
    // the traces go after the panels that read them: leaving, a panel still asks its own
    if (S.sess) { if (!loading && !shownKey) tics.clear(); return; }      // from here the first layout of the session takes the panels (adopt) or settle removes them
    const r = loading && !E.panels.some((/** @type {Pannello} */ q) => q.tab !== "pre") ? pick() : null;      // its own panels are on the tab "pre"
    if (!r) { drop(); if (!loading) tics.clear(); return; }
    if (shownKey === r.name) { XP.sync(); return; }
    drop();
    shownKey = r.name; begin();
  } finally { busy = false; }
}

// ---- the file is open
/** The first layout of `f0` takes the panels: the same objects, canvases, zoom and cursor, on the file's tab; null when they are not this file's.
 * The spectra keep what they show (`_keep`) until spectrumAt has found the same scans in the index; no wait is written over them (`_still`). */
function adopt(/** @type {string} */ t, /** @type {FileAperto} */ f0, /** @type {number} */ w, /** @type {number} */ hc, /** @type {number} */ hs, trio = false) {
  if (!pre || !f0 || !E.panels.includes(pre) || fileBase(f0.file) !== fileBase(shownKey)) return null;
  const f2 = trio && s2 ? W.DDA.ms2Item(f0) : null, own = untouched();
  remember();
  lock(panels(), false); pre.el.querySelectorAll(".pre-source, .pre-xic").forEach((/** @type {Element} */ e) => e.remove());
  if (s2 && !f2) { closePanel(s2); s2 = null; }
  const got = { c: pre, sp, s2 };
  XP.adopt(t); forget();
  for (const [p, h, f] of [[got.c, hc, null], [got.sp, hs, f0], [got.s2, hs, f2]]) {
    if (!p) continue;
    delete p._pre; Object.assign(p, { tab: t, x: 0, w }); if (own) p.h = h;
    if (f) Object.assign(p, { k: f.k, _keep: true, _still: true, _full: p._a && p.level === 1 ? { k: f.k, mz: p._a.full } : null });
    apply(p); ctl(p);
  }
  relayout(); fitHost(); draw(got.c);
  if (got.s2) W.DDA.preload(f0.k).then(() => { draw(got.c); draw(got.sp); });
  return got;
}
// A file without declared TIC can expose zero placeholders until the peaks have been summed.
// A flat zero trace has no usable apex. Wait for the indexed view instead of selecting row zero.
// The same for scans that state no time (one time for all): there is no axis to draw them on, and no «0.00 min» to show.
function usableTic(/** @type {any} */ t) {
  const y = t?.y || t?.tic;
  return !!(t?.rt?.length > 1 && y?.length === t.rt.length && t.rt.some((/** @type {number} */ v) => v > t.rt[0]) && y.some((/** @type {number} */ v) => Number.isFinite(v) && v > 0));
}
function onIndex(/** @type {any} */ d) {
  if (!d?.name || (!d.early_tic && shownKey !== d.name)) return;
  if (usableTic(d.early_tic)) tics.set(d.name, { rt: d.early_tic.rt, y: d.early_tic.y || d.early_tic.tic });
  sync();
  // a reader can publish the trace before its first pass reaches the scan at the apex
  const rt = d.name === shownKey && !S.sess && missing.size ? W.MZLAB_LR?.earlyTic?.(shownKey)?.apex?.rt : null;
  if (rt != null && missing.delete(rt) && sp) { FILEMEM.forget(); draw(sp); }
}
// A physical reader number and an mzML native id are different namespaces.
// An old route returning only a nearby time is not evidence of identity.
async function indexedScan(/** @type {any} */ h, /** @type {FileAperto} */ f, /** @type {number} */ level) {
  if (h?.schema !== "early_scan/1" || h.level !== level || !Number.isFinite(h.rt) || ![1, -1].includes(h.polarity)) return null;
  const reader = W.MZLAB_RUST?.isNative?.(f.file) || W.MZLAB_LR?.files?.get?.(fileBase(f.file))?.nat;
  const q = new URLSearchParams({ k: String(f.k), level: String(level), exact: "1", rt: String(h.rt), polarity: String(h.polarity) });
  if (!reader && typeof h.id === "string" && h.id) q.set("native", h.id);
  else if (Number.isSafeInteger(h.k) && h.k >= 0) q.set("scank", String(h.k));
  else return null;
  if (Number.isSafeInteger(h.sample) && h.sample >= 0) q.set("sample", String(h.sample));
  const hit = await J("api/nearest_scan?" + q);
  return hit && Number.isSafeInteger(hit.si) && hit.si >= 0 && Number.isSafeInteger(hit.sid) && hit.sid >= 0 &&
    Number.isFinite(hit.rt) && Math.abs(hit.rt - h.rt) <= 0.0001 ? hit : null;
}
// The spectra stay as they are while the indexed scans are found. An intervening
// cursor gesture, file switch, panel close or session reset owns the next draw.
async function resolveSurvey(/** @type {any} */ c, /** @type {any} */ sp, /** @type {any} */ product, /** @type {FileAperto} */ f, /** @type {any} */ h) {
  const session = S.sess, k = f.k, early = product?.sid, initial = [sp.r0, sp.r1, sp.si];
  const live = () => S.sess === session && E.files[k] === f && !f.gone && E.panels.includes(c) && E.panels.includes(sp) &&
    sp.link === c.id && sp.k === k && sp.level === 1 && !sp.filt && !sp.all && !c.sel;
  const current = () => live() && c.cur === h.rt && sp.r0 === initial[0] && sp.r1 === initial[1] && sp.si === initial[2];
  const [hit, near] = await Promise.all([h.survey ? indexedScan(h.survey, f, 1).catch(() => null) : null, nearScan(k, h.survey?.rt ?? h.rt)]);
  delete sp._keep;
  if (!current()) { draw(sp); return; }
  // a reader's early trace holds the lock mass too: its apex is no scan of the sample, so an untouched view takes the apex of the indexed chart
  if (near && !h.moved && Math.abs(near.rt - (h.survey?.rt ?? h.rt)) > NEAR) { await apexSpectrum(c, sp); return; }
  if (!hit) {
    if (near) { Object.assign(sp, { r0: near.rt - NEAR, r1: near.rt + NEAR }); c.cur = near.rt; ctl(sp); draw(c); uiSave(); }      // one exact scan, as a click takes it
    draw(sp); return;
  }
  Object.assign(sp, { si: hit.si, r0: hit.rt - 1e-4, r1: hit.rt + 1e-4 });
  c.cur = hit.rt;
  ctl(sp); draw(c); draw(sp); uiSave();
  if (!product || !h.product || !W.DDA || product.dda !== sp.id) return;
  const [ms2, table] = await Promise.all([indexedScan(h.product, f, 2), W.DDA.get(k)]);
  if (!ms2 || table.parent[table.idx.get(ms2.sid)] !== hit.sid || !live() || !E.panels.includes(product) || sp.duo !== product.id ||
      product.dda !== sp.id || sp.si !== hit.si || c.cur !== hit.rt || product.ion != null || product.avg || (product.sid !== early && product.sid != null && !product.auto)) return;
  sp._auto = hit.sid; sp._autoOf = FILEMEM.id(f); delete product._keep;
  await W.DDA.selectMs2(product, ms2.sid, { parent: false, zoom: false, auto: !h.product.manual });
}
/** the first layout shows in its linked spectrum `sp` the scan shown before the index (once); false: nothing was shown, the layout takes the apex */
function spectrumAt(/** @type {any} */ c, /** @type {any} */ sp, /** @type {FileAperto} */ f) {
  const h = handed, product = E.panels.find((/** @type {any} */ p) => p.id === sp.duo); handed = null;
  const free = () => {
    delete sp._keep;
    if (product?._keep) { delete product._keep; product.sid = null; draw(product); }      // the scan read early is not in the index: the indexed DDA selection takes the panel
  };
  // Untouched, with other files on screen: the indexed layout chooses the apex across all of them.
  if (!h || !f || fileBase(f.file) !== fileBase(h.name) || !h.moved && tabFiles(c.tab).filter((/** @type {any} */ x) => x.vis).length > 1) { free(); return false; }
  const rt = h.rt, dt = Math.max((f.rt_max - f.rt_min) / Math.max(f.ms1 + f.ms2 - 1, 1), 0.005);
  c.cur = rt; Object.assign(sp, { k: f.k, level: f.lv, r0: rt - dt / 2, r1: rt + dt / 2, zoom: h.zoom });
  c.sel = h.sel; if (h.sel) Object.assign(sp, { r0: h.sel[0], r1: h.sel[1], averageWindow: [...h.sel] });      // a range dragged while the file was indexed: its average, as in an open file
  ctl(sp); draw(c); uiSave();
  if (!h.sel && sp.level === 1 && E.files?.[f.k] === f) resolveSurvey(c, sp, product, f, h).catch(() => { /* An unavailable product stays with the indexed DDA selection. */ }).finally(free);
  else { free(); draw(sp); }
  return true;
}
addEventListener("mzlab-index", (/** @type {any} */ e) => onIndex(e && e.detail));
// feed: the events that arrived before this module was loaded (area-lavoro.js loads it at the first early_tic)
// Secondary information on the file name only, never another live progress label.
function detail(/** @type {string} */ name, /** @type {number} */ pc) {
  return pre && shownKey === name ? XP.detail() || (!survey ? T("load.tprov.ix", { pc: I18N.fix(pc, 0) }) : "") : "";
}
W.TICPROV = { ask, peak, stepChild, detail, sync, adopt, drop, spectrumAt, scan: () => survey && survey.h, child: () => child && child.h, settle: () => { if (shownKey) drop(); }, panel: () => pre, panels, feed: (/** @type {any[]} */ ds) => ds.forEach(onIndex) };
