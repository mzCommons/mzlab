// @ts-strict
// Labels of the main peaks of a chromatogram, as in Xcalibur: the time of the apex ("14.26 min"; the ion is in the title and the legend). Which peaks is worked
// out by the Rust engine (QUALITA.labels, qualita.js); this file only asks at rest, caches, places the labels and draws them (grafici.js drawLines).
const T = (/** @type {string} */ k, /** @type {any} */ o = {}) => I18N.t(k, o);
const MAXC = 12, REL = 0.05, SNR = 5, GAP = 4;           // candidates asked of the engine, relative height, S/N, pixels between two labels
/** @type {Map<string, { list: { apex: number, rt: number, height: number, snr: number }[] } | "wait">} */
const cache = new Map();
/** @type {Map<string, Promise<void>>} the labels being worked out, and those a drawing is waiting for (it draws them itself) */
const pending = new Map(), claimed = new Set();

/** Labels are on by default for one visible trace, off in MRM panels (jagged transitions pile up times); a student's choice (p.etpk) wins. @param {any} p @param {number} n visible traces */
const on = (p, n) => (!isAnalog(p.kind) || CANALI.isSignal(p)) && (typeof p.etpk === "boolean" ? p.etpk : !ESP.mrm(p) && n <= 1);

/** @param {any} s */
const keyOf = (p, s) => { let sum = 0; for (let i = 0; i < s.y.length; i++) sum += s.y[i]; return [p.type, p.kind, s.key, s.x.length, +sum.toFixed(1), p.flv, p.mz0, p.mz1, p.prec, p.filt, p.pdaAlign ? DISP.pdaShift(p) : 0].join("|"); };

/** The labels of a trace, or null while the engine is still working (the panel is drawn again when they are ready). @param {any} p @param {any} s */
function labelsOf(p, s) {
  const key = keyOf(p, s), c = cache.get(key);
  if (c && c !== "wait") return c.list;
  if (c === "wait") return null;
  if (cache.size > 200) cache.clear();
  cache.set(key, "wait");
  pending.set(key, (async () => {
    let list = [];
    try {
      const found = (window.QUALITA ? await QUALITA.labels(s.x, s.y, MAXC, REL, SNR, true) : null) || [];
      list = found.map((/** @type {any} */ l) => ({ ...l, rt: s.x[l.apex] }));
    } catch (e) { list = []; }
    cache.set(key, { list }); pending.delete(key);
    if (window.drawSoon && !claimed.has(key)) drawSoon(p);
  })());
  return null;
}

/**
 * Waits up to `ms` for the labels of the visible traces before the first drawing of a panel, so it is drawn once with them instead of again a frame after the
 * engine answers; a slower engine does not hold the drawing (the panel is drawn again when they are ready, as before). @param {any} p @param {any[]} sr @param {number} [ms]
 */
async function ready(p, sr, ms = 12) {
  if (!on(p, sr.length) || p.mode === "cas") return;
  const keys = [];
  for (const s of sr.length > 1 ? [sr[0]] : sr) { if (labelsOf(p, s) === null) { const k = keyOf(p, s); if (pending.has(k)) keys.push(k); } }
  if (!keys.length) return;
  keys.forEach(k => claimed.add(k));
  let timer = 0;
  try { await Promise.race([Promise.all(keys.map(k => pending.get(k))), new Promise(r => { timer = window.setTimeout(r, ms); })]); }
  finally { clearTimeout(timer); keys.forEach(k => claimed.delete(k)); }
}

/** Text of the label (the number alone on the plot, with "min" in the data table) and of its tooltip: the intensity of the apex (the time is the label itself, the m/z or the wavelength is in the title and the legend). @param {any} l @param {any} [s] */
function texts(l, s) {
  const rt = l.rt.toFixed(2);
  return { label: rt, withUnit: `${rt} min`, tip: s && (s.ym || s.ys)[l.apex] != null ? T("etpk.tip.int", { y: fmt((s.ym || s.ys)[l.apex]) }) : "" };
}

/** The highest value (in plotted units) of trace `s` between times r0 and r1, at least `v0` (the apex). @param {any} s @param {(s: any, v: number) => number} U @param {number} r0 @param {number} r1 @param {number} v0 */
function traceMax(s, U, r0, r1, v0) {
  let m = U(s, v0); const n = s.x.length;
  const DC = /** @type {any} */ (window).DECIMA; let i = 0; if (DC && DC.isSorted(s.x)) i = Math.max(0, DC.windowIdx(s.x, r0, r1)[0] - 1);
  for (; i < n && s.x[i] <= r1; i++) if (s.x[i] >= r0 && s.ys[i] != null) m = Math.max(m, U(s, s.ys[i]));
  return m;
}

/**
 * Draws the labels of the main peaks of the visible traces of panel `p` (called by drawLines, inside the export too). They are placed above the apex, never
 * over another label (the area labels of the integrations included) and follow the zoom: the engine's candidates inside the view, tallest first.
 * @param {any} p @param {CanvasRenderingContext2D} g @param {any[]} sr @param {{ X: (v: number) => number, Y: (v: number) => number, U: (s: any, v: number) => number, x0: number, x1: number, W: number }} c
 */
function draw(p, g, sr, c) {
  if (!on(p, sr.length) || !sr.length || p.mode === "cas") return;
  const a = p._a, lbls = a.lbls = a.lbls || [], pw = c.W - M.l - M.r, room = Math.max(1, Math.min(8, Math.floor(pw / 120)));
  g.save(); g.font = fpx(12, ""); g.textAlign = "center"; g.lineJoin = "round"; g.lineWidth = 3;
  const h = 12 * fz() + 4;
  for (const s of sr.length > 1 ? [sr[0]] : sr) {
    const list = labelsOf(p, s); if (!list) continue;
    const seen = list.filter(l => l.rt >= c.x0 && l.rt <= c.x1).sort((u, v) => v.height - u.height).slice(0, room);
    for (const l of seen) {
      const { label, tip } = texts(l, s), w = g.measureText(label).width + 6, ys = s.ys[l.apex];
      if (ys == null) continue;
      const x = Math.max(M.l + w / 2 + 2, Math.min(c.W - M.r - w / 2 - 2, c.X(l.rt)));
      // just over the highest point of the trace under the label's width (a neighbouring flank counts), so it never covers the line and stays by its own peak;
      // if another label is in the way it goes up once, else it is left out (a label far from its peak is worse than none)
      const kx = (c.X(c.x1) - c.X(c.x0)) / (c.x1 - c.x0) || 1, hi = traceMax(s, c.U, l.rt + (x - w / 2 - c.X(l.rt)) / kx, l.rt + (x + w / 2 - c.X(l.rt)) / kx, ys);
      let top = c.Y(hi) - 4 - h, box = null;
      for (let k = 0; k < 2 && !box; k++, top -= h + 2) {
        const b = { x: x - w / 2, y: top, w, h };
        if (top >= M.t && !lbls.some((/** @type {any} */ o) => b.x < o.x + o.w + GAP && o.x < b.x + b.w + GAP && b.y < o.y + o.h && o.y < b.y + b.h)) box = b;
      }
      if (!box) continue;
      // no background: the trace stays visible; only a thin halo of the plot colour keeps the text readable (the dashed cursor leaves a gap)
      g.strokeStyle = ecss("--panel"); g.strokeText(label, x, box.y + h - 4); g.fillStyle = ecss("--ink"); g.fillText(label, x, box.y + h - 4);
      lbls.push({ ...box, tip, text: label, etpk: true, rt: l.rt, ax: c.X(l.rt), ay: c.Y(c.U(s, ys)) });
    }
  }
  g.restore();
}

/**
 * The peak label of a chromatogram that a pointer at (px, py) means: the label box plus TOL px around it, and the strip over the peak from the label down to its apex.
 * Its `rt` is the apex time of the label (the same number that is written), so a click or a right click a little to the side still speaks of that peak. @param {any} p @param {number} px @param {number} py
 */
function hit(p, px, py) {
  const a = p._a, TOL = 8; if (!a || !a.lbls || p.type === "spec" || p.type === "map") return null;
  return a.lbls.find((/** @type {any} */ l) => l.etpk && l.rt != null && (
    (px >= l.x - TOL && px <= l.x + l.w + TOL && py >= l.y - TOL && py <= l.y + l.h + TOL) || (Math.abs(px - l.ax) <= TOL && py >= l.y && py <= l.ay + TOL))) || null;
}

/** @type {Map<string, { apex: number, height: number }[] | "wait">} */
const uvCache = new Map();

/** The maxima of a UV spectrum (indices into nm), or null while the engine works (the panel is drawn again when ready). @param {any} p @param {number[]} nm @param {number[]} y */
function uvMaxima(p, nm, y) {
  let sum = 0; for (let i = 0; i < y.length; i++) sum += y[i];
  const key = [nm.length, nm[0], nm[nm.length - 1], +sum.toFixed(3)].join("|"), c = uvCache.get(key);
  if (c && c !== "wait") return c;
  if (c === "wait") return null;
  if (uvCache.size > 50) uvCache.clear();
  uvCache.set(key, "wait");
  (async () => {
    let list = [];
    try { list = (window.QUALITA ? await QUALITA.labels(nm, y, MAXC, REL, SNR) : null) || []; } catch (e) { list = []; }
    uvCache.set(key, list);
    if (window.drawSoon) drawSoon(p);
  })();
  return null;
}

/**
 * Labels the absorbance maxima of the UV spectrum panel `p` with their wavelength ("260 nm"), tallest first, never over each other; they follow the zoom and
 * are drawn into the exports too. `p._a.lbls` keeps the boxes (text, etpk) like the chromatogram labels.
 * @param {any} p @param {CanvasRenderingContext2D} g @param {{ nm: number[], y: number[], X: (v: number) => number, Y: (v: number) => number, x0: number, x1: number, W: number }} c
 */
function drawUv(p, g, c) {
  if (!on(p, 1) || !p._a) return;
  const list = uvMaxima(p, c.nm, c.y); if (!list) return;
  const lbls = p._a.lbls = p._a.lbls || [], room = Math.max(1, Math.min(8, Math.floor((c.W - M.l - M.r) / 70))), h = 12 * fz() + 4;
  g.save(); g.font = fpx(12, "bold "); g.textAlign = "center"; g.lineJoin = "round"; g.lineWidth = 3;
  for (const l of list.filter(o => c.nm[o.apex] >= c.x0 && c.nm[o.apex] <= c.x1).sort((u, v) => v.height - u.height).slice(0, room)) {
    const label = T("etpk.nm", { v: String(Math.round(c.nm[l.apex])) }), w = g.measureText(label).width + 6;
    const x = Math.max(M.l + w / 2 + 2, Math.min(c.W - M.r - w / 2 - 2, c.X(c.nm[l.apex])));
    const b = { x: x - w / 2, y: Math.max(M.t + 2, c.Y(c.y[l.apex]) - 5 - h), w, h };
    if (lbls.some((/** @type {any} */ o) => b.x < o.x + o.w + GAP && o.x < b.x + b.w + GAP && b.y < o.y + o.h && o.y < b.y + b.h)) continue;
    g.strokeStyle = ecss("--panel"); g.strokeText(label, x, b.y + h - 4); g.fillStyle = ecss("--ink"); g.fillText(label, x, b.y + h - 4);
    lbls.push({ ...b, text: label, etpk: true });
  }
  g.restore();
}

/** @param {any} p */
const toggle = p => { COMMANDS.run("spec.display", p, () => { p.etpk = !on(p, p._a && p._a.sr ? p._a.sr.length : 1); }); drawSoon(p); uiSave(); };

/** The labels of trace `s` shown now (none when off, not ready or not the labelled trace): [{ rt, apex, text }] for the data table. @param {any} p @param {any} s */
function rows(p, s) {
  const a = p._a; if (!a || !a.sr || !on(p, a.sr.length) || (a.sr.length > 1 && a.sr[0] !== s)) return [];
  return (labelsOf(p, s) || []).filter(l => l.rt >= a.x0 && l.rt <= a.x1).map(l => ({ rt: l.rt, apex: l.apex, text: texts(l, s).withUnit }));
}

if (typeof AZIONI !== "undefined") {
  AZIONI.register({ id: "chrom.etpk", group: "view", scope: "panel", views: ["chrom", "xic", "mrm", "spec"], visible: (/** @type {any} */ c) => c.view !== "spec" ? !isAnalog(c.p.kind) || CANALI.isSignal(c.p) : !!c.p.uv, checked: (/** @type {any} */ c) => on(c.p, c.p._a && c.p._a.sr ? c.p._a.sr.length : 1),
    name: () => T("ctx.chrom.etpk"), aria: () => T("ctx.chrom.etpk.aria"), run: (/** @type {any} */ c) => toggle(c.p) });
}
window.ETPK = { on, draw, drawUv, labelsOf, ready, rows, toggle, hit };
