// @ts-check
// The provisional TIC of the first file of a loading, drawn at once in the chromatogram panel the file will open in: the MS1 rt/tic of the scan table (event mzlab-index
// with early_tic, idx-worker.js; tic-nativo.js for a .raw; the app sends it from its own index) arrives seconds before the index. Before the session the panel is a real
// chromatogram panel (addPanel: same axes, colours, zoom, data table) on the tab "pre", marked busy, fed by this trace (grafici.js rawSeries reads p._pre).
// The first layout of its file takes it over (tabs.js defaultLayoutTab → adopt): the canvas and the zoom stay, the engine's TIC replaces the early one in place and the
// spectrum, XIC and map arrive with the index. A blank, MS2, MRM or infusion file opened first leaves it (settle, open-now.js). Lazy ES module, loaded by area-lavoro.js.
// Under it, where the linked spectrum will be, one scan read straight from the file (MZLAB_LR.earlyScan: `early_scan/1`, the points the index gives for that scan): the scan
// at the apex of the TIC, as the first layout shows, then the one at the cursor of the panel (click, drag, arrows). The time chosen so is handed to the layout (spectrumAt).
import { createXicProv } from "./xic-provvisorio.js";
const W = /** @type {any} */ (window);
const T = (/** @type {string} */ k, /** @type {any} */ p) => I18N.t(k, p);
/** @type {Map<string, { rt: number[], y: number[] }>} */ const tics = new Map();
/** @type {any} */ let pre = null;     // the panel while it waits for the index
let shownKey = "", busy = false;
// an XIC asked while the file is indexed: the field in the panel header and its panel (xic-provvisorio.js)
const XP = createXicProv({ pre: () => pre, name: () => shownKey, placed: () => { if (pre && scan) showScan(); } });
/** @type {HTMLElement | null} */ let sbox = null;      // the scan read before the index, under the panel
/** @type {null | ReturnType<typeof parse>} */ let scan = null;
/** @type {null | { x0: number, x1: number, L: number, Rm: number, w: number }} */ let axis = null;      // the m/z axis of the scan as drawn: a click on a peak reads its m/z
/** @type {number | null} */ let chosen = null;      // the time the user put the cursor on
/** @type {number[] | null} */ let surveyZoom = null;
/** @type {AbortController | null} */ let gestures = null;
/** @type {null | { name: string, rt: number, zoom: number[] | null, survey?: any, product?: any }} */ let handed = null;      // that time, kept for the first layout of its file
/** @type {HTMLElement | null} */ let childBox = null;
/** @type {ReturnType<typeof parse> | null} */ let child = null;
let pendingSelection = false;
let seq = 0, lastCur = NaN, autoHeight = 0;

// the file whose TIC is shown: the first row of the loading, in order of arrival, that is still loading and has its TIC (the session opens files in that order)
function pick() {
  const rows = CONVROWS.rows.filter((/** @type {ConvRow} */ r) => r.state !== "fail" && r.state !== "cancel" && tics.has(r.name))
    .sort((/** @type {ConvRow} */ a, /** @type {ConvRow} */ b) => CONVROWS.rank(a.name) - CONVROWS.rank(b.name));
  return rows[0] || null;
}
// the series as rawSeries gives it for the first file of a session (k 0, first colour of the palette)
function series() {
  const t = /** @type {{ rt: number[], y: number[] }} */ (tics.get(shownKey));
  if (typeof setPal === "function") setPal(UIP.pal);
  return { x: t.rt, y: t.y, color: PAL[0], dash: [], name: noExt(shownKey), k: 0, key: "c|0|tic", ion: "TIC", provvisorio: true };
}
// the tools of the panel and of the panel bar wait for the index (no spectrum, integration or export of a file the engine has not opened yet); zoom and pan work on the canvas
function lock(/** @type {boolean} */ on) {
  if (!pre) return;
  [...pre.el.querySelectorAll(".tbs, .ctl, .ttl"), document.getElementById("pbar")].forEach(e => { if (e) /** @type {HTMLElement} */ (e).inert = on; });      // #pbar: the panel bar (pbar.js) holds the same tools
  // Invisible controls otherwise reserve width and split the preview across rows on tablets.
  const controls = pre.el.querySelector(".ctl");
  if (controls) controls.style.display = on ? "none" : "";
  pre.el.classList.toggle("pre", on); if (on) pre.el.setAttribute("aria-busy", "true"); else pre.el.removeAttribute("aria-busy");
}
// ---- the scan under the panel
/** `early_scan/1`: the length of the JSON head, the head, then n m/z and n intensities as doubles */
function parse(/** @type {ArrayBuffer} */ buf) {
  const n0 = new DataView(buf).getUint32(0, true), h = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, n0)));
  if (!Number.isSafeInteger(h.n) || h.n < 0 || buf.byteLength !== 4 + n0 + 16 * h.n) throw new RangeError();
  const v = new Float64Array(buf.slice(4 + n0));
  return { h, mz: v.subarray(0, h.n), y: v.subarray(h.n, 2 * h.n) };
}
function drawScan(/** @type {HTMLCanvasElement} */ cv, /** @type {ReturnType<typeof parse>} */ d) {
  const { g, W, H } = setup(cv);
  if (W <= M.l + M.r || H <= M.t + M.b) { if (d === scan) axis = null; return; }
  let x0 = Infinity, x1 = -Infinity, y1 = 0;
  for (let i = 0; i < d.mz.length; i++) { const x = d.mz[i], y = d.y[i]; if (x < x0) x0 = x; if (x > x1) x1 = x; if (y > y1) y1 = y; }
  if (!(x1 > x0)) { x0 = (x0 === Infinity ? 0 : x0) - 1; x1 = x0 + 2; }
  const pad = (x1 - x0) * 0.02; x0 -= pad; x1 += pad; y1 = y1 || 1;
  if (d === scan && surveyZoom) [x0, x1] = surveyZoom;
  // Use the indexed plot's units, margins, device scale and dense-column painter.
  const { X, Y } = axes(g, W, H, x0, x1, y1 * 1.08, fmt, { xt: "m/z", yt: YT_I,
    xn: Math.max(10, Math.round((W - M.l - M.r) / (48 * fz()))) });
  if (d === scan) axis = { x0, x1, L: M.l, Rm: M.r, w: W };
  const color = d.h.level === 2 ? ecss("--lv2a") : PAL[0];
  g.strokeStyle = color; g.lineWidth = d.h.profile ? 1.2 : 1.4;
  if (!d.h.profile) {
    drawSpec.sticks(g, d, { X, Y, W, x0, x1, color, vis0: 0, vis1: d.mz.length });
    return;
  }
  g.save();
  g.beginPath(); g.rect(M.l, M.t, W - M.l - M.r, H - M.t - M.b); g.clip();
  g.beginPath();
  for (let i = 0; i < d.mz.length; i++) {
    if (i) g.lineTo(X(d.mz[i]), Y(d.y[i]));
    else g.moveTo(X(d.mz[i]), Y(d.y[i]));
  }
  g.stroke(); g.restore();
}
function showScan() {
  if (!pre || !scan) return;
  const host = /** @type {HTMLElement} */ (document.getElementById("dpanels")), [hc, hs] = W.ticSpecHeights(!!child);
  // A verified product takes a third row. Keep manual sizes and any early XIC in place.
  if (pre.h === autoHeight && hc !== autoHeight && !XP.panel()) {
    pre.h = autoHeight = hc; apply(pre);
  }
  const top = E.panels.reduce((/** @type {number} */ end, /** @type {Pannello} */ q) =>
    q.tab === pre.tab ? Math.max(end, q.y + q.h) : end, pre.y + pre.h) + pnlGap();
  sbox = showRow(host, sbox, scan, "scanprov", top, hs);
  let bottom = top + hs;
  if (child) {
    childBox = showRow(host, childBox, child, "scanprov-ms2", bottom + pnlGap(), hs);
    bottom += pnlGap() + hs;
  }
  host.style.minHeight = bottom + 16 + "px";
}
function childKey(/** @type {KeyboardEvent} */ e) {
  if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || !["ArrowLeft", "ArrowRight"].includes(e.key)) return;
  if (childBox?.querySelector("canvas") !== e.currentTarget) return;
  e.preventDefault(); e.stopPropagation();
  if (!e.repeat) stepChild(e.key === "ArrowRight" ? 1 : -1);
}
function showRow(/** @type {HTMLElement} */ host, /** @type {HTMLElement | null} */ box,
  /** @type {ReturnType<typeof parse>} */ d, /** @type {string} */ id, /** @type {number} */ top, /** @type {number} */ hs) {
  if (!box) {
    box = document.createElement("section"); box.id = id; box.className = "card";
    const head = document.createElement("h3"), note = document.createElement("p"), cv = document.createElement("canvas");
    head.id = id + "-h"; head.className = "sm"; note.id = id + "-n"; note.className = "sm muted";
    box.append(head, note, cv); box.setAttribute("aria-labelledby", head.id);
    if (id === "scanprov") box.setAttribute("aria-description", T("load.sprov.note"));
    if (d === scan) bindSurvey(cv);
    else {
      cv.tabIndex = 0;
      cv.setAttribute("aria-keyshortcuts", "ArrowLeft ArrowRight");
      cv.title = "← MS² →";
      cv.addEventListener("keydown", childKey);
    }
  }
  if (!box.isConnected) host.appendChild(box);
  Object.assign(box.style, { position: "absolute", left: "0", top: top + "px", width: pre.w + "px", height: hs + "px", boxSizing: "border-box", display: "flex", flexDirection: "column" });
  const cv = /** @type {HTMLCanvasElement} */ (box.querySelector("canvas")); Object.assign(cv.style, { flex: "1", minHeight: "0", width: "100%" });
  const h = d.h, level = h.level === 2 ? "MS² · " : h.level === 1 ? "MS¹ · " : "";
  const precursor = h.level === 2 && Number.isFinite(h.prec) && h.prec > 0
    ? T("dda.kid.prec", { prec: "m/z " + I18N.fix(h.prec, 4) }) + " · " : "";
  const pending = id === "scanprov" && pendingSelection ? " · " + T("load.sprov.pending", { rt: I18N.fix(lastCur, 2) }) : "";
  const title = level + precursor + T("load.sprov.title", { scan: I18N.fix(h.k + 1, 0), rt: I18N.fix(h.rt, 2), n: I18N.fix(h.n, 0) }) + pending;
  /** @type {HTMLElement} */ (box.querySelector("h3")).textContent = title;
  /** @type {HTMLElement} */ (box.querySelector("p")).textContent = h.filter || "";
  cv.setAttribute("role", "img"); cv.setAttribute("aria-label", title);
  drawScan(cv, d);
  if (W.TDATI) W.TDATI.series(cv, { title, xl: "m/z", yl: T("load.sprov.yl"), series: [{ x: d.mz, y: d.y, name: noExt(shownKey) }] });
  return box;
}
// Only horizontal drags select a mass range. Leave vertical scrolling to the tablet.
function bindSurvey(/** @type {HTMLCanvasElement} */ cv) {
  gestures?.abort();
  gestures = new AbortController();
  const opts = { signal: gestures.signal };
  cv.style.cursor = "crosshair"; cv.style.touchAction = "pan-y"; cv.tabIndex = 0;
  /** @type {{id:number, x:number, data:typeof scan} | null} */ let drag = null;
  let moved = false;
  const set = (/** @type {number[] | null} */ range) => {
    if (!scan || !pre) return;
    surveyZoom = range;
    drawScan(cv, scan);
  };
  cv.addEventListener("pointerdown", e => {
    if (!e.isPrimary || e.button !== 0 || !scan || !axis) return;
    moved = false;
    drag = { id:e.pointerId, x:e.clientX, data:scan };
    cv.setPointerCapture(e.pointerId);
  }, opts);
  cv.addEventListener("pointercancel", () => { drag = null; }, opts);
  cv.addEventListener("pointerup", e => {
    if (drag?.id !== e.pointerId) return;
    const start = drag, a = axis; drag = null;
    moved = start.data !== scan || Math.abs(start.x - e.clientX) > 5;
    if (!moved || start.data !== scan || !a) return;
    const left = cv.getBoundingClientRect().left + a.L, width = a.w - a.L - a.Rm;
    const mz = (/** @type {number} */ x) => a.x0 + (a.x1 - a.x0) * Math.max(0, Math.min(1, (x - left) / width));
    const lo = mz(Math.min(start.x, e.clientX)), hi = mz(Math.max(start.x, e.clientX));
    if (hi - lo > 1e-6) set([lo, hi]);
  }, opts);
  cv.addEventListener("click", e => { if (!moved) peakXic(e); }, opts);
  cv.addEventListener("dblclick", () => set(null), opts);
  cv.addEventListener("keydown", e => {
    if (!axis || e.ctrlKey || e.metaKey || e.altKey) return;
    if (e.key === "Escape" || e.key === "Backspace") set(null);
    else if (e.key === "+" || e.key === "=") {
      const q = (axis.x1 - axis.x0) / 4;
      if (q > 1e-6) set([axis.x0 + q, axis.x1 - q]);
    } else return;
    e.preventDefault(); e.stopPropagation();
  }, opts);
}
// a click on a peak of the scan asks its XIC while the file is indexed (xic-provvisorio.js): the tallest point within 5 px of the click, at its m/z
function peakXic(/** @type {MouseEvent} */ e) {
  const cv = /** @type {HTMLCanvasElement} */ (e.currentTarget), a = axis, d = scan; if (!a || !d) return;
  const px = e.clientX - cv.getBoundingClientRect().left, at = (/** @type {number} */ v) => a.L + (v - a.x0) / (a.x1 - a.x0) * (a.w - a.L - a.Rm);
  let best = -1;
  for (let i = 0; i < d.mz.length; i++) if (Math.abs(at(d.mz[i]) - px) <= 5 && (best < 0 || d.y[i] > d.y[best])) best = i;
  if (best >= 0 && d.y[best] > 0) XP.add(d.mz[best]);
}
function dropScan() {
  // the panel may go a moment before its file opens (the loading ends, then the session begins): the time chosen is kept for that file's layout
  // A redraw can snap the cursor without user input. Only follow() records a pick.
  if (chosen != null && shownKey) {
    const current = !pendingSelection && chosen === lastCur;
    handed = { name: shownKey, rt: chosen, zoom: current ? surveyZoom : null,
      survey: current ? scan?.h : null, product: current ? child?.h : null };
  }
  surveyZoom = null; gestures?.abort(); gestures = null;
  childBox?.remove(); childBox = null; child = null;
  pendingSelection = false;
  seq++; scan = null; chosen = null; lastCur = NaN;
  if (sbox) sbox.remove(); sbox = null; axis = null;
  const host = document.getElementById("dpanels"); if (host) host.style.minHeight = "";
}
/** asks the scan nearest to `rt` of the file shown; an answer that comes after another request, another file or the index is left */
async function askScan(/** @type {number} */ rt) {
  const lr = W.MZLAB_LR, name = shownKey, mine = ++seq, cursor = pre?.cur;
  const current = () => mine === seq && name === shownKey && pre && pre.cur === cursor && E.panels.includes(pre) && !S.sess;
  // A prepared table may expose just one survey. Keep its actual time visible
  // while the requested time is reserved for the indexed session.
  const cached = lr?.earlyTic?.(name)?.apex;
  pendingSelection = !!cached?.buf && cached.rt !== rt;
  if (pendingSelection && current()) {
    childBox?.remove(); child = null;
    try {
      if (scan?.h.rt !== cached.rt) scan = parse(cached.buf);
      if (scan?.h.level === 1 && scan.h.rt === cached.rt) { showScan(); return; }
    } catch (_) { /* A malformed cache must not supply a spectrum. */ }
    pendingSelection = false;
  }
  surveyZoom = null;
  scan = child = axis = null;
  sbox?.remove(); childBox?.remove();
  const host = document.getElementById("dpanels"); if (host) host.style.minHeight = "";
  if (!lr?.earlyScan || !name) return;
  try {
    const buf = await lr.earlyScan(name, { rt });
    if (!current() || !buf) return;
    scan = parse(buf); showScan();
    const p = scan.h;
    if (p.schema !== "early_scan/1" || p.level !== 1 || ![1, -1].includes(p.polarity) || !Number.isSafeInteger(p.k) || p.k < 0 || !Number.isSafeInteger(p.scans) || p.k + 1 >= p.scans) return;
    // Only the engine can establish parentage. Older readers may answer an ordinary scan instead.
    const raw = await lr.earlyScan(name, { parent: p.k });
    if (!current() || !raw) return;
    const product = verifiedChild(raw, p, p.k + 1);
    if (product) { child = product; showScan(); }
  } catch (_) { /* A missing scan or unsupported parent request waits for the index. */ }
}
function verifiedChild(/** @type {ArrayBuffer} */ raw, /** @type {any} */ p, /** @type {number} */ k) {
  const product = parse(raw), h = product.h;
  if (h.schema !== p.schema || h.level !== 2 || h.parent !== p.k || h.k !== k || h.scans !== p.scans ||
      h.sample !== p.sample || !["master", "dependent"].includes(h.parentSource) || h.polarity !== p.polarity ||
      !Number.isFinite(h.rt) || !(Number.isFinite(h.prec) && h.prec > 0) || !h.n) return null;
  if ((h.lo != null || h.hi != null) && !(Number.isFinite(h.lo) && Number.isFinite(h.hi) && h.lo > 0 && h.lo < h.hi)) return null;
  return product;
}

// Try just the adjacent physical row. A rejected request leaves the current product visible.
async function stepChild(/** @type {number} */ direction) {
  if (!child || !scan || !pre || pendingSelection || S.sess || pre.cur !== lastCur) return;
  const p = scan.h, k = child.h.k + direction, name = shownKey, mine = ++seq;
  if (k <= p.k || k >= p.scans) return;
  try {
    const raw = await W.MZLAB_LR.earlyScan(name, { parent: p.k, k });
    if (!raw || mine !== seq || name !== shownKey || !pre || !E.panels.includes(pre) || pre.cur !== lastCur || S.sess) return;
    const product = verifiedChild(raw, p, k);
    if (!product) return;
    product.h.manual = true;
    chosen = lastCur; child = product; showScan();
  } catch (_) { /* The final table can still provide navigation. */ }
}
// the cursor of the panel (click, drag of its dot, arrows) picks the scan: read once the gesture has drawn
function follow() {
  if (!pre) return;
  const panel = pre;
  // Save an immediate pick before indexing can finish. For mouse clicks the
  // window mouseup handler commits the cursor after the panel's pointerup.
  if (panel.cur !== lastCur) chosen = panel.cur;
  FRAME.next(() => {
    if (panel !== pre || panel.cur === lastCur) return;
    if (panel.cur == null) { handed = chosen = null; dropScan(); return; }
    lastCur = chosen = panel.cur;
    askScan(lastCur);
  });
}
function apex() {
  const t = tics.get(shownKey); let b = -1; if (!t) return null;
  for (let i = 0; i < t.y.length; i++) {
    if (Number.isFinite(t.rt[i]) && Number.isFinite(t.y[i]) && t.y[i] > (b < 0 ? 0 : t.y[b])) b = i;
  }
  return b < 0 ? null : t.rt[b];
}
// This total comes from the file. The indexed TIC can instead sum the decoded peaks.
function traceSource() {
  const label = document.createElement("span"), note = document.createElement("span");
  label.className = "pre-source sm muted";
  label.style.whiteSpace = "nowrap";
  label.textContent = T("load.tprov.source", {});
  label.title = T("load.tprov.note", {});
  note.className = "sr-only"; note.textContent = " " + label.title;
  label.append(note);
  return label;
}
function create() {
  // the time chosen on an earlier panel of this same file stays (the panel is made again when the loading list changes)
  if (handed && handed.name !== shownKey) handed = null;
  const [hc] = W.ticSpecHeights(), at = handed ? handed.rt : apex();
  autoHeight = hc;
  pre = addPanel("chrom", { tab: "pre", kind: "tic", norm100: true, x: 0, y: 0, w: hostWidth(), h: hc, full: true, _pre: series });
  ["pointerup", "keyup", "dblclick"].forEach(ev => pre.el.addEventListener(ev, follow));
  // the scan at the apex of the trace, where the first layout puts its spectrum; the cursor of the panel says so
  if (at != null) { pre.cur = lastCur = at; if (handed) chosen = at; askScan(at); }
  const hd = pre.el.querySelector(".hd");
  hd.insertBefore(traceSource(), hd.querySelector(".ctl"));
  lock(true); XP.wire(pre);
  const xic = hd.querySelector(".pre-xic");
  if (xic) {
    Object.assign(xic.style, { minWidth: "0", whiteSpace: "nowrap" });
    xic.querySelector("input").style.minWidth = "0";
  }
  syncWork(); fitWidth();      // the panels take the place of the landing; the width is the real one from now on
}
/** the panel leaves: the loading was cancelled or failed, or its file did not open in it */
function drop() {
  dropScan(); const p = pre; XP.drop(); pre = null; shownKey = "";
  if (!p) return;
  if (E.panels.includes(p)) closePanel(p);
  syncWork();
}
function sync() {
  if (busy) return;
  busy = true;
  try {
    const loading = (typeof UPBUSY !== "undefined" && UPBUSY > 0) || OPENNOW.busy() > 0;
    if (!loading) tics.clear();
    if (S.sess) return;      // from here the first layout of the session takes the panel (adopt) or settle removes it
    const r = loading && !E.panels.some((/** @type {Pannello} */ q) => q.tab !== "pre") ? pick() : null;      // its own panels (the TIC, the XIC asked from it) are on the tab "pre"
    if (!r) { drop(); return; }
    if (pre && shownKey === r.name) { XP.sync(); return; }
    drop();
    shownKey = r.name; create();
  } finally { busy = false; }
}
// Only the layout adopting this exact chromatogram may take the two canvases.
// Transfer synchronously before addPanel installs its listeners and ResizeObserver.
const earlyCanvases = new WeakMap();
/** @param {HTMLElement | null} box */
function releaseCanvas(box) {
  const cv = box?.querySelector("canvas");
  if (!cv) return;
  if (box === childBox) {
    cv.removeEventListener("keydown", childKey);
    cv.removeAttribute("aria-keyshortcuts");
    cv.removeAttribute("title");
  }
  cv.removeAttribute("tabindex");
  cv.removeAttribute("style");
  // The early data button and description belong to the outgoing section.
  const chart = /** @type {any} */ (cv);
  delete chart._tdBtn; delete chart._desc;
  cv.removeAttribute("aria-describedby");
  return cv;
}
function take(/** @type {object} */ panel) {
  const pair = earlyCanvases.get(panel);
  earlyCanvases.delete(panel);
  return pair;
}
/** the first layout of `f0` takes the panel: the same object, canvas and zoom, on the file's tab and the layout's size; null when it is not this file's */
function adopt(/** @type {string} */ t, /** @type {FileAperto} */ f0, /** @type {number} */ w, /** @type {number} */ h) {
  const p = pre;
  if (!p || !f0 || !E.panels.includes(p) || fileBase(f0.file) !== fileBase(shownKey)) return null;
  p.el.querySelector(".pre-source")?.remove();
  lock(false); p.el.querySelector(".pre-xic")?.remove(); XP.adopt(t);
  ["pointerup", "keyup", "dblclick"].forEach(ev => p.el.removeEventListener(ev, follow));
  if (scan && !pendingSelection && p.cur === lastCur) {
    // Retain a zoomed survey. Otherwise an untouched preview must let the
    // indexed layout choose the apex across all files, regardless of load order.
    if (surveyZoom && Number.isFinite(p.cur)) chosen = p.cur;
    earlyCanvases.set(p, { survey: releaseCanvas(sbox), product: child && releaseCanvas(childBox) });
  }
  dropScan();
  pre = null; shownKey = ""; delete p._pre;
  // The declared current and the sum of profile points have different scales.
  // Never apply a percentage zoom to counts. Keep user zoom in relative units.
  if (!p.zoomY) delete p.norm100;
  Object.assign(p, { tab: t, x: 0, y: 0, w, h, full: true });
  apply(p); ctl(p); draw(p);
  return p;
}
// A file without declared TIC can expose zero placeholders until the peaks have been summed.
// A flat zero trace has no usable apex. Wait for the indexed view instead of selecting row zero.
function usableTic(/** @type {any} */ t) {
  const y = t?.y || t?.tic;
  return !!(t?.rt?.length > 1 && y?.length === t.rt.length && y.some((/** @type {number} */ v) => Number.isFinite(v) && v > 0));
}
// A native reader can publish the trace before its first pass reaches the survey.
// Only retry on the same live panel, once, while the cursor is still automatic.
const retried = new WeakSet();
function onIndex(/** @type {any} */ d) {
  if (!d?.name || (!d.early_tic && shownKey !== d.name)) return;
  const panel = pre, trace = usableTic(d.early_tic);
  if (trace) tics.set(d.name, { rt: d.early_tic.rt, y: d.early_tic.y || d.early_tic.tic });
  sync();
  if (!trace || !panel || panel !== pre || d.name !== shownKey || S.sess || scan || chosen != null ||
      pre.cur !== lastCur || retried.has(panel) || !E.panels.includes(panel)) return;
  const rt = W.MZLAB_LR?.earlyTic?.(shownKey)?.apex?.rt;
  if (rt !== lastCur || rt !== apex()) return;
  retried.add(panel);
  askScan(rt);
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

// Keep the provisional canvases while the indexed scan is resolved. An intervening
// cursor gesture, file switch, panel close or session reset owns the next draw.
async function resolveSurvey(/** @type {any} */ c, /** @type {any} */ sp, /** @type {FileAperto} */ f, /** @type {any} */ h) {
  const session = S.sess, k = f.k, initial = [sp.r0, sp.r1, sp.si], product = E.panels.find(p => p.id === sp.duo);
  const live = () => S.sess === session && E.files[k] === f && !f.gone && E.panels.includes(c) && E.panels.includes(sp) &&
    sp.link === c.id && sp.k === k && sp.level === 1 && !sp.filt && !sp.all && !c.sel;
  const current = () => live() && c.cur === h.rt && sp.r0 === initial[0] && sp.r1 === initial[1] && sp.si === initial[2];
  const hit = await indexedScan(h.survey, f, 1).catch(() => null);
  if (!current()) return;
  if (!hit) { draw(sp); return; }
  Object.assign(sp, { si: hit.si, r0: hit.rt - 1e-4, r1: hit.rt + 1e-4 });
  c.cur = hit.rt;
  ctl(sp); draw(c); draw(sp); uiSave();
  if (!product || !h.product || !W.DDA || product.dda !== sp.id) return;
  const [ms2, table] = await Promise.all([indexedScan(h.product, f, 2), W.DDA.get(k)]);
  if (!ms2 || table.parent[table.idx.get(ms2.sid)] !== hit.sid || !live() || !E.panels.includes(product) || sp.duo !== product.id ||
      product.dda !== sp.id || sp.si !== hit.si || c.cur !== hit.rt || product.ion != null || product.avg || (product.sid != null && !product.auto)) return;
  sp._auto = hit.sid;
  await W.DDA.selectMs2(product, ms2.sid, { parent: false, zoom: false, auto: !h.product.manual });
}

/** the first layout puts its linked spectrum `sp` where the user put the cursor before the index (once); false: nothing chosen, the layout shows the apex */
function spectrumAt(/** @type {any} */ c, /** @type {any} */ sp, /** @type {FileAperto} */ f) {
  const h = handed; handed = null;
  if (!h || !f || fileBase(f.file) !== fileBase(h.name)) return false;
  const rt = h.rt;
  const dt = Math.max((f.rt_max - f.rt_min) / Math.max(f.ms1 + f.ms2 - 1, 1), 0.005);
  c.cur = rt; Object.assign(sp, { k: f.k, level: f.lv, r0: rt - dt / 2, r1: rt + dt / 2, zoom: h.zoom });
  ctl(sp); draw(c); uiSave();
  if (h.survey && sp.level === 1 && E.files?.[f.k] === f) resolveSurvey(c, sp, f, h).catch(() => { /* An unavailable product stays with the indexed DDA selection. */ });
  else draw(sp);
  return true;
}
addEventListener("resize", () => { if (sbox && scan && pre) FRAME.next(showScan); });
addEventListener("mzlab-index", (/** @type {any} */ e) => onIndex(e && e.detail));
// feed: the events that arrived before this module was loaded (area-lavoro.js loads it at the first early_tic)
// Secondary information on the file name only, never another live progress label.
function detail(/** @type {string} */ name, /** @type {number} */ pc) {
  return pre && shownKey === name ? XP.detail() || (!scan ? T("load.tprov.ix", { pc: I18N.fix(pc, 0) }) : "") : "";
}
W.TICPROV = { take, detail, sync, adopt, drop, spectrumAt, scan: () => scan && scan.h, settle: () => { if (pre) drop(); }, panel: () => pre, panels: () => [pre, XP.panel()].filter(Boolean), feed: (/** @type {any[]} */ ds) => ds.forEach(onIndex) };
