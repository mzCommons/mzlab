// @ts-strict
"use strict";
// Lens of the mass spectrum: passing over a peak (or choosing it with the keys or a tap) shows a small XIC of that ion, one file, with the tolerance of the
// button «XIC» (xic-spettro.js) and the line of the scan the spectrum shows. Transient: no state, no area, no integration. It sits in a fixed place, a top corner
// of the plot (the other one when the peak or the pointer is in it; the whole width, narrow plots), never at the pointer. A click or Enter on the lens
// makes it the XIC panel of the button (XICBTN.commit). Values come from api/xicbin as the engine gives them; the drawing keeps min and max of every pixel column.
// The trace is a thin neutral line; only the peaks a real elution supports (QUALITA.candidates, asked once per trace, never in the pointer handler) are filled
// and labelled, so a lone spike of a tiny autoscaled XIC stays a line (#4766). Pinned or focused, the lens shows the S/N of the peak under the scan line.
// Classic helpers used by name: xicBin, J, UIP, E, M, ecss, fmt, ESC, TDATI, XICBTN, PK (picchi.js), specPick (eventi.js).
(() => {
  /** @param {string} k @param {any} [v] */
  const T = (k, v) => I18N.t(k, v);
  const W = 232, H = 132, EDGE = 2, CLEAR = 12, CACHE_MAX = 64, MINH = 84;      // no DOM title or axis: the canvas holds the ion + tolerance, the plot, its ticks and NL; the file is the tooltip
  /** @typedef {{ rt: number[], y: number[] }} Trace */
  /** @typedef {{ m: number, req: { f: any, args: any[], text: string, channel?: string | null }, key: string }} Want */
  /** @type {WeakMap<any, any>} */
  const ST = new WeakMap();
  /** @type {Map<string, Trace>} least recently used last */
  const LRU = new Map();
  /** @type {any} */ let cur = null;                            // the panel whose lens is open
  let busy = false, seq = 0, fullNow = null;               // fullNow: the key F / corner button choice (whole run or window), until the setting changes; null follows the setting UIP.xicFull
  const isFull = () => fullNow == null ? !!UIP.xicFull : fullNow;
  /** @type {Want | null} */ let want = null;
  /** @type {any} */ let live = null;
  /** @type {any} */ let grace = 0;                          // a hover lens leaves 0.45 s after the pointer left its peak, so the pointer can travel to the lens (and its corner button)
  const GRACE = 450, UV_HW = 5;
  /** @param {any} p */
  const later = p => { if (!grace) grace = setTimeout(() => { grace = 0; const s = ST.get(p); if (s && !s.sticky && !s.hot) close(p); }, GRACE); };
  const keepOpen = () => { clearTimeout(grace); grace = 0; };

  /** @param {any} p */
  function st(p) {
    let s = ST.get(p);
    if (s) return s;
    const el = document.createElement("div");
    el.className = "xl"; el.hidden = true; el.tabIndex = 0; el.setAttribute("role", "button");
    el.innerHTML = '<canvas aria-hidden="true"></canvas><span class="xl-z" aria-hidden="true"><svg viewBox="0 0 16 16" width="12" height="12"><path d="M2 8h12M2 8l3-3M2 8l3 3M14 8l-3-3M14 8l-3 3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg></span>';
    const zb = /** @type {HTMLElement} */ (el.querySelector(".xl-z"));      // a mouse target only (a button inside the lens would be nested interactive content): the key F does the same
    zb.addEventListener("click", e => { e.stopPropagation(); zoomOf(p); });
    const cv = /** @type {HTMLCanvasElement} */ (el.querySelector("canvas")), dpr = window.devicePixelRatio || 1;
    s = { h: 0, el, cv, m: null, key: "", dis: null, sticky: false, scan: "", tr: null, raf: 0, said: "", wired: false, text: "", file: "", color: "", w: 0, ptr: null };
    ST.set(p, s); fit(s, W); fitH(s, H);
    p.cv.after(el);
    el.addEventListener("click", () => commitOf(p));
    el.addEventListener("keydown", e => { if ((e.key === "f" || e.key === "F") && !e.ctrlKey && !e.metaKey && !e.altKey) { e.preventDefault(); e.stopPropagation(); zoomOf(p); return; } if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); commitOf(p); } });
    el.addEventListener("mouseenter", () => { keepOpen(); s.hot = true; });
    el.addEventListener("focus", () => { if (s.tr && cur === p) paint(p, s); });
    el.addEventListener("blur", () => { if (s.tr && cur === p) paint(p, s); });
    el.addEventListener("mouseleave", e => { s.hot = false; if (!s.sticky && !(e.relatedTarget instanceof Node && p.cv.contains(e.relatedTarget)) && e.relatedTarget !== p.cv) close(p); });
    TDATI.attach(el, () => tableOf(s));
    return s;
  }
  /** window around the peak <-> whole run @param {any} p */
  function zoomOf(p) { fullNow = !isFull(); if (window.XICBTN && XICBTN.syncFull) XICBTN.syncFull(); const s = ST.get(p); if (s && s.tr) paint(p, s); }
  /** the width of the lens and of its canvas (the whole plot width on a narrow plot) @param {any} s @param {number} w */
  function fit(s, w) {
    if (s.w === w && s.cv.width) return;
    const dpr = window.devicePixelRatio || 1; s.w = w;
    s.el.style.width = w + "px"; s.cv.width = Math.round(w * dpr); s.cv.style.width = w + "px";
  }
  /** the height of the lens: the full one, less when the plot is short (the panel clips what goes past its bottom edge) @param {any} s @param {number} h */
  function fitH(s, h) {
    if (s.h === h && s.cv.height) return;
    const dpr = window.devicePixelRatio || 1; s.h = h;
    s.el.style.height = h + "px"; s.cv.height = Math.round((h - 2) * dpr); s.cv.style.height = h - 2 + "px";
  }
  /**
   * The fixed place of the lens: the top right corner of the plot, the top left one when the peak (its apex) or the pointer would be under it, the whole width
   * below the top edge when the plot is too narrow for two lenses. Nothing moves in the layout: it floats over the plot.
   * @param {any} p @param {any} s @param {number} m @param {{ mz: number[], y: number[] }} d0
   */
  function place(p, s, m, d0) {
    const a = p._a, plotW = a.W - M.l - M.r;
    let left = 0, w = W;
    if (plotW < 2 * W + 3 * EDGE + CLEAR) { w = Math.max(W, p.cv.offsetWidth - 2 * EDGE); left = EDGE; }
    else {
      let j = -1; d0.mz.forEach((v, i) => { if (Math.abs(v - m) < 0.6 && (j < 0 || Math.abs(v - m) < Math.abs(d0.mz[j] - m))) j = i; });
      /** @type {[number, number][]} */ const pts = [[a.X(m), j < 0 ? 0 : a.Y(d0.y[j])]];
      if (s.ptr) pts.push(s.ptr);
      /** @param {number} x0 */
      const hit = x0 => pts.some(([x, y]) => x >= x0 - CLEAR && x <= x0 + W + CLEAR && y <= EDGE + s.h + CLEAR);
      const right = a.W - M.r - W - EDGE, lft = M.l + EDGE;
      left = !hit(right) || hit(lft) ? right : lft;
    }
    fit(s, w); fitH(s, Math.max(MINH, Math.min(H, p.cv.offsetHeight - 2 * EDGE)));
    s.el.style.left = p.cv.offsetLeft + left + "px"; s.el.style.top = p.cv.offsetTop + EDGE + "px";
  }
  /** @param {any} p */
  function commitOf(p) {
    const s = ST.get(p); if (!s || s.m == null) return; const m = s.m, uv = s.uv; close(p);
    if (uv) { import("./xwc.js").then(x => x.band(p, uv[0], uv[1], p.k, false)); return; }      // a UV lens opens the band as the XWC panel
    XICBTN.commit(p, m);
  }

  // ---------------------------------------------------------------- data: one request in flight, the last wish wins, 64 traces kept
  /** @param {string} key @returns {Trace | undefined} */
  function cached(key) { const t = LRU.get(key); if (t) { LRU.delete(key); LRU.set(key, t); } return t; }
  /** @param {string} key @param {Trace} t */
  function keep(key, t) { LRU.delete(key); LRU.set(key, t); while (LRU.size > CACHE_MAX) LRU.delete(/** @type {string} */ (LRU.keys().next().value)); }
  /** asks for the trace of the wish; a vanished wish discards the answer @param {any} p */
  function pump(p) {
    if (busy || !want || cur !== p) return;
    const w = want, s = ST.get(p), t = cached(w.key);
    if (t) { show(p, s, w, t); return; }
    busy = true; const my = ++seq;
    const [mz, tol] = w.req.args, f = w.req.f;
    const can = w.req.channel;      // inside the channel the spectrum follows (canali.js), otherwise the whole level
    (can ? J(`api/xic?k=${f.k}&mz=${mz}&tol=${tol}&level=${f.lv}&channel=${encodeURIComponent(can)}`).then(j => j.traces ? j.traces[0] : j) : xicBin(`api/xicbin?k=${f.k}&mz=${mz}&tol=${tol}&level=${f.lv}`).then(j => j.traces[0])).then(tr => {
      busy = false; if (!tr) return;
      keep(w.key, tr);
      if (my === seq && want === w && cur === p) show(p, s, w, tr, true); else pump(p);
    }, () => { busy = false; if (want === w) close(p); });
  }
  /** a fresh response is drawn at once (it is not in the pointer handler, and waiting for the next frame would add one to the preview); a cached trace waits for the frame @param {any} p @param {any} s @param {Want} w @param {Trace} t @param {boolean} [now] */
  function show(p, s, w, t, now) {
    if (!p._a || s.scan !== viewKey(p)) { close(p); return; }      // the spectrum was emptied, or went to another scan or file, while the trace was on its way
    s.tr = t; s.m = w.m; s.text = w.req.text; s.file = w.req.f.label || ""; s.color = w.req.f.color || "";
    place(p, s, w.m, p._a.data[0].d);
    s.el.title = withFile(s);
    s.el.hidden = false;
    FRAME.cancel(s.raf);
    if (now) paint(p, s); else s.raf = FRAME.next(() => paint(p, s));
  }

  // ---------------------------------------------------------------- drawing
  /** the apex of a trace (first maximum) @param {Trace} t */
  const apex = XICDRAW.apex;
  /** the evidence of the peak under the scan line, for a pinned or focused lens: S/N and scans, "none here", or why no method judged the trace
   * @param {any} c trace-candidates/1 @param {any} at the candidate under the scan line */
  function evidence(c, at) {
    if (!c || c.state === "none") return "";
    if (c.state !== "ok") return T("xiclens.snNa");
    if (!at) return T("xiclens.noPeak");
    return at.sn == null ? T("xiclens.snZero", { scans: at.scans }) : T("xiclens.sn", { sn: at.sn >= 100 ? Math.round(at.sn) : at.sn.toFixed(1), scans: at.scans });
  }
  /** @param {any} p @param {any} s */
  function paint(p, s) {
    const t = /** @type {Trace | null} */ (s.tr); if (!t || cur !== p) return;
    const cv = /** @type {HTMLCanvasElement} */ (s.cv), g = /** @type {CanvasRenderingContext2D} */ (cv.getContext("2d")), dpr = cv.width / s.w;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    // the candidates are asked once per trace; a stale answer (the lens moved to another ion) is kept for its trace and not drawn
    const c = s.uv ? null : XICCANDS.of(t, () => { if (s.tr === t && cur === p) paint(p, s); }), cs = XICCANDS.list(c, t), sr = scanRt(p);
    const at = XICCANDS.under(cs, sr), lab = XICCANDS.labelled(cs, sr), b = lab ? lab.i[0] : apex(t);
    s.cv.title = "";
    if (!t.rt.length) { g.clearRect(0, 0, s.w, s.h); g.fillStyle = ecss("--muted"); g.font = "10px sans-serif"; g.fillText(T("xiclens.empty"), 6, s.h / 2); return; }
    const win = isFull() ? null : XICDRAW.peakWindow(t, b, sr), zb = s.el.querySelector(".xl-z");
    if (zb) { zb.hidden = !XICDRAW.peakWindow(t, b, sr); zb.title = T(isFull() ? "xiclens.zoom" : "xiclens.full"); }
    const note = s.uv ? "" : evidence(c, at), pinned = s.sticky || s.el === document.activeElement;
    // the lens draws the measured trace and the line of the scan only: no tint, no baseline, no apex label (an area on a flat or saturated peak means nothing);
    // the candidates still choose the window and the S/N line
    const r = XICDRAW.draw(g, s.w, s.h - 2, t, { win, title: s.text, max: s.uv ? "" : T("xiclens.max"), line: ecss("--line"), ink: ecss("--ink"), muted: ecss("--muted"), accent: s.color || ecss("--accent"), scanRt: sr, label: false, cands: null, note: pinned ? note : "" });
    if (r && r.pick) s.cv.title = T("xiclens.rt");
    const msg = T("xiclens.say", { ion: withFile(s), rt: t.rt[b].toFixed(2), y: fmt(t.y[b]) }) + (note ? ". " + note : "");
    s.el.setAttribute("aria-label", msg + " " + T("xiclens.keys"));
    if (msg !== s.said) { s.said = msg; announce(msg, s.sticky); }
  }
  /** the ion with its file, for the screen reader and the table (the file is cut with an ellipsis on the lens) @param {any} s */
  const withFile = s => s.file && !oneFile() ? `${s.text} · ${s.file}` : s.text;
  /** the RT of the scan the spectrum shows @param {any} p */
  const scanRt = p => p.r0 != null && p.r1 != null ? (p.r0 + p.r1) / 2 : null;
  /** one short sentence for the screen reader, only for a peak chosen with the keys or a tap (hovering would read at every move) @param {string} msg @param {boolean} on */
  function announce(msg, on) {
    if (!on) return;
    if (!live) { live = document.createElement("div"); live.className = "sr-only"; live.setAttribute("role", "status"); live.setAttribute("aria-live", "polite"); document.body.appendChild(live); }
    live.textContent = msg;
  }
  /** the table of the data: RT and intensity of the trace as the engine gave it @param {any} s */
  function tableOf(s) {
    const t = /** @type {Trace | null} */ (s.tr); if (!t) return null;
    return { title: T("xiclens.table", { ion: withFile(s) }), head: [T("xiclens.col.rt"), T("xiclens.col.y")], rows: t.rt.map((r, i) => [TDATI.num(r, 4), TDATI.num(t.y[i], 1)]), rowHeader: false };
  }

  // ---------------------------------------------------------------- hooks (eventi.js, xic-spettro.js)
  /** the scan window and the zoom of the spectrum: when they change the lens goes @param {any} p */
  const viewKey = p => `${p.r0}|${p.r1}|${p._a ? p._a.x0 + "|" + p._a.x1 + "|" + p._a.W : ""}`;
  /** @param {any} p @param {number} m @param {boolean} sticky */
  function open(p, m, sticky) {
    const req = XICBTN.lensArgs(p, m); if (!req) return;
    const s = st(p);
    if (!s.wired) { s.wired = true; p.cv.addEventListener("wheel", () => close(p), { passive: true }); p.cv.addEventListener("contextmenu", () => close(p)); }
    const key = `${FILEMEM.id(req.f)}|${req.f.lv}|${req.args.join("|")}|${req.channel || ""}`;
    if (cur && cur !== p) close(cur);
    cur = p; s.sticky = sticky; s.scan = viewKey(p);
    if (!want || want.key !== key) { want = { m, req, key }; s.said = ""; }
    pump(p);
  }
  /** the pointer moves over the spectrum: the lens follows the peak under it, only when the peak changes @param {any} p @param {number} px @param {number} py @param {boolean} dragging */
  function move(p, px, py, dragging) {
    if (!(p.uv ? UIP.uvLens : UIP.xicLens) || p._exp || dragging || p.rul || (p.meas && p.meas.ref != null) || !p._a) { if (cur === p && !ST.get(p)?.sticky) close(p); return; }
    keepOpen();
    const a = p._a, inBox = px >= M.l && px <= a.W - M.r && py >= M.t && py <= a.H - M.b;
    const s = ST.get(p), over = s && !s.el.hidden && px >= s.el.offsetLeft - p.cv.offsetLeft && px <= s.el.offsetLeft - p.cv.offsetLeft + s.w && py >= s.el.offsetTop - p.cv.offsetTop && py <= s.el.offsetTop - p.cv.offsetTop + s.h;
    if (over) return;
    if (s) s.ptr = [px, py];
    if (p.uv) { moveUv(p, px, inBox); return; }
    const m = inBox ? specPick(p, px, py) : null;      // the same ion as the hover box: a precursor flag, the label under the pointer, else the highlighted peak (owner, 11 Dec)
    if (m == null) { if (s && s.dis != null) s.dis = null; if (cur === p && !(s && s.sticky)) later(p); return; }
    if (s && s.dis === m) return;
    if (cur === p && s && s.m === m && !s.el.hidden) return;
    if (cur === p && want && want.m === m) return;
    open(p, m, false);
  }
  /** anywhere inside the box of a precursor flag ▼ or ▽ (dda-marcatori.js, `ion`) the pointer means that precursor, wherever it is along x (owner, 14 Dec) @param {any} p @param {number} px @param {number} py @returns {number | null} */
  /** UV spectrum: the chromatogram of the wavelength under the pointer (rounded to 1 nm) with a 10 nm window (± UV_HW), sliced from the matrix the spectrum holds @param {any} p @param {number} px @param {boolean} inBox */
  function moveUv(p, px, inBox) {
    const a = p._a, s = ST.get(p), keepIt = !!(s && s.sticky);
    const nm = inBox && a.uvd ? Math.round(a.x0 + (px - M.l) / (a.W - M.l - M.r) * (a.x1 - a.x0)) : null;
    if (nm == null || !window.UVSPEC) { if (s && s.dis != null) s.dis = null; if (cur === p && !keepIt) later(p); return; }
    if (s && s.dis === nm) return;
    if (cur === p && s && s.m === nm && !s.el.hidden) return;
    const t = window.UVSPEC.bandTrace(p.k, nm, UV_HW); if (!t) return;
    const s2 = st(p);
    if (!s2.wired) { s2.wired = true; p.cv.addEventListener("wheel", () => close(p), { passive: true }); p.cv.addEventListener("contextmenu", () => close(p)); }
    if (cur && cur !== p) close(cur);
    cur = p; s2.sticky = false; s2.scan = viewKey(p); s2.uv = [nm - UV_HW, nm + UV_HW];
    const f = a.f || {}; s2.tr = t; s2.m = nm; s2.text = T("xiclens.uv", { nm, hw: UV_HW }); s2.file = f.label || ""; s2.color = f.color || "";
    place(p, s2, nm, { mz: a.uvd.nm, y: a.uvd.y });
    s2.el.title = withFile(s2); s2.el.hidden = false; FRAME.cancel(s2.raf); paint(p, s2);
  }
  /** the pointer left the spectrum: the lens stays only when it went onto the lens @param {any} p @param {MouseEvent} e */
  function leave(p, e) {
    const s = ST.get(p); if (!s) return;
    s.dis = null;
    if (e.relatedTarget instanceof Node && s.el.contains(e.relatedTarget)) return;
    if (!s.sticky) later(p);
  }
  /** a peak chosen with the keys, a tap or a click: its lens stays until Esc, another peak, a new scan or a zoom @param {any} p @param {number} m */
  function showChosen(p, m) {
    if (!UIP.xicLens || p._exp) return;
    const s = ST.get(p);
    if (s && cur === p && (s.m === m || (want && want.m === m))) { if (!s.sticky) { s.sticky = true; if (s.tr) paint(p, s); } return; }      // the lens of the hover already shows it: a click pins it as it is (no new request)
    const s2 = st(p); s2.ptr = null;
    open(p, m, true);
  }
  /** @param {any} p */
  function sync(p) {
    const s = ST.get(p); if (!s || s.el.hidden) return;
    if (s.scan !== viewKey(p)) close(p);
  }
  /** @param {any} p @param {boolean} [esc] Esc: the same peak does not reopen it until the pointer goes to another one */
  function close(p, esc) {
    keepOpen(); const s = ST.get(p); if (!s) return;
    s.dis = esc ? (s.m ?? (want && want.m)) : null; FRAME.cancel(s.raf);
    if (!s.el.hidden) { const had = s.el.contains(document.activeElement); s.el.hidden = true; if (had) p.cv.focus({ preventScroll: true }); }
    s.sticky = false; s.m = null; s.tr = null; s.uv = null;
    if (cur === p) { cur = null; want = null; seq++; }
  }
  const closeAll = () => { if (cur) close(cur); };

  ESC.registra({ id: "xic-lente", prio: 28, aperto: () => !!cur && !!ST.get(cur) && !ST.get(cur).el.hidden, chiudi: () => { if (cur) close(cur, true); } });
  /** @type {any} */ (window).XICLENS = { isFull, resetFull: () => { fullNow = null; const s = cur && ST.get(cur); if (s && s.tr) paint(cur, s); }, move, leave, show: showChosen, sync, close, closeAll, columns: XICDRAW.columns, apex, cands: (/** @type {any} */ p) => { const s = ST.get(p); return s && s.tr ? XICCANDS.peek(s.tr) : null; }, cacheSize: () => LRU.size, clear: () => LRU.clear(), trace: (/** @type {any} */ p) => { const s = ST.get(p); return s && !s.el.hidden ? s.tr : null; }, shown: (/** @type {any} */ p) => { const s = ST.get(p); return s && !s.el.hidden ? s.m : null; } };
})();
