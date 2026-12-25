// @ts-check
// @ts-strict
// The operations of qualita.js (window.QUALITA) on a kernel object K: the site passes the exports of the engine .wasm (peaks-worker.js), the app
// passes `appKernels()`, which asks the native engine through rpc op "peaks" (crates/mzlab-desktop/src/rpc_peaks.rs). One switch, so the page gets
// the same shapes from both. The app carries no engine .wasm (APP-ENGINE-WASM-GAP).

const FIELDS = 10;                                      // PEAK_FIELDS of mzlab-core page_kernels
// The kernels that fill an `out` buffer (their last argument); the others answer a number or a JSON text.
const OUT = new Set(["detect_peaks", "auto_integrate", "lr_edges", "peak_quality", "label_peaks", "flat_window", "trace_fondo"]);
const TEXT = new Set(["peak_area", "blank_ratio", "window_end", "lr_auto_integrate", "noise_floor", "trace_candidates", "lr_click", "hr_click"]);

/** A number as JSON can carry it: NaN, the infinities and -0 travel as text, so the native kernel gets the same bits as the .wasm one. */
const wire = v => (typeof v !== "number" ? v : Number.isNaN(v) ? "NaN" : v === Infinity ? "Infinity" : v === -Infinity ? "-Infinity" : Object.is(v, -0) ? "-0" : v);

/** Kernels of the app: each sends its name and arguments to the native engine; an `out` buffer is filled from the answer [return value, out...]. */
export function appKernels() {
  const url = (/Windows/.test(navigator.userAgent) ? "http://mzlab.localhost/" : "mzlab://localhost/") + "rpc";
  /** @param {string} name */
  const kernel = name => async (/** @type {any[]} */ ...args) => {
    const out = OUT.has(name) ? args.pop() : null;
    const a = args.map(v => (v instanceof Float64Array || Array.isArray(v) ? Array.from(v, wire) : wire(v)));
    const r = await fetch(url, { method: "POST", body: JSON.stringify({ op: "peaks", fn: name, a, out: out ? out.length : 0 }) });
    if (!r.ok) throw new Error(await r.text());
    if (TEXT.has(name)) return r.text();
    const v = new Float64Array(await r.arrayBuffer());
    if (out) out.set(v.subarray(1, 1 + out.length));
    return v[0];
  };
  return Object.fromEntries([...OUT, ...TEXT, "fondo_front"].map(n => [n, kernel(n)]));
}

/** One operation message of qualita.js on the kernels K (sync .wasm exports or async app kernels): its value for the page. */
export async function runPeaks(K, m) {
  if (m.op === "quality") {
    const out = new Float64Array(3);
    return (await K.peak_quality(m.rt, m.y, m.lo, m.hi, out)) ? Array.from(out) : null;
  } else if (m.op === "detect") {
    const out = new Float64Array(FIELDS * 64);
    const n = await K.detect_peaks(m.rt, m.y, m.mode, out);
    const peaks = [];
    for (let i = 0; i < n; i++) {
      const r = out.subarray(i * FIELDS, (i + 1) * FIELDS);
      peaks.push({ apex: r[0], lo: r[1], hi: r[2], area: r[3], height: r[4], snr: r[5], n: r[6], gaussian: r[7], asymmetry: Number.isNaN(r[8]) ? null : r[8], noise: r[9] });
    }
    return peaks;
  } else if (m.op === "auto") {
    const out = new Float64Array(5 * 256);
    const n = await K.auto_integrate(m.rt, m.y, m.x0, m.x1, m.smooth, m.snr, m.areaUnit ?? 0, out);
    return Array.from({ length: n }, (_, i) => ({ lo: out[5 * i], hi: out[5 * i + 1], b0: out[5 * i + 2], b1: out[5 * i + 3], area: out[5 * i + 4] }));
  } else if (m.op === "edges") {
    const out = new Float64Array(2);
    return (await K.lr_edges(m.rt, m.y, m.at, !!m.mrm, m.params, out)) ? [out[0], out[1]] : [];
  } else if (m.op === "click") {
    return (await K.lr_click(m.rt, m.y, m.at, !!m.mrm, m.params, m.guard)) || null;
  } else if (m.op === "hrclick") {
    return (await K.hr_click(m.rt, m.y, m.hr[0], m.hr[1], m.params, m.guard)) || null;
  } else if (m.op === "lrauto") {
    return K.lr_auto_integrate(m.rt, m.y, m.x0, m.x1, m.params);
  } else if (m.op === "noise") {
    return K.noise_floor(m.rt, m.y, m.ask, m.params);
  } else if (m.op === "candidates") {
    return K.trace_candidates(m.rt, m.y, m.params);
  } else if (m.op === "area") {
    return (await K.peak_area(m.rt, m.y, m.a, m.b, m.mode, m.line)) || null;
  } else if (m.op === "blankratio") {
    return (await K.blank_ratio(m.rt, m.y, m.ask, m.brt, m.by, m.lens, m.names)) || null;
  } else if (m.op === "wend") {
    return (await K.window_end(m.rt, m.cur, m.other, m.at, m.step, m.lo, m.hi)) || null;
  } else if (m.op === "labels") {
    const out = new Float64Array(4 * 64);
    const n = await K.label_peaks(m.rt, m.y, m.maxN, m.rel, m.snr, !!m.ends, out);
    return Array.from({ length: n }, (_, i) => ({ apex: out[i * 4], rt: out[i * 4 + 1], height: out[i * 4 + 2], snr: out[i * 4 + 3] }));
  } else if (m.op === "flat") {
    const out = new Float64Array(3);
    return (await K.flat_window(m.y, m.frac || 0, m.minPts || 0, out)) ? Array.from(out) : null;
  } else if (m.op === "fondo") {
    const out = new Float64Array(8 + m.y.length), ok = await K.trace_fondo(m.x, m.y, m.params, out);
    return ok ? { h: Array.from(out.subarray(0, 8)), y: Array.from(out.subarray(8)) } : null;
  } else if (m.op === "front") {
    return K.fondo_front(m.x, m.y);
  }
  throw new Error("unknown operation");
}
