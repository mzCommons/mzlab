// @ts-check
// @ts-strict
// Peak measures from the Rust engine (crates/mzlab-core/src/peakq.rs): quality of an integrated peak and the two methods of finding peaks.
// Loaded as a module after the classic scripts; picchi.js uses window.QUALITA. Every call resolves to null when the .wasm is not there
// (the local development server does not build it) or the worker dies: the page then shows an empty cell, never an error. In the app the
// operations go to the native engine instead (peaks-kernel.js).
import { compileOnce } from "./rust-supervisor.js";
const URL_WORKER = new URL("peaks-worker.js", import.meta.url);
// The engine compiled once for the page (shared with the engine worker's supervisor): the worker instantiates it instead of fetching and compiling the .wasm again.
const compile = compileOnce(new URL("wasm/mzlab_wasm_bg.wasm", import.meta.url));
let setup = null;
let worker = null, dead = false, seq = 0;
const pending = new Map();

function start() {
  if (worker || dead) return;
  try {
    worker = new Worker(URL_WORKER, { type: "module" });
  } catch (_) { dead = true; return; }
  const w = worker;
  // an error does not end a worker by itself: it is stopped, and every request that waits for it is answered
  const fail = () => { dead = true; worker = null; w.terminate(); for (const p of pending.values()) p(null); pending.clear(); };
  setup = compile().then(module => { w.postMessage({ op: "module", module }); }).catch(fail);
  worker.onmessage = ev => { const p = pending.get(ev.data.id); if (p) { pending.delete(ev.data.id); p(ev.data.error ? null : ev.data.v); } };
  worker.onerror = fail;
}

// The app has no engine .wasm: the same operations go to the native engine (peaks-kernel.js, rpc op "peaks"), loaded only there.
const app = window.MZLAB_DESKTOP ? import("./peaks-kernel.js").then(m => ({ run: m.runPeaks, K: m.appKernels() })) : null;

function call(msg) {
  if (app) return app.then(a => a.run(a.K, msg)).catch(() => null);
  start();
  return new Promise(res => {
    if (!worker) return res(null);
    const id = ++seq;
    pending.set(id, res);
    // The module message goes first; the operations queue behind it.
    const w = worker;
    setup.then(() => w.postMessage({ ...msg, id }));
  });
}

const f64 = a => new Float64Array(a);
// A drawing measures all its peaks in one go, hundreds of them on the same trace: one copy of each axis serves the whole burst. It is dropped when the burst ends,
// because a trace can change in place later.
let burst = null;
const shared = a => {
  if (!burst) { burst = new Map(); queueMicrotask(() => { burst = null; }); }
  let v = burst.get(a); if (!v) burst.set(a, v = f64(a));
  return v;
};
/** Engine mode of a panel's background setting (0 none, 1 auto, 2 mean, 3 median, 4 line, 5 polynomial, 6 arPLS), as `trace_fondo_spec::from_slice` reads it. */
const modeOf = fo => (!fo ? 0 : fo.mode === "auto" ? 1 : fo.mode === "poly" ? 5 : fo.mode === "arpls" ? 6 : fo.mode === "tract" && fo.ib ? (fo.ib.mode === "line" && fo.ib.b ? 4 : fo.ib.mode === "median" ? 3 : 2) : 0);

window.QUALITA = {
  /** [gaussian similarity, asymmetry at 10 % (null if not measurable), noise score] of the peak between the indices lo and hi of the trace (x in minutes), or null. */
  async quality(x, y, lo, hi) {
    const v = await call({ op: "quality", rt: f64(x), y: f64(y), lo, hi });
    return v ? { gaussian: v[0], asymmetry: Number.isNaN(v[1]) ? null : v[1], noise: v[2] } : null;
  },
  /** Peaks of the trace: mode 0 = CWT, 1 = prominence + local minimum. Each: { apex, lo, hi, area, height, snr, n, gaussian, asymmetry, noise } (indices into the trace), or null. */
  detect(x, y, mode) { return call({ op: "detect", rt: f64(x), y: f64(y), mode }); },
  /** Every peak with its apex between the times x0 and x1, by RT, as { lo, hi (indices into the trace), b0, b1 (baseline at lo and hi), area }: the one-click integration of HR traces.
   * o = { smooth (points, odd), snr } (the dialog; the other numbers are the engine defaults); null without the engine. */
  autoIntegrate(x, y, x0, x1, o) { return call({ op: "auto", rt: f64(x), y: f64(y), x0, x1, ...o }); },
  /** Limits [t0, t1] (min) of the low-resolution peak at time `at` (the click), with the dialog settings `pk` (PK of picchi.js; the other detector numbers are the engine defaults);
   * [] below the S/N threshold, null without the engine. */
  edges(x, y, at, mrm, pk) {
    const params = [pk.win, pk.edgeFrac, pk.snMin, pk.multi, pk.tail];
    return call({ op: "edges", rt: f64(x), y: f64(y), at, mrm: !!mrm, params: f64(params) });
  },
  /** One click (peakq_click.rs = `peak edges --set click=1`; with hr = [x0, x1] every peak there, peakq_auto_click.rs = `peak auto --set click=1`): its JSON text;
   * pk = PK of picchi.js, force = keep a refused window; null without the engine. */
  click(x, y, at, mrm, pk, force, hr) {
    const params = hr ? [pk.hrSmooth, pk.hrSn] : [pk.win, pk.edgeFrac, pk.snMin, pk.multi, pk.tail];
    return call({ op: hr ? "hrclick" : "click", rt: f64(x), y: f64(y), at, mrm: !!mrm, hr, params: f64(params), guard: f64([pk.minPts, pk.minSn, 0.25, force ? 1 : 0]) });
  },
  /** Every low-resolution peak with its apex between x0 and x1 (min) by the engine (peakq_lrauto.rs): detection on a smoothed copy, valleys by depth, areas on the raw
   * trace. pk = INTTUTTI.engineParams (gates: slots 7-9, only when on). The JSON text of `mzlab-cli peak auto-lr`; "E" + a refusal; null without the engine. */
  lrAuto(x, y, x0, x1, pk) {
    const g = pk.gates, params = [pk.lrHalf, pk.lrValley, pk.lrSn, NaN, NaN, pk.lrSplit, ...(g ? [NaN, g.min_half, g.max_fwhm, g.max_asym] : [])];
    return call({ op: "lrauto", rt: f64(x), y: f64(y), x0, x1, params: f64(params) });
  },
  /** The noise of an ion-counting trace with a floor of one ion and the S/N of the peak in [a, b] (min; null: noise only), by the engine (ionstat.rs): the JSON text
   * noise-floor/1, the bytes of `mzlab-cli peak noise`; "E" + { key } when no background point is left; null without the engine. oneIon: null = auto, 0 = off, cps. */
  noiseFloor(x, y, a, b, oneIon) {
    const n = v => (v == null ? NaN : v);
    return call({ op: "noise", rt: f64(x), y: f64(y), ask: f64([NaN, NaN, n(a), n(b)]), params: f64([n(oneIon)]) });
  },
  /** The peaks of a small XIC that a real elution supports (candidates.rs): the parsed trace-candidates/1, the bytes of `mzlab-cli peak candidates`
   * ({ state, noise, params, candidates: [{ apex, from, to, i: [apex, lo, hi], base, height, sn, scans, points }], refused: [{ apex, reason }] }); null without the engine.
   * minSn, minPts: the click guard of the page (PK). */
  async candidates(x, y, minSn, minPts) {
    const v = await call({ op: "candidates", rt: f64(x), y: f64(y), params: f64([minSn ?? NaN, minPts ?? NaN]) });
    try { return typeof v === "string" && v ? JSON.parse(v) : null; } catch (_) { return null; }
  },
  /** Area of the peak between the times a and b (min) from zero (mode 1) or from the line `line` = [t0, y0, t1, y1] (mode 2), by the engine (baseline.rs):
   * the JSON text { baseline, area (signed, counts x s), below (the part under the line), height, rt }, the bytes of `mzlab-cli peak area`; null without the engine. */
  peakArea(x, y, a, b, mode, line) { return call({ op: "area", rt: shared(x), y: shared(y), a, b, mode, line: f64(line || []) }); },
  /** The sample (x, y) against procedural blanks over the same bounds a..b (min) and baseline (mode 1 zero, 2 line, 3 edges as in peakArea; 3 with a line = the sample from it), by the engine (blank_ratio.rs):
   * `blanks` = [{ name, x, y }]; the JSON text { schema: "blank-ratio/1", sample, blanks: [{ name, area, ratio | reason }] }, the bytes of `mzlab-cli peak area --blank`;
   * null without the engine or for traces that do not add up. No subtraction: the traces and their integration stay as they are. */
  blankRatio(name, x, y, a, b, mode, line, blanks) {
    const cat = k => { const o = []; for (const t of blanks) o.push(...t[k]); return o; };
    return call({ op: "blankratio", rt: f64(x), y: f64(y), ask: f64([a, b, mode, ...(line || [])]), brt: f64(cat("x")), by: f64(cat("y")), lens: f64(blanks.map(t => t.x.length)), names: [name, ...blanks.map(t => t.name)].join("\u001f") });
  },
  /** Where the end `cur` of a window (other end `other`) goes, by the engine (intwin.rs): onto a point of the trace, before/after the other end, between the neighbours'
   * borders lo/hi (null: none); `at` = the pointer (null: move `step` points). The JSON text { t, i }, the bytes of `mzlab-cli peak window`; null without the engine or no free point. */
  windowEnd(x, cur, other, at, step, lo, hi) { const n = v => (v == null ? NaN : v); return call({ op: "wend", rt: f64(x), cur, other, at: n(at), step: step | 0, lo: n(lo), hi: n(hi) }); },
  /** The peaks worth a label (at most maxN, height >= rel of the tallest, S/N >= snr), by RT: [{ apex, rt, height, snr }] (apex = index into the trace), or null. */
  labels(x, y, maxN, rel, snr, ends) { return call({ op: "labels", rt: f64(x), y: f64(y), maxN, rel, snr, ends: !!ends }); },
  /** The tallest point of a spectrum { x, y } (m/z or nm; refine = parabola through the apex), null when none or without the engine. */
  mainPeak(x, y, refine) { return call({ op: "mainpeak", x: f64(x), y: f64(y), refine: !!refine }); },
  /** The steadiest flat window of a trace: { i0, i1 (exclusive), level (median) } as indices into y, or null (too short, or without the engine). */
  async flatWindow(y) {
    const v = await call({ op: "flat", y: f64(y) });
    return v ? { i0: v[0], i1: v[1], level: v[2] } : null;
  },
  /** True when `fo` asks for a correction, so a caller without one skips the await (a redraw stays synchronous up to its first real wait). */
  fondoOn: fo => modeOf(fo) > 0,
  /** The background correction of a trace by the engine (crates/mzlab-core/src/trace_fondo.rs): `fo` = p.fondo ({ mode: "auto" | "tract", w, zd, ib }).
   * { y (corrected, never clipped), ibl: { lvl, lvl2? } of a stretch | null, bl: { min, max } of the automatic baseline | null, ze: end of the initial zone | null }, or null when no background applies or without the engine. */
  async fondo(x, y, fo) {
    const ib = fo && fo.ib, n = v => (v == null ? NaN : v), a = ib ? ib.a : [0, 0], b = ib && ib.b ? ib.b : [0, 0], mode = modeOf(fo);
    if (!mode) return null;
    const params = mode === 5 ? [5, fo.order || 3, n(fo.below ?? 10), fo.tol || 0.001] : mode === 6 ? [6, n(fo.lam), n(fo.ratio)] : [mode, fo.w || 1, n(fo.zd), a[0], a[1], b[0], b[1]];   // poly: order, percent of points below the curve, tolerance; arpls: stiffness, stop
    const v = await call({ op: "fondo", x: f64(x), y: f64(y), params: f64(params) });
    return v ? { y: v.y, ibl: v.h[0] ? { lvl: v.h[1], ...(Number.isNaN(v.h[2]) ? {} : { lvl2: v.h[2] }) } : null, bl: v.h[3] ? { min: v.h[4], max: v.h[5] } : null, ze: Number.isNaN(v.h[6]) ? null : v.h[6] } : null;
  },
  /** End (min from the first scan) of the solvent front of a trace by the engine, or null (no clear front, or without the engine). */
  async fondoFront(x, y) { const v = await call({ op: "front", x: f64(x), y: f64(y) }); return typeof v === "number" && !Number.isNaN(v) ? v : null; },
  /** True when the engine can answer. */
  async available() { return (await call({ op: "quality", rt: f64([0, 1, 2]), y: f64([0, 1, 0]), lo: 0, hi: 2 })) !== null; },
};
