// @ts-strict
// A band of the ion mobility box (ims-map.js): chosen by a drag along the mobility axis of the map or by its two fields. A second plot under the map, or
// beside it in a low panel, shows what the band holds (`api/mobility` with `of`, crates/mzlab-core/src/mobility_band.rs): the spectrum, or the chromatogram
// of the ion chosen. Two ions of one m/z with two mobilities are read apart. Interface only: every number comes from the engine.
import { AXIS, COLOR, PPM, axes, box, enc, plot, ticks, view } from "./ims-map.js";
const T = (/** @type {string} */ k, /** @type {any} */ o = {}) => I18N.t(k, o);
/** pixels of a drag before it is one, and the minutes read on each side of the window for a chromatogram (the whole run would read every frame) */
const DRAG = 5, AROUND = 0.5;
const field = (/** @type {Bag} */ s, /** @type {string} */ f) => /** @type {HTMLInputElement} */ (s.pop.querySelector(`[data-f="${f}"]`));
const digits = (/** @type {Bag} */ j) => j.unit === "k0" ? 4 : 2;

/** Mobility at a height of the map: the rows are the steps of the ramp, not evenly spaced. @param {Bag} j the map @param {ReturnType<typeof box>} B @param {number} y */
function mobAt(j, B, y) {
  const m = j.mob, r = Math.min(m.length - 1, Math.max(0, (B.y + B.h - y) / B.h * j.nmob - 0.5)), a = Math.floor(r);
  return a + 1 < m.length ? m[a] + (r - a) * (m[a + 1] - m[a]) : m[a];
}

/** The two fields as a band, null when both are empty. @param {Bag} s @returns {[number, number] | null} */
export function read(s) {
  const j = s.map; if (!j) return null;
  const v = ["lo", "hi"].map(f => CAMPI.num(field(s, f).value)), ok = v.map(x => x != null && isFinite(x) && x >= 0);
  if (!ok[0] && !ok[1]) return null;
  const a = ok[0] ? Number(v[0]) : j.mob[0], b = ok[1] ? Number(v[1]) : j.mob[j.mob.length - 1];
  return [Math.min(a, b), Math.max(a, b)];
}

/** Drag on the map: `done` runs at its end, when the fields hold the band; `live` draws while it moves. @param {Bag} p @param {() => void} live @param {() => void} done */
export function gesture(p, live, done) {
  const s = p._ims, cv = /** @type {HTMLCanvasElement} */ (s.cv);
  /** @type {{ y: number, id: number, on: boolean } | null} */ let from = null;
  const put = (/** @type {number[]} */ v) => ["lo", "hi"].forEach((f, i) => { field(s, f).value = v[i].toFixed(digits(s.map)); });
  cv.addEventListener("pointerdown", e => { if (s.map?.mob.length && e.button === 0) { s.dragged = false; from = { y: e.offsetY, id: e.pointerId, on: false }; } });
  cv.addEventListener("pointermove", e => {
    if (!from || e.pointerId !== from.id || (!from.on && Math.abs(e.offsetY - from.y) < DRAG)) return;
    if (!from.on) { from.on = s.dragged = true; try { cv.setPointerCapture(e.pointerId); } catch (_) { /* the pointer is already gone */ } }
    const B = box(cv), v = [from.y, e.offsetY].map(y => mobAt(s.map, B, y));
    put([Math.min(...v), Math.max(...v)]); s.band = read(s); live();
  });
  const end = (/** @type {PointerEvent} */ e) => { if (from && e.pointerId === from.id) { const on = from.on; from = null; if (on) done(); } };
  cv.addEventListener("pointerup", end); cv.addEventListener("pointercancel", end);
}

/** Reads what the band holds and shows it; without a band the plot goes. @param {Bag} p */
export async function show(p) {
  const s = p._ims; if (!s?.map) return;
  s.band = read(s); field(s, "all").hidden = !s.band;
  if (!s.band) { s.low?.stop(); s.low?.cv.remove(); s.low = null; return; }
  if (!s.low) {
    const cv = document.createElement("canvas"); cv.className = "im-low"; cv.tabIndex = 0; cv.setAttribute("role", "img");
    s.cv.after(cv); s.low = { cv, data: null, seq: 0, stop: FRAME.ro(cv, () => paint(p)) };
    TDATI.attach(cv, () => tableOf(p));
  }
  const low = s.low, n = ++low.seq, v = view(p), ion = s.ion, of = ion ? "trace" : "spectrum";
  const at = ion ? { rt0: v.rt0 - AROUND, rt1: v.rt1 + AROUND, mz: ion.mz, ppm: CAMPI.num(field(s, "ppm").value) || PPM } : { rt0: v.rt0, rt1: v.rt1, mz0: s.map.mz0, mz1: s.map.mz1 };
  const q = enc({ k: v.k, level: v.level, of, mob0: s.band[0], mob1: s.band[1], ...at });
  low.cv.setAttribute("aria-busy", "true");
  try {
    const j = await memo("ims|" + q, () => J("api/mobility?" + q));
    if (p._ims === s && s.low === low && n === low.seq) { low.data = j; low.why = ""; }
  } catch (e) { if (n === low.seq) { low.data = null; low.why = I18N.why(e); } }
  if (p._ims !== s || s.low !== low || n !== low.seq) return;
  low.cv.removeAttribute("aria-busy"); paint(p);
}

const title = (/** @type {Bag} */ j) => T(j.rt ? "ims.band.trace" : "ims.band.spec", { mz: j.rt ? j.mz.toFixed(4) : "", lo: j.mob0.toFixed(4), hi: j.mob1.toFixed(4) });

/** @param {Bag} p */
function paint(p) {
  const s = p._ims, low = s?.low; if (!low) return;
  const { g, B } = plot(low.cv), j = low.data, muted = COLOR("--muted");
  // under the map a spectrum stands on its m/z axis; beside it (a low panel), or for a chromatogram, the plot takes the whole width
  B.w = !j?.rt && low.cv.offsetLeft === s.cv.offsetLeft ? box(s.cv).w : Math.max(10, B.W - B.x - 12);
  g.textBaseline = "top"; g.textAlign = "left";
  if (!j) { if (low.why) { g.fillStyle = muted; g.fillText(low.why, B.x, B.y); } return; }
  const x = j.rt || j.mz, [a, b] = j.rt ? [j.rt0, Math.max(j.rt1, j.rt0 + 1e-3)] : [s.map.mz0, s.map.mz1], top = maxOf(j.y, 0);
  const X = (/** @type {number} */ v) => B.x + (v - a) / (b - a) * B.w, head = 16 * B.z, Y = (/** @type {number} */ v) => B.y + B.h - v / (top || 1) * (B.h - head);
  if (j.rt) { g.fillStyle = COLOR("--line"); const v = view(p), l = X(Math.max(a, v.rt0)); g.fillRect(l, B.y + head, Math.max(1, X(Math.min(b, v.rt1)) - l), B.h - head); }
  axes(g, B, ticks(a, b, Math.max(2, B.w / (70 * B.z))), X, j.rt ? T("ims.axis.rt") : "m/z");
  g.fillStyle = muted; g.fillRect(B.x, B.y + B.h, B.w, 1); g.fillRect(B.x, B.y + head, 1, B.h - head);
  g.textAlign = "right"; g.fillText(fmt(top), B.x - 6, B.y + head);
  g.textAlign = "left"; g.fillStyle = COLOR("--ink"); g.fillText(title(j), B.x, B.y);
  g.strokeStyle = COLOR("--ink"); g.lineWidth = j.rt ? 1.4 : 1; g.beginPath();
  for (let i = 0; i < x.length; i++) {
    if (j.rt) { if (i) g.lineTo(X(x[i]), Y(j.y[i])); else g.moveTo(X(x[i]), Y(j.y[i])); } else { g.moveTo(X(x[i]), Y(0)); g.lineTo(X(x[i]), Y(j.y[i])); }
  }
  g.stroke(); TDATI.describe(low.cv, title(j));
}
/** @param {Bag} p */
function tableOf(p) {
  const j = p._ims?.low?.data; if (!j) return null;
  const x = j.rt || j.mz;
  return { title: title(j), head: [j.rt ? T("ims.axis.rt") : "m/z", T("tdati.col.int")], rows: x.map((/** @type {number} */ v, /** @type {number} */ i) => [TDATI.num(v, j.rt ? 4 : 5), TDATI.num(j.y[i], 1)]), note: T(/** @type {any} */ (AXIS)[j.unit] || "ims.axis.ms") };
}

/** The band over the map and its strip. @param {CanvasRenderingContext2D} g @param {Bag} s @param {ReturnType<typeof box>} B @param {(v: number) => number} Y */
export function mark(g, s, B, Y) {
  if (!s.band) return;
  const m = s.map.mob, clamp = (/** @type {number} */ v) => Math.min(m[m.length - 1], Math.max(m[0], v)), [y1, y0] = s.band.map((/** @type {number} */ v) => Math.round(Y(clamp(v))));
  g.save(); g.fillStyle = COLOR("--accent"); g.globalAlpha = 0.16; g.fillRect(B.x, y0, B.W - B.x, y1 - y0);
  g.globalAlpha = 1; for (const y of [y0, y1]) g.fillRect(B.x, y, B.W - B.x, 1); g.restore();
}
