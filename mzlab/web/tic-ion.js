// @ts-strict
"use strict";
// Ion under the TIC: passing over a TIC or base peak chromatogram shades, on the same scale, the XIC of the base peak of the scan under the pointer, so the
// chemist sees what makes that peak and where else the ion is. The shade is refused when the ion does not rise there (a background ion): the label says so.
// PROTOTYPE, not for main yet: the test of the rise (`rises`) is in JavaScript and must move to Rust, with its CLI command, before a pull request.
// Transient like the hover line: an overlay canvas, no state, no redraw of the chromatogram. One request in flight, the last wish wins, 64 traces kept.
// Classic helpers used by name: xicBin, getBpcMz, nearIdx, E, M, HR, FRAME, I18N, ecss, fpx.
(() => {
  /** @typedef {{ rt: ArrayLike<number>, y: ArrayLike<number> }} Trace */
  /** @typedef {{ s: any, rt: number, mz: number, args: number[], key: string, a: any, t0: number }} Want */
  const KEEP = 64, WIN = [.05, .1, .2, .4];
  /** @type {Map<string, Trace>} least recently used last */ const LRU = new Map();
  /** @type {WeakMap<any, HTMLCanvasElement>} */ const CV = new WeakMap();
  /** @type {any} */ let cur = null; /** @type {Want | null} */ let want = null; let busy = false, raf = 0;
  /** ms from the move of the pointer to the shade, newest last (read by the timing test) @type {number[]} */ const ms = [];

  /** @param {number[]} v */
  const med = v => { if (!v.length) return 0; const s = v.slice().sort((a, b) => a - b), h = s.length >> 1; return s.length & 1 ? s[h] : (s[h - 1] + s[h]) / 2; };
  /** @param {number[]} v */
  const mad = v => { const m = med(v); return 1.4826 * med(v.map(x => Math.abs(x - m))); };
  /** @param {ArrayLike<number>} y @param {number} a @param {number} b */
  const cut = (y, a, b) => { const o = []; for (let i = Math.max(0, a); i < Math.min(y.length, b); i++) o.push(y[i]); return o; };
  /**
   * True when the ion rises at scan `k` in one of four windows (min): the median of three scans is above the higher of the two sides by half of itself, by five
   * times the noise of the sides and by half the scan noise of the TIC.
   * @param {ArrayLike<number>} y the XIC @param {ArrayLike<number>} tic @param {number} k @param {number} dt min between two scans
   */
  function rises(y, tic, k, dt) {
    const top = med(cut(y, k - 1, k + 2));
    return WIN.some(w => {
      const half = Math.max(4, Math.floor(1.5 * w / dt + .5)), q = Math.max(3, Math.floor(.75 * w / dt + .5)), L = cut(y, k - half, k - q), R = cut(y, k + q + 1, k + half + 1);
      const rise = top - Math.max(med(L), med(R)), t = cut(tic, k - 2 * half, k + 2 * half + 1);
      return rise > 0 && rise >= .5 * top && rise >= 5 * mad(L.concat(R)) && rise >= .5 * mad(t.slice(1).map((v, i) => v - t[i])) / Math.SQRT2;
    });
  }
  /** @param {ArrayLike<number>} x */
  const step = x => { const d = []; for (let i = 1; i < x.length; i++) d.push(x[i] - x[i - 1]); return med(d); };

  /** the overlay of a panel, over its canvas @param {any} p */
  function overlay(p) {
    let c = CV.get(p); const b = p.cv;
    if (!c || !c.isConnected) { c = document.createElement("canvas"); c.className = "tic-ion"; c.setAttribute("aria-hidden", "true"); b.after(c); CV.set(p, c); }
    const w = b.offsetWidth, h = b.offsetHeight, r = window.devicePixelRatio || 1;
    if (c.width !== Math.round(w * r) || c.height !== Math.round(h * r)) { c.width = Math.round(w * r); c.height = Math.round(h * r); }
    c.style.cssText = `position:absolute;pointer-events:none;z-index:1;left:${b.offsetLeft}px;top:${b.offsetTop}px;width:${w}px;height:${h}px`;
    const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")); g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, h);
    return g;
  }
  /** @param {any} p */
  function wipe(p) { const c = CV.get(p); if (c) c.remove(); CV.delete(p); }

  /** @param {any} p @param {Want} w @param {Trace} t */
  function paint(p, w, t) {
    const a = p._a, s = w.s; if (!a || a !== w.a) return wipe(p);
    const g = overlay(p), k = nearIdx(t.rt, w.rt), up = rises(t.y, s.y, nearIdx(s.x, w.rt), s._dt || (s._dt = step(s.x)));
    if (up) {
      // one vertex pair for each pixel column (lowest and highest point): a long run costs as much as a short one
      const pts = []; let c = NaN, lo = 0, hi = 0;
      for (let i = Math.max(0, nearIdx(t.rt, a.x0) - 1); i < t.rt.length && t.rt[i] <= a.x1; i++) {
        const x = Math.round(a.X(t.rt[i])), y = a.Y(a.U(s, t.y[i]));
        if (x !== c) { if (c === c) pts.push([c, lo], [c, hi]); c = x; lo = hi = y; } else { lo = Math.max(lo, y); hi = Math.min(hi, y); }
      }
      if (c === c) pts.push([c, lo], [c, hi]);
      const base = a.Y(a.U(s, 0));
      if (pts.length) {
        g.save(); g.beginPath(); g.rect(M.l, M.t, a.W - M.l - M.r, a.H - M.t - M.b); g.clip();
        g.beginPath(); g.moveTo(pts[0][0], base); for (const [x, y] of pts) g.lineTo(x, y); g.lineTo(pts[pts.length - 1][0], base); g.closePath();
        g.fillStyle = g.strokeStyle = ecss("--accent"); g.globalAlpha = .3; g.fill(); g.globalAlpha = .9; g.lineWidth = 1;
        g.beginPath(); pts.forEach(([x, y], i) => i ? g.lineTo(x, y) : g.moveTo(x, y)); g.stroke(); g.restore();
      }
    }
    const ion = HR.isHr(w.s._f, w.s._f.lv) ? w.mz.toFixed(4) : w.mz.toFixed(1), text = I18N.t(up ? "tic.ion" : "tic.ion.flat", { v: ion }), x = a.X(w.rt);
    g.font = fpx(12, up ? "bold " : ""); const right = x + 8 + g.measureText(text).width > a.W - M.r;
    g.textAlign = right ? "right" : "left"; g.lineWidth = 4; g.lineJoin = "round"; g.strokeStyle = ecss("--panel"); g.fillStyle = ecss(up ? "--ink" : "--muted");
    const tx = right ? x - 8 : x + 8, ty = M.t + 34;      // under the tag of the time (guida.js)
    g.strokeText(text, tx, ty); g.fillText(text, tx, ty);
    p._tion = { mz: w.mz, up, y: t.y[k] }; ms.push(performance.now() - w.t0); if (ms.length > 2000) ms.shift();
  }
  /** @param {any} p @param {Want} w @param {Trace} t */
  const show = (p, w, t) => { FRAME.cancel(raf); raf = FRAME.next(() => { if (cur === p && want === w) paint(p, w, t); }); };

  function pump() {
    const p = cur, w = want; if (busy || !p || !w) return;
    const hit = LRU.get(w.key); if (hit) { LRU.delete(w.key); LRU.set(w.key, hit); show(p, w, hit); return; }
    busy = true; const f = w.s._f;
    xicBin(`api/xicbin?k=${f.k}&mz=${w.args[0]}&tol=${w.args[1]}&level=${f.lv}`).then(j => {
      busy = false; const t = j.traces[0]; if (!t) return;
      LRU.set(w.key, t); while (LRU.size > KEEP) LRU.delete(/** @type {string} */ (LRU.keys().next().value));
      if (cur === p && want === w) show(p, w, t); else pump();
    }, () => { busy = false; if (want === w) leave(p); });
  }

  /** the trace of the panel closest to the pointer, only a whole TIC or base peak chromatogram of an MS1 file @param {any} p @param {number} rt @param {number} py */
  function pick(p, rt, py) {
    const a = p._a; let best = null, d = Infinity;
    for (const s of a.sr) {
      const f = E.files[s.k]; if (!f || f.gone || f.kind === "mrm" || f.kind === "ms2" || (p.flv ?? f.lv) !== 1 || !String(s.key).startsWith("c|")) continue;
      const q = Math.abs(a.Y(a.U(s, s.y[nearIdx(s.x, rt)])) - py); if (q < d) { d = q; best = s; s._f = f; }
    }
    return best;
  }
  /** @param {any} p @param {number} rt @param {number} py */
  async function move(p, rt, py) {
    const t0 = performance.now(), a = p._a;
    if (p.type !== "chrom" || (p.kind !== "tic" && p.kind !== "bpc") || !a || a.cas || a.logy || p.norm100 || p.mz0 != null || p.mz1 != null || p.filt) return leave(p);
    if (cur && cur !== p) leave(cur); cur = p;
    const s = pick(p, rt, py); if (!s) return leave(p);
    const b = s._bp || (s._bp = await getBpcMz(s._f.k, "bpc", 1, null, null, null, undefined, p.ptol)); if (cur !== p || p._a !== a || !Array.isArray(b.mz)) return;
    const mz = b.mz[nearIdx(b.rt, rt)]; if (!(mz > 0)) return leave(p);
    // the m/z of one ion moves a little from scan to scan: within half the window it is the same ion, and its trace is kept
    const same = want && want.s === s && HR.isHr(s._f, 1) && Math.abs(want.args[0] - mz) < want.args[1] / 2 ? want : null;
    const args = same ? same.args : HR.xicArgs(s._f, { ion: true, obs: true, mz }, p), key = `${s._f.k}|${s._f.file}|${args.join("|")}`;
    want = { s, rt, mz, args, key, a, t0 }; pump();
  }
  /** @param {any} p */
  function leave(p) { if (cur === p) { cur = null; want = null; } wipe(p); }
  /** @type {any} */ (window).TICION = { move, leave, rises, ms };
})();
