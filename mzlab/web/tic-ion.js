// @ts-strict
"use strict";
// Ion under the TIC: passing over a TIC or base peak chromatogram shades, on the same scale, the XIC of the ion that makes the current rise there (api/tic_ion:
// the engine chooses it, a background ion never is), so the chemist sees what makes that peak and where else the ion is. Where nothing rises, nothing is drawn.
// With the keys (no shortcut as Ctrl+P) or a finger the shade follows the cursor line; Esc takes it away. Transient like the hover line: an overlay canvas, no redraw of the
// chromatogram. One request in flight, the last wish wins, the last answers and traces are kept.
// Classic helpers used by name: xicBin, J, nearIdx, E, M, ESP, HR, FRAME, I18N, EXPORTING, ecss, fpx.
(() => {
  /** @typedef {{ rt: ArrayLike<number>, y: ArrayLike<number> }} Trace */
  /** @typedef {{ s: any, rt: number, i: number, mz: number, args: number[], key: string, a: any, line: boolean, t0: number }} Want */
  const KEEP = 64, SCANS = 2000;
  /** @type {Map<string, Trace>} least recently used last */ const LRU = new Map();
  /** m/z of the ion of a scan, 0 for none, by file and scan @type {Map<string, number>} */ const IONS = new Map();
  /** @type {WeakMap<any, HTMLCanvasElement>} */ const CV = new WeakMap();
  /** @type {any} */ let cur = null; /** @type {Want | null} */ let want = null; /** @type {Want | null} */ let last = null; let busy = false, raf = 0, keys = true;
  /** ms from the move of the pointer to the shade, newest last (read by the timing test) @type {number[]} */ const ms = [];

  /** the overlay of a panel, over its canvas (out of the flow before it is inserted, or the two share the height; last in the panel, so nothing after it is restyled) @param {any} p */
  function overlay(p) {
    let c = CV.get(p); const b = p.cv;
    if (!c || !c.isConnected) { c = document.createElement("canvas"); c.className = "tic-ion"; c.setAttribute("aria-hidden", "true"); c.style.position = "absolute"; p.el.append(c); CV.set(p, c); }
    const w = b.offsetWidth, h = b.offsetHeight, r = window.devicePixelRatio || 1;
    if (c.width !== Math.round(w * r) || c.height !== Math.round(h * r)) { c.width = Math.round(w * r); c.height = Math.round(h * r); }
    c.style.cssText = `position:absolute;pointer-events:none;z-index:1;left:${b.offsetLeft}px;top:${b.offsetTop}px;width:${w}px;height:${h}px`;
    const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")); g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, h);
    return g;
  }
  /** @param {any} p */
  function wipe(p) { const c = CV.get(p); if (c) c.remove(); CV.delete(p); }

  /** the m/z beside the line, under the tag of the time (guida.js), on the side and the row where it covers no label of a peak @param {CanvasRenderingContext2D} g @param {any} a @param {number} x @param {string} text */
  function label(g, a, x, text) {
    g.font = fpx(12, "bold "); const n = g.measureText(text).width, box = (a.lbls || []).filter((/** @type {any} */ l) => l.w);
    let tx = 0, ty = 0;
    for (const dy of [34, 52, 70]) for (const l of [x + 8, x - 8 - n]) {
      if (ty || l < M.l || l + n > a.W - M.r || box.some((/** @type {any} */ b) => l < b.x + b.w && b.x < l + n && b.y < M.t + dy + 4 && M.t + dy - 12 < b.y + b.h)) continue;
      tx = l; ty = M.t + dy;
    }
    if (!ty) { tx = x + 8 + n > a.W - M.r ? x - 8 - n : x + 8; ty = M.t + 34; }
    g.textAlign = "left"; g.lineWidth = 4; g.lineJoin = "round"; g.strokeStyle = ecss("--panel"); g.fillStyle = ecss("--ink");
    g.strokeText(text, tx, ty); g.fillText(text, tx, ty);
  }
  /** @param {any} p @param {Want} w @param {Trace} t */
  function paint(p, w, t) {
    const a = p._a, s = w.s; if (!a || a !== w.a) return wipe(p);
    const g = overlay(p), k = nearIdx(t.rt, w.rt), pts = [];
    // one vertex pair for each pixel column (lowest and highest point): a long run costs as much as a short one
    let c = NaN, lo = 0, hi = 0;
    for (let i = Math.max(0, nearIdx(t.rt, a.x0) - 1); i < t.rt.length && t.rt[i] <= a.x1; i++) {
      const x = Math.round(a.X(t.rt[i])), y = a.Y(a.U(s, t.y[i]));
      if (x !== c) { if (c === c) pts.push([c, lo], [c, hi]); c = x; lo = hi = y; } else { lo = Math.max(lo, y); hi = Math.min(hi, y); }
    }
    if (c === c) pts.push([c, lo], [c, hi]);
    if (pts.length) {
      const base = a.Y(a.U(s, 0));
      g.save(); g.beginPath(); g.rect(M.l, M.t, a.W - M.l - M.r, a.H - M.t - M.b); g.clip();
      g.beginPath(); g.moveTo(pts[0][0], base); for (const [x, y] of pts) g.lineTo(x, y); g.lineTo(pts[pts.length - 1][0], base); g.closePath();
      g.fillStyle = g.strokeStyle = ecss("--accent"); g.globalAlpha = .3; g.fill(); g.globalAlpha = .9; g.lineWidth = 1;
      g.beginPath(); pts.forEach(([x, y], i) => i ? g.lineTo(x, y) : g.moveTo(x, y)); g.stroke(); g.restore();
    }
    const text = I18N.t("tic.ion", { v: w.mz.toFixed(HR.isHr(s._f, s._f.lv) ? 4 : 1) }), x = a.X(w.rt);
    // the box of the pointer covers the plot: the ion is its last line (no div: those are the rows of the files), else it is written beside the line
    if (!w.line && p.tip && !p.tip.hidden) { p.tip.querySelector(".tic-ion-mz")?.remove(); const b = document.createElement("b"); b.className = "tic-ion-mz"; b.style.display = "block"; b.textContent = text; p.tip.append(b); }
    else label(g, a, x, text);
    const h = w.line && p.ch; if (h) h.setAttribute("aria-valuetext", `${(h.getAttribute("aria-valuetext") || "").split(", m/z")[0]}, ${text}`);
    p._tion = { mz: w.mz, i: w.i, y: t.y[k] }; done(w);
  }
  /** @param {Want} w */
  function done(w) { ms.push(performance.now() - w.t0); if (ms.length > 2000) ms.shift(); }
  /** @param {any} p @param {Want} w @param {Trace} t */
  const show = (p, w, t) => { FRAME.cancel(raf); raf = FRAME.next(() => { if (cur === p && want === w) paint(p, w, t); }); };

  /** @template T @param {Map<string, T>} m @param {string} k @param {T} v @param {number} n */
  const keep = (m, k, v, n) => { m.delete(k); m.set(k, v); if (m.size > n) m.delete(/** @type {string} */ (m.keys().next().value)); };
  /** @param {Want} w */
  const scan = w => `${w.s._f.k}|${w.s._f.file}|${HR.q()}|${w.i}`;
  // first the ion of the scan, then its trace; what is already known needs no request
  function pump() {
    const p = cur, w = want; if (busy || !p || !w) return;
    const f = w.s._f, id = scan(w), mz = IONS.get(id);
    if (mz === undefined) return void ask(w, J(`api/tic_ion?k=${f.k}&rt=${w.s.x[w.i]}&level=1${HR.q()}`).then((/** @type {any} */ j) => keep(IONS, id, j && j.ion ? j.ion.mz : 0, SCANS)));
    if (!mz) { p._tion = { mz: 0, i: w.i, y: 0 }; done(w); last = null; return wipe(p); }
    // the m/z of one ion moves a little from scan to scan: within half the window it is the same ion, and its trace is kept
    const same = last && last.s === w.s && HR.isHr(f, 1) && Math.abs(last.args[0] - mz) < last.args[1] / 2 ? last : null;
    w.mz = mz; w.args = same ? same.args : HR.xicArgs(f, { ion: true, obs: true, mz }, p); w.key = `${f.k}|${f.file}|${w.args.join("|")}`; last = w;
    const t = LRU.get(w.key); if (t) { keep(LRU, w.key, t, KEEP); return show(p, w, t); }
    ask(w, xicBin(`api/xicbin?k=${f.k}&mz=${w.args[0]}&tol=${w.args[1]}&level=1`).then((/** @type {any} */ j) => { if (!j.traces[0]) throw new Error("no trace"); keep(LRU, w.key, j.traces[0], KEEP); }));
  }
  /** one request at a time, then the wish of that moment; a refused one leaves nothing drawn @param {Want} w @param {Promise<any>} r */
  function ask(w, r) { busy = true; r.then(() => { busy = false; pump(); }, () => { busy = false; if (want === w) { if (cur) leave(cur); } else pump(); }); }

  /** the trace of the panel closest to the pointer (`py` null: the highest), only a whole TIC or base peak chromatogram of MS1 scans @param {any} p @param {number} rt @param {number | null} py */
  function pick(p, rt, py) {
    const a = p._a; let best = null, d = Infinity;
    for (const s of a.sr) {
      const f = E.files[s.k]; if (!f || f.gone || !ESP.scans(f) || (p.flv ?? f.lv) !== 1 || !String(s.key).startsWith("c|")) continue;
      const y = a.Y(a.U(s, s.y[nearIdx(s.x, rt)])), q = py == null ? (s.k === p._sk ? -1 : y) : Math.abs(y - py); if (q < d) { d = q; best = s; s._f = f; }
    }
    return best;
  }
  /** @param {any} p @param {number} rt @param {number | null} py @param {boolean} line the cursor line, not the pointer */
  function at(p, rt, py, line) {
    const t0 = performance.now(), a = p._a;
    if (p.type !== "chrom" || (p.kind !== "tic" && p.kind !== "bpc") || !a || !a.sr || a.cas || a.logy || p.norm100 || p.mz0 != null || p.mz1 != null || p.filt) return leave(p);
    if (cur && cur !== p) leave(cur); cur = p;
    const s = pick(p, rt, py); if (!s || !s.x.length) return leave(p);
    want = { s, rt, i: nearIdx(s.x, rt), mz: 0, args: [], key: "", a, line, t0 }; pump();
  }
  /** the pointer passes over the panel @param {any} p @param {number} rt @param {number} py */
  function move(p, rt, py) { keys = false; at(p, rt, py, false); }
  /** the cursor line moved or the panel was drawn again: with the keys or a finger the shade is at the line; with the mouse a shade of the drawing before goes @param {any} p */
  function cursor(p) {
    if (EXPORTING) return;      // a drawing for the paper or an image: the shade of the screen is decided by the next drawing on screen
    const a = p._a, follow = keys || document.documentElement.classList.contains("ptr-touch");
    if (follow && a && p.cur != null && p.cur >= a.x0 && p.cur <= a.x1) at(p, p.cur, null, true); else if (follow || (want && want.a !== a)) leave(p);
  }
  /** @param {any} p */
  function leave(p) { if (cur === p) { cur = null; want = null; } wipe(p); }
  document.addEventListener("keydown", e => { if (!(e.ctrlKey || e.metaKey || e.altKey)) keys = true; if (e.key === "Escape" && cur) leave(cur); }, true);
  /** @type {any} */ (window).TICION = { move, cursor, leave, ms };
})();
