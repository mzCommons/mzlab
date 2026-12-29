// @ts-strict
// Ion mobility of the spectrum shown: the map of m/z against mobility over its time window and m/z zoom, with the mobilogram beside it on the same axis
// (`api/mobility`, crates/mzlab-core/src/mobility_map.rs; docs/agenti/mobility-map.md). A click on the map, or an m/z typed, gives the mobilogram of that ion;
// without one the strip shows the sum of the map. A drag on the map, or two fields, choose a band (ims-band.js).
// Opened by the panel action `imob`; loaded on first use. Interface only: every number comes from the engine.
import { gesture, mark, read, show } from "./ims-band.js";
const T = (/** @type {string} */ k, /** @type {any} */ o = {}) => I18N.t(k, o);
export const PPM = 20;
const STRIP = 0.24, N2 = 28.0134;
/** the axis title of each unit of the engine */
export const AXIS = { k0: "ims.axis.k0", ms: "ims.axis.ms" };
export const COLOR = (/** @type {string} */ v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim();
export const enc = (/** @type {Record<string, any>} */ o) => new URLSearchParams(Object.entries(o).map(([k, v]) => [k, String(v)])).toString();

/** What the panel shows: file, level, time window and m/z zoom. @param {Bag} p */
export const view = p => ({ k: p._a?.data?.[0]?.f?.k ?? p.k, level: p.level, rt0: p.r0, rt1: p.r1 ?? p.r0, ...(p.zoom ? { mz0: p.zoom[0], mz1: p.zoom[1] } : {}) });

/** @param {Bag} p @param {boolean} [back] the focus returns to the button (Esc, the close button) */
export function close(p, back = false) {
  const s = p._ims; if (!s) return;
  s.stop(); s.low?.stop(); s.pop.remove(); p._ims = null;
  AZIONI.expanded(p, "imob", false); if (back) AZIONI.btn(p, "imob")?.focus({ preventScroll: true });
}

/** The box under the header of the panel; a second click closes it. @param {Bag} p */
export function open(p) {
  if (p._ims) { close(p, true); return; }
  if (p.r0 == null) return;
  const pop = document.createElement("div");
  pop.className = "sp-pop im-pop"; pop.setAttribute("role", "dialog"); pop.setAttribute("aria-label", T("ims.title"));
  pop.innerHTML = h`<div class="im-ctl"><b>${T("ims.title")}</b><label title="${T("ims.mz.tip")}">m/z <input data-f="mz" inputmode="decimal" autocomplete="off" placeholder="${T("ims.mz.none")}"></label>
    <label title="${T("ims.ppm.tip")}">± <input data-f="ppm" inputmode="decimal" autocomplete="off" value="${PPM}"> ppm</label>
    <label title="${T("ims.z.tip")}">z <input data-f="z" inputmode="numeric" autocomplete="off" placeholder="–"></label>
    <span class="im-band" role="group" aria-label="${T("ims.band")}"><label title="${T("ims.band.tip")}">${T("ims.band")} <input data-f="lo" inputmode="decimal" autocomplete="off" aria-label="${T("ims.band.lo")}"></label>
    <label>– <input data-f="hi" inputmode="decimal" autocomplete="off" aria-label="${T("ims.band.hi")}"></label><button type="button" class="bt" data-f="all" title="${T("ims.band.all.tip")}" hidden>${T("ims.band.all")}</button></span>
    <button type="button" class="bt" data-f="table">${T("ims.table")}</button><button type="button" class="x" data-f="no" aria-label="${T("panel.close")}" title="${T("panel.close")}">&times;</button></div>
    <div class="im-plots"><canvas tabindex="0" role="img"></canvas></div><div class="sm muted im-st" role="status" aria-live="polite"></div>`;
  p.el.append(pop);
  const hd = p.el.querySelector(".hd").getBoundingClientRect(), box = p.el.getBoundingClientRect(), top = Math.round(hd.bottom - box.top) + 4;
  pop.style.top = top + "px"; pop.style.height = Math.max(200, p.el.clientHeight - top - 8) + "px";
  const cv = /** @type {HTMLCanvasElement} */ (pop.querySelector("canvas"));
  const s = p._ims = { pop, cv, key: "", map: null, ion: null, pic: null, seq: 0, band: null, low: null, dragged: false, stop: FRAME.ro(cv, () => paint(p)) };
  const field = (/** @type {string} */ f) => /** @type {HTMLInputElement} */ (pop.querySelector(`[data-f="${f}"]`));
  pop.addEventListener("change", () => ion(p)); gesture(p, () => paint(p), () => ion(p));
  pop.addEventListener("keydown", e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(p, true); } });
  cv.addEventListener("click", e => { if (s.dragged) { s.dragged = false; return; } const mz = mzAt(p, e.offsetX); if (mz != null) { field("mz").value = mz.toFixed(4); ion(p); } });
  field("no").onclick = () => close(p, true); field("table").onclick = () => table(p);
  field("all").onclick = () => { field("lo").value = field("hi").value = ""; field("lo").focus(); ion(p); };
  TDATI.attach(cv, () => tableOf(p));
  AZIONI.expanded(p, "imob", true); window.CLOSABLE?.add(pop, () => close(p, true), AZIONI.btn(p, "imob"));
  field("mz").focus(); sync(p);
}

/** The box follows the spectrum: another scan, window, zoom or file asks for its own map. @param {Bag} p */
export async function sync(p) {
  const s = p._ims; if (!s) return;
  if (p.r0 == null || ![1, 2].includes(p.level)) { close(p); return; }
  const q = enc(view(p)), key = FILEMEM.id(p._a?.data?.[0]?.f ?? E.files[p.k]) + q; if (s.key === key) return;
  s.key = key; const n = ++s.seq; s.ion = null; say(p, T("ims.wait"));
  try {
    const j = await memo("ims|" + q, () => J("api/mobility?" + q));
    if (p._ims !== s || n !== s.seq) return;
    const v = b64F32(j.data, j.nmz * j.nmob), t = new Float32Array(v.length);      // the painter wants the horizontal axis first
    for (let r = 0; r < j.nmob; r++) for (let c = 0; c < j.nmz; c++) t[c * j.nmob + r] = v[r * j.nmz + c];
    const ref = MAPREND.ref(t), ix = MAPREND.index(t, (/** @type {number} */ x) => Math.sqrt(Math.min(1, Math.max(0, x) / ref)), false), sums = new Float64Array(j.nmob);
    for (let r = 0; r < j.nmob; r++) for (let c = 0; c < j.nmz; c++) sums[r] += v[r * j.nmz + c];
    s.map = { ...j, sums }; s.pic = { q: ix, off: MAPREND.image(ix, j.nmz, j.nmob, lutSeq(mapPal())) };
    say(p, summary(j)); paint(p); await ion(p);
  } catch (e) { if (p._ims === s && n === s.seq) { s.map = s.pic = null; paint(p); say(p, I18N.why(e)); } }
}

const say = (/** @type {Bag} */ p, /** @type {string} */ t) => { if (p._ims) p._ims.pop.querySelector(".im-st").textContent = t; };
const summary = (/** @type {Bag} */ j) => T("ims.sum", { n: j.scans, rt0: j.rt0.toFixed(3), rt1: j.rt1.toFixed(3) });

/** The mobilogram of the m/z typed, then what the band holds. @param {Bag} p */
async function ion(p) {
  const s = p._ims; if (!s?.map) return;
  for (const [f, i] of /** @type {[string, number][]} */ ([["lo", 0], ["hi", s.map.mob.length - 1]])) s.pop.querySelector(`[data-f="${f}"]`).placeholder = s.map.mob[i]?.toFixed(3) ?? "";
  s.band = read(s); if (await mobilogram(p)) await show(p);
}
/** An empty field gives the sum of the map back; false when a later request took over. @param {Bag} p @returns {Promise<boolean>} */
async function mobilogram(p) {
  const s = p._ims;
  const val = (/** @type {string} */ f) => { const x = CAMPI.num(s.pop.querySelector(`[data-f="${f}"]`).value); return x != null && isFinite(x) && x > 0 ? x : null; };
  const mz = val("mz"), ppm = val("ppm") ?? PPM, z = val("z"), n = ++s.seq;
  if (mz == null) { s.ion = null; say(p, summary(s.map)); paint(p); return true; }
  const v = view(p), q = enc({ k: v.k, level: v.level, rt0: v.rt0, rt1: v.rt1, mz, ppm, ...(z != null ? { z } : {}) });
  try {
    const j = await memo("ims|" + q, () => J("api/mobility?" + q));
    if (p._ims !== s || n !== s.seq) return false;
    s.ion = j; say(p, j.apex ? top(j) : T("ims.noIon", { mz: mz.toFixed(4) })); paint(p);
  } catch (e) { if (p._ims === s && n === s.seq) { s.ion = null; say(p, I18N.why(e)); paint(p); } }
  return p._ims === s && n === s.seq;
}
const unit = (/** @type {Bag} */ j) => j.unit === "k0" ? "V·s/cm²" : j.unit;
/** The apex of a mobilogram in words, with its width and, when the charge is typed, its CCS and what it was computed with (the gas, or the calibration of the run). @param {Bag} j */
const top = j => T("ims.apex", { mz: j.mz.toFixed(4), mob: j.apex.mob.toFixed(4), unit: unit(j), y: fmt(j.apex.y) }) + (j.apex.width != null ? T("ims.width", { w: j.apex.width.toFixed(4) }) : "")
  + (j.apex.ccs != null && j.calibration ? T("ims.ccs.cal", { ccs: j.apex.ccs.toFixed(1), z: j.z }) : j.apex.ccs != null ? T("ims.ccs", { ccs: j.apex.ccs.toFixed(1), z: j.z, gas: j.gas === N2 ? "N₂" : j.gas + " Da", temp: j.temp }) : j.z ? T(j.calibration ? "ims.noCcs.cal" : "ims.noCcs") : "");

/** Where the map is on the canvas, in CSS pixels. @param {HTMLCanvasElement} cv */
export function box(cv) {
  const z = typeof fz === "function" ? fz() : 1, W = cv.clientWidth, H = cv.clientHeight, l = Math.round(50 * z), b = Math.round(34 * z), strip = Math.round(W * STRIP);
  return { W, H, z, x: l, y: 6, w: Math.max(10, W - l - strip - 12), h: Math.max(10, H - b - 6), sx: W - strip, sw: Math.max(4, strip - 8) };
}
/** @param {Bag} p @param {number} x @returns {number | null} */
function mzAt(p, x) {
  const s = p._ims, B = box(s.cv), t = (x - B.x) / B.w;
  return s.map && t >= 0 && t <= 1 ? s.map.mz0 + t * (s.map.mz1 - s.map.mz0) : null;
}

/** Row of a mobility on the axis of the map, with its fraction: the steps of the ramp are not evenly spaced. @param {number[]} mob @param {number} v */
function rowOf(mob, v) {
  let a = 0, b = mob.length - 1; if (b < 1) return 0;
  while (b - a > 1) { const m = (a + b) >> 1; if (mob[m] <= v) a = m; else b = m; }
  return a + (v - mob[a]) / (mob[b] - mob[a]);
}

/** A clean canvas at the size of its element. @param {HTMLCanvasElement} cv */
export function plot(cv) {
  const B = box(cv), d = devicePixelRatio || 1;
  cv.width = Math.round(B.W * d); cv.height = Math.round(B.H * d);
  const g = /** @type {CanvasRenderingContext2D} */ (cv.getContext("2d")); g.setTransform(d, 0, 0, d, 0, 0); g.clearRect(0, 0, B.W, B.H);
  g.font = `${Math.round(11 * B.z)}px ${getComputedStyle(cv).fontFamily}`;
  return { g, B };
}
export const ticks = (/** @type {number} */ a, /** @type {number} */ b, /** @type {number} */ n) => { const raw = (b - a) / n, e = 10 ** Math.floor(Math.log10(raw || 1)), st = [1, 2, 5, 10].map(x => x * e).find(x => x >= raw) || e, o = []; for (let v = Math.ceil(a / st) * st; v <= b + st * 1e-9; v += st) o.push(v); return { o, dec: Math.max(0, -Math.floor(Math.log10(st) + 1e-9)) }; };
/** The horizontal axis under a plot. */
export function axes(/** @type {CanvasRenderingContext2D} */ g, /** @type {ReturnType<typeof box>} */ B, /** @type {ReturnType<typeof ticks>} */ t, /** @type {(v: number) => number} */ X, /** @type {string} */ name) {
  g.fillStyle = COLOR("--muted"); g.textAlign = "center"; g.textBaseline = "top";
  for (const v of t.o) { g.fillRect(Math.round(X(v)), B.y + B.h, 1, 4); g.fillText(v.toFixed(t.dec), X(v), B.y + B.h + 5); }
  g.fillText(name, B.x + B.w / 2, B.y + B.h + 5 + 13 * B.z);
}

/** @param {Bag} p */
function paint(p) {
  const s = p._ims; if (!s) return;
  const cv = s.cv, { g, B } = plot(cv), j = s.map;
  if (!j || !j.mob.length) return;
  const ink = COLOR("--ink"), muted = COLOR("--muted"), X = (/** @type {number} */ m) => B.x + (m - j.mz0) / (j.mz1 - j.mz0) * B.w;
  const Y = (/** @type {number} */ v) => B.y + B.h - (rowOf(j.mob, v) + 0.5) / j.nmob * B.h, lo = j.mob[0], hi = j.mob[j.mob.length - 1];
  g.imageSmoothingEnabled = false;
  MAPREND.draw(g, s.pic, lutSeq(mapPal()), false, [0, 0, j.nmz, j.nmob], [B.x, B.y, B.w, B.h]);
  axes(g, B, ticks(j.mz0, j.mz1, Math.max(2, B.w / (70 * B.z))), X, "m/z");
  g.fillStyle = muted; g.strokeStyle = muted; g.lineWidth = 1;
  g.textAlign = "right"; g.textBaseline = "middle";
  const ty = ticks(lo, hi, Math.max(2, B.h / (36 * B.z)));
  for (const v of ty.o) { g.fillRect(B.x - 4, Math.round(Y(v)), 4, 1); g.fillText(v.toFixed(Math.max(1, ty.dec)), B.x - 6, Y(v)); }
  g.save(); g.translate(7 * B.z, B.y + B.h / 2); g.rotate(-Math.PI / 2); g.textAlign = "center"; g.fillText(T(/** @type {any} */ (AXIS)[j.unit] || "ims.axis.ms"), 0, 0); g.restore();
  strip(g, s, B, Y, ink); mark(g, s, B, Y);
  if (s.ion && s.ion.mz >= j.mz0 && s.ion.mz <= j.mz1) { g.strokeStyle = "#fff"; g.setLineDash([4, 3]); g.beginPath(); g.moveTo(Math.round(X(s.ion.mz)) + .5, B.y); g.lineTo(Math.round(X(s.ion.mz)) + .5, B.y + B.h); g.stroke(); g.setLineDash([]); }
  const at = s.ion ? s.ion.apex : null;
  TDATI.describe(cv, T("ims.desc", { mz0: j.mz0.toFixed(1), mz1: j.mz1.toFixed(1), lo: lo.toFixed(3), hi: hi.toFixed(3) }) + (at ? " " + top(s.ion) : ""));
}

/** The mobilogram beside the map, on its mobility axis. */
function strip(/** @type {CanvasRenderingContext2D} */ g, /** @type {Bag} */ s, /** @type {ReturnType<typeof box>} */ B, /** @type {(v: number) => number} */ Y, /** @type {string} */ ink) {
  const j = s.map, mob = s.ion ? s.ion.mob : j.mob, y = s.ion ? s.ion.y : j.sums, lo = j.mob[0], hi = j.mob[j.mob.length - 1];
  let max = 0; for (const v of y) if (v > max) max = v;
  g.fillRect(B.sx, B.y, 1, B.h); if (!(max > 0)) return;
  g.strokeStyle = ink; g.lineWidth = 1.4; g.beginPath(); let pen = false;
  for (let i = 0; i < mob.length; i++) { if (mob[i] < lo || mob[i] > hi) continue; const x = B.sx + 1 + y[i] / max * B.sw; if (pen) g.lineTo(x, Y(mob[i])); else g.moveTo(x, Y(mob[i])); pen = true; }
  g.stroke();
  g.textAlign = "right"; g.textBaseline = "top"; g.fillText(fmt(max), B.W - 4, B.y + B.h + 5);
}

/** The mobilogram as a table. @param {Bag} p */
function tableOf(p) {
  const s = p._ims; if (!s?.map) return null;
  const j = s.map, o = s.ion, mob = o ? o.mob : j.mob, y = o ? o.y : j.sums;
  return { title: o ? T("ims.tab.ion", { mz: o.mz.toFixed(4) }) : T("ims.tab.sum"), head: [T(/** @type {any} */ (AXIS)[j.unit] || "ims.axis.ms"), T("tdati.col.int")], rows: [...mob.keys()].map(i => [TDATI.num(mob[i], 5), TDATI.num(y[i], 1)]), note: summary(j) };
}
const table = (/** @type {Bag} */ p) => { const o = tableOf(p); if (o) TDATI.table(o); };
