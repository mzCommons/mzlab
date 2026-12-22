// @ts-strict
// @ts-noany
// RT x m/z map in 3D: a full-screen viewer (modal dialog) written by hand in WebGL2, no libraries. Opened by «Apri in 3D» of the 2D map panel
// (mappa.js), with the file and the region of that panel; the panel itself stays 2D. Four representations of the same data: surface, sticks
// (one segment per true point, high resolution centroids), waterfall of spectra stacked along RT, contour lines on the floor.
// The data come from /api/map (grid, max per cell) and /api/mappunti3d (points); the mouse ray meets the height grid on the CPU.
// Only measures are shown here: no automatic labels, no candidates.
/** @param {string} k @param {Record<string, any>} [o] */
const T = (k, o) => I18N.t(k, o);
import { scansIn, holdScans, floorAxis, blur, topCell } from "./mappa3d-data.js";
const PREF_KEY = "d3";                                   // inside MAPPA.prefs ("qqq.map")
const REDUCED = () => FRAME.calm();
const SMALL = () => !!(window.MZLAB_PHONE || (matchMedia("(pointer:coarse)").matches && Math.min(screen.width, screen.height) < 900) || (/** @type {any} */ (navigator).deviceMemory && /** @type {any} */ (navigator).deviceMemory <= 4));
const GRID = () => SMALL() ? 512 : 1024;                 // cells per side
const AUTOQ = 0.9;
const STICKS = () => SMALL() ? 50000 : 200000;           // most points drawn as sticks
const DEF = { more: false, mode: "surf", hs: "sqrt", ex: 1, asp: 1.6, lt: true, fl: false, sig: /** @type {number | null} */ (null), side: true, thr: /** @type {number | null} */ (null), pal: /** @type {string | null} */ (null), bg: /** @type {boolean | null} */ (null) };

// ---------------------------------------------------------------- small maths (column-major 4x4)
const m4 = {
  mul(/** @type {Float32Array} */ a, /** @type {Float32Array} */ b) { const o = new Float32Array(16); for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + r] * b[c * 4 + k]; o[c * 4 + r] = s; } return o; },
  persp(/** @type {number} */ fov, /** @type {number} */ asp, /** @type {number} */ n, /** @type {number} */ f) { const t = 1 / Math.tan(fov / 2), o = new Float32Array(16); o[0] = t / asp; o[5] = t; o[10] = (f + n) / (n - f); o[11] = -1; o[14] = 2 * f * n / (n - f); return o; },
  look(/** @type {number[]} */ e, /** @type {number[]} */ c, /** @type {number[]} */ u) {
    const f = norm3(sub3(c, e)), s = norm3(cross3(f, u)), v = cross3(s, f), o = new Float32Array(16);
    o[0] = s[0]; o[4] = s[1]; o[8] = s[2]; o[1] = v[0]; o[5] = v[1]; o[9] = v[2]; o[2] = -f[0]; o[6] = -f[1]; o[10] = -f[2];
    o[12] = -(s[0] * e[0] + s[1] * e[1] + s[2] * e[2]); o[13] = -(v[0] * e[0] + v[1] * e[1] + v[2] * e[2]); o[14] = f[0] * e[0] + f[1] * e[1] + f[2] * e[2]; o[15] = 1; return o;
  }
};
function sub3(/** @type {number[]} */ a, /** @type {number[]} */ b) { return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]; }
function cross3(/** @type {number[]} */ a, /** @type {number[]} */ b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; }
function norm3(/** @type {number[]} */ a) { const l = Math.hypot(a[0], a[1], a[2]) || 1; return [a[0] / l, a[1] / l, a[2] / l]; }
const clamp = (/** @type {number} */ v, /** @type {number} */ a, /** @type {number} */ b) => Math.min(b, Math.max(a, v));
/** @template {Float32Array | Float64Array} A @param {string} s @param {new (b: ArrayBuffer) => A} Cls @returns {A} */
const b64f = (s, Cls) => { const bin = atob(s), u = new Uint8Array(bin.length); for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i); return new Cls(u.buffer); };

// ---------------------------------------------------------------- shaders
const PRE = "#version 300 es\nprecision highp float;precision highp int;precision highp sampler2D;\n";
const SURF_VS = PRE + `
uniform sampler2D uH; uniform ivec2 uN; uniform mat4 uVP; uniform vec3 uBox; uniform float uSigned;
out float vZ; out vec3 vN; out vec3 vW;
float h(int i, int j) { return texelFetch(uH, ivec2(clamp(j, 0, uN.y - 1), clamp(i, 0, uN.x - 1)), 0).r; }
void main() {
  int cell = gl_VertexID / 6, k = gl_VertexID - cell * 6, cw = uN.y - 1;
  int ci = cell / cw, cj = cell - ci * cw;
  int di = (k == 1 || k == 4 || k == 5) ? 1 : 0, dj = (k == 2 || k == 3 || k == 5) ? 1 : 0;
  int i = ci + di, j = cj + dj;
  float z = h(i, j);
  float x = (float(i) / float(uN.x - 1) - 0.5) * uBox.x, zz = (0.5 - float(j) / float(uN.y - 1)) * uBox.z;
  float dx = uBox.x / float(uN.x - 1) * 2.0, dz = uBox.z / float(uN.y - 1) * 2.0;
  float gx = (h(i + 1, j) - h(i - 1, j)) * uBox.y / dx, gz = -(h(i, j + 1) - h(i, j - 1)) * uBox.y / dz;
  vN = normalize(vec3(-gx, 1.0, -gz)); vZ = z; vW = vec3(x, z * uBox.y, zz);
  gl_Position = uVP * vec4(x, z * uBox.y, zz, 1.0);
}`;
const SURF_FS = PRE + `
uniform sampler2D uPal; uniform float uSigned, uLight; uniform vec3 uEye;
in float vZ; in vec3 vN; in vec3 vW; out vec4 o;
void main() {
  float t = uSigned > 0.5 ? 0.5 - 0.5 * clamp(vZ, -1.0, 1.0) : clamp(vZ, 0.0, 1.0);
  vec3 c = texture(uPal, vec2(t, 0.5)).rgb;
  if (uLight > 0.5) { vec3 L = normalize(uEye - vW); float d = max(dot(normalize(vN), L), 0.0); c *= 0.42 + 0.72 * d; }
  o = vec4(c, 1.0);
}`;
const FLOOR_VS = PRE + `
uniform mat4 uVP; uniform vec3 uBox; out vec2 vUV;
void main() {
  int k = gl_VertexID; float a = (k == 1 || k == 4 || k == 5) ? 1.0 : 0.0, b = (k == 2 || k == 3 || k == 5) ? 1.0 : 0.0;
  vUV = vec2(a, b);
  gl_Position = uVP * vec4((a - 0.5) * uBox.x, -0.0008, (0.5 - b) * uBox.z, 1.0);
}`;
const FLOOR_FS = PRE + `
uniform sampler2D uMap; uniform float uUse; uniform vec4 uCol; in vec2 vUV; out vec4 o;
void main() { o = uUse > 0.5 ? vec4(texture(uMap, vUV).rgb, 1.0) : uCol; }`;
const STICK_VS = PRE + `
uniform sampler2D uPal; uniform mat4 uVP; uniform vec3 uBox; uniform float uSigned;
in vec3 aP; out vec3 vC;
void main() {
  float top = float(gl_VertexID & 1);
  vC = texture(uPal, vec2(clamp(aP.z, 0.0, 1.0), 0.5)).rgb;
  gl_Position = uVP * vec4((aP.x - 0.5) * uBox.x, aP.z * uBox.y * top, (0.5 - aP.y) * uBox.z, 1.0);
}`;
const STICK_FS = PRE + `in vec3 vC; out vec4 o; void main() { o = vec4(vC, 1.0); }`;
const ROW_VS = PRE + `
uniform sampler2D uH; uniform sampler2D uPal; uniform ivec2 uN; uniform mat4 uVP; uniform vec3 uBox; uniform int uRow, uMode, uStep; uniform float uSigned, uLift;
out vec3 vC;
void main() {
  int row = uRow + gl_InstanceID * uStep;      // fall mode: one instance per drawn row (uStep rows apart); a single row is drawn with one instance
  int j = uMode == 0 ? gl_VertexID / 2 : gl_VertexID; bool top = uMode != 0 || (gl_VertexID & 1) == 0;
  float z = texelFetch(uH, ivec2(j, row), 0).r;
  float t = uSigned > 0.5 ? 0.5 - 0.5 * clamp(z, -1.0, 1.0) : clamp(z, 0.0, 1.0);
  vC = texture(uPal, vec2(t, 0.5)).rgb;
  gl_Position = uVP * vec4((float(row) / float(uN.x - 1) - 0.5) * uBox.x, (top ? z * uBox.y : 0.0) + uLift, (0.5 - float(j) / float(uN.y - 1)) * uBox.z, 1.0);
}`;
const ROW_FS = PRE + `uniform int uMode; uniform vec3 uBg; uniform vec4 uFlat; in vec3 vC; out vec4 o;
void main() { if (uFlat.a > 0.0) o = uFlat; else if (uMode == 0) o = vec4(mix(uBg, vC, 0.16), 1.0); else o = vec4(vC, 1.0); }`;
const LINE_VS = PRE + `uniform mat4 uVP; in vec3 aP; in vec3 aC; out vec3 vC; void main() { vC = aC; gl_Position = uVP * vec4(aP, 1.0); }`;
const LINE_FS = PRE + `uniform float uA; in vec3 vC; out vec4 o; void main() { o = vec4(vC, uA); }`;

/** @typedef {{ p: WebGLProgram, u: Record<string, WebGLUniformLocation | null> }} Prog3d  a linked program and its uniforms by name */
/** @param {WebGL2RenderingContext} gl @param {string} vs @param {string} fs @returns {Prog3d} */
function prog(gl, vs, fs) {
  const mk = (/** @type {number} */ t, /** @type {string} */ s) => { const x = /** @type {WebGLShader} */ (gl.createShader(t)); gl.shaderSource(x, s); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS)) throw new Error(/** @type {string} */ (gl.getShaderInfoLog(x))); return x; };
  const p = /** @type {WebGLProgram} */ (gl.createProgram()); gl.attachShader(p, mk(gl.VERTEX_SHADER, vs)); gl.attachShader(p, mk(gl.FRAGMENT_SHADER, fs)); gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(/** @type {string} */ (gl.getProgramInfoLog(p)));
  const u = /** @type {Prog3d["u"]} */ ({}), n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
  for (let i = 0; i < n; i++) { const a = /** @type {WebGLActiveInfo} */ (gl.getActiveUniform(p, i)); u[a.name] = gl.getUniformLocation(p, a.name); }
  return { p, u };
}

// ---------------------------------------------------------------- the viewer
const CSS = `
dialog.m3d{position:fixed;inset:0;width:100vw;height:100vh;max-width:none;max-height:none;margin:0;padding:0;border:0;background:var(--bg);color:var(--ink);overflow:hidden}
dialog.m3d[open]{display:flex}dialog.m3d::backdrop{background:rgba(0,0,0,.5)}
.m3d-main{position:relative;flex:1 1 0;min-width:0;height:100%;background:var(--panel)}
.m3d-main canvas.m3d-gl,.m3d-main canvas.m3d-ov{position:absolute;inset:0;width:100%;height:100%;display:block}.m3d-ov{pointer-events:none}.m3d-gl{touch-action:none;cursor:grab}.m3d-gl:active{cursor:grabbing}
.m3d-gl:focus-visible{outline:2px solid var(--accent);outline-offset:-2px}
.m3d-read{position:absolute;left:12px;top:8px;right:12px;font-size:calc(12px*var(--tz,1));font-variant-numeric:tabular-nums;color:var(--ink);pointer-events:none;text-shadow:0 0 3px var(--panel),0 0 3px var(--panel)}
.m3d-side>.mznav{display:flex;gap:2px;margin:0 0 6px}.m3d-help{position:absolute;left:12px;bottom:6px;font-size:calc(11px*var(--tz,1));color:var(--muted);max-width:55%;pointer-events:none;text-shadow:0 0 3px var(--panel)}
.m3d-mini{display:flex;flex-direction:column;gap:6px}
.m3d-mini canvas{width:100%;height:104px;background:color-mix(in srgb,var(--panel) 88%,transparent);border:1px solid var(--line);border-radius:6px}
.m3d-time{position:absolute;left:12px;right:12px;bottom:26px;display:flex;align-items:center;gap:8px;font-size:calc(12px*var(--tz,1));color:var(--muted)}.m3d-time input[type=range]{flex:1 1 0}
.m3d-side{flex:none;width:320px;height:100%;overflow:auto;border-left:1px solid var(--line);background:var(--bg);padding:8px 10px;font-size:calc(12px*var(--tz,1));box-sizing:border-box}
dialog.m3d.hid .m3d-side{display:none}
.m3d-side details{border-bottom:1px solid var(--line);padding:4px 0}.m3d-side summary{cursor:pointer;font-weight:700;padding:4px 0}
.m3d-side .rw{display:flex;gap:6px;align-items:center;flex-wrap:wrap;margin:4px 0}.m3d-side .rw>label{display:inline-flex;gap:4px;align-items:center;white-space:nowrap}
.m3d-side select{max-width:170px}.m3d-side input.mzf{width:70px}.m3d-side input[type=range]{width:120px}
.m3d-top{display:flex;gap:6px;align-items:center;justify-content:space-between;margin-bottom:6px}
.m3d-hist{width:100%;height:46px;border:1px solid var(--line);border-radius:4px;background:var(--panel);cursor:crosshair}
.m3d-tog{position:absolute;right:8px;top:6px;z-index:3}
.m3d-msg{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);padding:10px 14px;border:1px solid var(--line);background:var(--panel);border-radius:8px;text-align:center;max-width:70%}
@media (prefers-reduced-motion:reduce){.m3d *{transition:none!important;animation:none!important}}
`;

// Why the viewer could not open, said as it is: no WebGL2 at all | the shaders did not compile | a JavaScript error | the context was lost. `diag` collects what the browser says
// (version, renderer, attributes, the first error) for the dialog and the console; nothing here is guessed.
/** Scale of the PNG export of a W x H viewer (CSS px) on a `d` x screen: up to 3x and 4096 px a side, lowered under Safari's canvas area cap (global canvasScale, with its notice)
 * @param {number} W @param {number} H @param {number} d */
export const pngScale = (W, H, d) => canvasScale(W * d, H * d, Math.min(3, Math.floor(4096 / Math.max(W, H)) || 1));

export class Fail extends Error {
  /** @param {string} kind @param {string} detail @param {Record<string, any>} [diag] */
  constructor(kind, detail, diag) { super(`${kind}: ${detail}`); this.kind = kind; this.detail = detail; this.diag = diag || {}; } }
/** @type {WebGLContextAttributes[]} */
const WEBGL_TRIES = [{ antialias: true, alpha: false }, { antialias: false, alpha: false }, {}, { powerPreference: "low-power" }];
// getContext("webgl2") with the options that the viewer prefers, then without them; the canvas is never one that already has another kind of context
/** @param {HTMLCanvasElement} canvas @param {WebGLContextAttributes[]} [tries] @returns {{ gl: WebGL2RenderingContext | null, opts?: WebGLContextAttributes, errs: string[] }} */
export function makeContext(canvas, tries = WEBGL_TRIES) {
  const errs = [];
  for (const o of tries) {
    try { const g = canvas.getContext("webgl2", o); if (g) return { gl: g, opts: o, errs }; } catch (e_) { const e = /** @type {Lanciato} */ (e_); errs.push(String(e && e.message || e)); }
  }
  return { gl: null, errs };
}
/** @param {WebGL2RenderingContext} gl @param {Record<string, any>} extra */
export function diagnose(gl, extra) {
  const d = { ...extra };
  try { d.version = gl.getParameter(gl.VERSION); d.renderer = gl.getParameter(gl.RENDERER); } catch (e) { d.version = "?"; }
  try { const x = gl.getExtension("WEBGL_debug_renderer_info"); if (x) d.gpu = gl.getParameter(x.UNMASKED_RENDERER_WEBGL); } catch (e) { /* not given */ }
  try { d.attributes = gl.getContextAttributes(); d.error = gl.getError(); d.lost = gl.isContextLost(); } catch (e) { /* context gone */ }
  return d;
}
// the markup of the dialog: the viewer on the left, the sidebar with the groups of controls on the right (the handlers are bound in open())
/** @param {{ f: MzFile, lv: number, hr: boolean, files: MzFile[], others: MzFile[], V: Record<string, any>, P: Record<string, any>, prefs: Record<string, any>, pal: string, opt: (k: string | number, cur: any, label: string, on?: boolean) => string }} a */
function dialogHtml({ f, lv, hr, files, others, V, P, prefs, opt, pal }) {
  return `<div class="m3d-main"><canvas class="m3d-gl" tabindex="0" aria-label="${T("m3d.canvas")}"></canvas><canvas class="m3d-ov" aria-hidden="true"></canvas>
<div class="m3d-read" aria-live="polite"></div><div class="m3d-help">${T("m3d.help")}</div>
<div class="m3d-time"><button data-m="play" aria-label="${T("m3d.play")}" title="${T("m3d.play")}">&#9654;</button><input type="range" data-m="ti" min="0" max="0" value="0" aria-label="${T("m3d.time.aria")}"><span data-m="tt"></span></div>
<button class="m3d-tog" data-m="tog" aria-label="${T("m3d.side.toggle")}" title="${T("m3d.side.toggle")}">&#9776;</button></div>
<aside class="m3d-side" aria-label="${T("m3d.side.aria")}"><div class="m3d-top"><b>${T("m3d.title")}</b><button data-m="close">${T("m3d.close")} (Esc)</button></div>
<details open><summary>${T("m3d.g.data")}</summary>
<div class="rw"><label>${T("m3d.file")} <select data-m="file" aria-label="${T("m3d.file")}">${files.map((/** @type {MzFile} */ x) => opt(x.k, f.k, x.label)).join("")}</select></label><span class="muted">${V.pda ? "DAD" : `MS<sup>${lv}</sup>`}</span></div>
<div class="rw"><label>${T("m3d.diff")} <select data-m="ref" aria-label="${T("m3d.diff")}"><option value="">${T("ctl.map.diff.none")}</option>${others.map((/** @type {MzFile} */ x) => opt(x.k, V.ref, x.label)).join("")}</select></label>
<select data-m="norm" aria-label="${T("ctl.map.norm.title")}">${opt("abs", V.norm, T("ctl.map.norm.abs"))}${opt("max", V.norm, T("ctl.map.norm.max"))}${opt("tic", V.norm, T("ctl.map.norm.tic"))}</select></div>
<div class="rw muted" data-m="res" aria-live="polite"></div></details>
<details open><summary>${T("m3d.g.rep")}</summary>
<div class="rw"><label>${T("m3d.mode")} <select data-m="mode" aria-label="${T("m3d.mode")}">${opt("surf", P.mode, T("m3d.mode.surf"))}${opt("sticks", P.mode, T("m3d.mode.sticks"), !hr)}${opt("fall", P.mode, T("m3d.mode.fall"))}${opt("cont", P.mode, T("m3d.mode.cont"))}</select></label></div>
<div class="rw"><label>${T("m3d.h")} <select data-m="hs" aria-label="${T("m3d.h")}">${opt("lin", P.hs, T("m3d.h.lin"))}${opt("sqrt", P.hs, T("m3d.h.sqrt"))}${opt("log", P.hs, T("m3d.h.log"))}</select></label></div>
</details>
<details open><summary>${T("m3d.g.bg")}</summary>
<div class="rw"><label>${T("mappa.thr")} <input class="mzf" data-m="thr" data-num="0:99" inputmode="decimal" aria-label="${T("m3d.thr.title")}" title="${T("m3d.thr.title")}"> %</label><label><input type="checkbox" data-m="bg"${prefs.bg ? " checked" : ""}> ${T("mappa.bg")}</label></div>
</details>
<details open><summary>${T("m3d.g.cursor")}</summary>
<div class="m3d-mini"><canvas class="m3d-xic" aria-label="${T("m3d.xic.aria")}"></canvas><canvas class="m3d-spc" aria-label="${T("m3d.spc.aria")}"></canvas></div></details>
<details open><summary>${T("m3d.g.views")}</summary>
<div class="rw"><button data-m="v1" title="${T("m3d.v.top.title")}">1 ${T("m3d.v.top")}</button><button data-m="v2" title="${T("m3d.v.rt.title")}">2 ${T("m3d.v.rt")}</button><button data-m="v3" title="${T("m3d.v.mz.title")}">3 ${T("m3d.v.mz")}</button><button data-m="v4">4 ${T("m3d.v.iso")}</button></div>
<div class="rw"><button data-m="reset">${T("m3d.reset")} (R)</button><button data-m="png">${T("m3d.png")}</button></div></details>
<details data-m="more"${P.more ? " open" : ""}><summary>${T("m3d.g.more")}</summary>
<div class="rw"><label>RT <input class="mzf" data-m="rt0" inputmode="decimal" aria-label="RT ${T("ctl.range.from")}"> ${T("ctl.range.to")} <input class="mzf" data-m="rt1" inputmode="decimal" aria-label="RT ${T("ctl.range.to")}"> min</label></div>
<div class="rw"><label><i>${V.pda ? "nm" : "m/z"}</i> <input class="mzf" data-m="mz0" inputmode="decimal" aria-label="m/z ${T("ctl.range.from")}"> ${T("ctl.range.to")} <input class="mzf" data-m="mz1" inputmode="decimal" aria-label="m/z ${T("ctl.range.to")}"></label></div>
<div class="rw"><button data-m="apply">${T("m3d.apply")}</button><button data-m="sync" title="${T("m3d.sync.title")}">${T("m3d.sync")}</button></div>
<div class="rw"><label>${T("m3d.ex")} <input type="range" data-m="ex" min="0.2" max="4" step="0.1" value="${P.ex}" aria-label="${T("m3d.ex")}"></label></div>
<div class="rw"><label>${T("m3d.asp")} <input type="range" data-m="asp" min="0.5" max="3" step="0.1" value="${P.asp}" aria-label="${T("m3d.asp")}"></label></div>
<div class="rw"><label>${T("m3d.pal")} <select data-m="pal" aria-label="${T("m3d.pal")}">${opt("slate", pal, T("m3d.pal.slate"))}${opt("viridis", pal, T("mappa.pal.viridis"))}${opt("cividis", pal, T("mappa.pal.cividis"))}</select></label></div>
<div class="rw"><label><input type="checkbox" data-m="lt"${P.lt ? " checked" : ""}> ${T("m3d.light")}</label><label><input type="checkbox" data-m="fl"${P.fl ? " checked" : ""}> ${T("m3d.floor")}</label><label><input type="checkbox" data-m="pl"> ${T("m3d.plane")}</label></div>
<div class="rw"><label>${T("m3d.sig")} <input type="range" data-m="sig" min="0" max="4" step="0.5" value="${P.sig}" aria-label="${T("m3d.sig")}"></label></div>
<canvas class="m3d-hist" data-m="hist" aria-label="${T("m3d.hist.aria")}" title="${T("m3d.hist.title")}"></canvas>
</details></aside>`;
}

/** @param {HTMLCanvasElement} c @param {null} xs @param {ArrayLike<number>} ys @param {number} cx @param {string} label @param {string[]} xlab */
function plot(c, xs, ys, cx, label, xlab) {
  const r = c.getBoundingClientRect(), d = Math.min(2, devicePixelRatio || 1), W = Math.round((r.width || 260) * d), H = Math.round((r.height || 104) * d);
  if (c.width !== W) c.width = W; if (c.height !== H) c.height = H; const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")); g.setTransform(d, 0, 0, d, 0, 0);
  const w = W / d, h = H / d; g.clearRect(0, 0, w, h); g.fillStyle = css("--muted"); g.strokeStyle = css("--muted"); g.font = "10px system-ui, sans-serif"; g.fillText(label, 6, 11);
  const n = ys.length; let mn = 0, mx = 0; for (let i = 0; i < n; i++) { if (ys[i] > mx) mx = ys[i]; if (ys[i] < mn) mn = ys[i]; } if (mx === mn) mx = mn + 1;
  const X = (/** @type {number} */ i) => 4 + i / (n - 1) * (w - 8), Y = (/** @type {number} */ v) => h - 14 - (v - mn) / (mx - mn) * (h - 30);
  g.strokeStyle = css("--ink"); g.lineWidth = 1; g.beginPath(); for (let i = 0; i < n; i++) { const x = X(i), y = Y(ys[i]); i ? g.lineTo(x, y) : g.moveTo(x, y); } g.stroke();
  g.strokeStyle = css("--accent"); g.beginPath(); g.moveTo(X(cx), 14); g.lineTo(X(cx), h - 14); g.stroke();
  g.fillStyle = css("--muted"); g.textAlign = "left"; g.fillText(xlab[0], 4, h - 3); g.textAlign = "right"; g.fillText(xlab[1], w - 4, h - 3); g.textAlign = "right"; g.fillText(fmt(mx), w - 4, 11);
}

/** @param {PannelloMappa} p @param {HTMLElement} [opener] */
export function open(p, opener) {
  const a = p._a; if (!a || !a.f) return;
  // a throw-away canvas: is there WebGL2 at all? (the context is let go at once)
  const probe = document.createElement("canvas"), c0 = makeContext(probe);
  if (!c0.gl) { let w1 = false; try { w1 = !!document.createElement("canvas").getContext("webgl"); } catch (e) { /* none */ } throw new Fail("nowebgl2", c0.errs.join("; "), { webgl1: w1 }); }
  try { const x = c0.gl.getExtension("WEBGL_lose_context"); if (x) x.loseContext(); } catch (e) { /* the browser will collect it */ }
  if (!document.getElementById("m3d-css")) { const s = document.createElement("style"); s.id = "m3d-css"; s.textContent = CSS; document.head.appendChild(s); }
  const prefs = MAPPA.prefs, P = Object.assign({}, DEF, prefs[PREF_KEY] || {});
  const savePrefs = () => { prefs[PREF_KEY] = { more: P.more, mode: P.mode, hs: P.hs, ex: P.ex, asp: P.asp, lt: P.lt, fl: P.fl, sig: P.sig, side: P.side, thr: P.thr, pal: P.pal, bg: P.bg }; MAPPA.prefSave(); };
  const f = a.f, lv = f.lv || 1, hr = !a.pda && !!(window.HR && HR.isHr(f, lv));      // a DAD map is optical: axes in nm, no high-resolution mode
  prefs.bg = P.bg ?? true; const palName = () => P.pal ?? (prefs.pal === "viridis" || prefs.pal === "cividis" ? prefs.pal : "slate");
  /** @type {any} */
  const V = {                                               // the state of the viewer
    pda: !!a.pda, k: f.k, ref: a.ref ? a.ref.k : null, norm: p.norm || "abs", lv, hr, rt: [a.x0, a.x1], mz: [a.y0, a.y1],
    g: null, raw: null, Z: null, sc: /** @type {Record<number, Promise<number[] | null>>} */ ({}), held: 0, auto: /** @type {number | null} */ (null), zmin: 0, zmax: 1, refv: 1, q995: 1, ticks: /** @type {{ v: number, z: number }[]} */ ([]), signed: false, pts: null, cur: null, hover: false, plane: false, playing: 0,
    cam: { az: 35, el: 32, d: 3, t: [0, 0, 0] }, dirty: true, W: 1, H: 1, gen: 0
  };
  if (P.sig == null) P.sig = hr ? 0 : 1;
  const dlg = document.createElement("dialog"); dlg.className = "m3d" + (P.side ? "" : " hid"); dlg.setAttribute("aria-label", T("m3d.title"));
  /** @param {string | number} v @param {unknown} cur @param {string} lab @param {boolean} [dis] */
  const opt = (v, cur, lab, dis) => `<option value="${v}"${String(cur) === String(v) ? " selected" : ""}${dis ? " disabled" : ""}>${EH(lab)}</option>`;
  const files = a.pda ? tabFiles(p.tab).filter((/** @type {MzFile} */ x) => x.pda) : scanFiles(tabFiles(p.tab)).filter((/** @type {MzFile} */ x) => x.lv === lv);
  const others = files.filter((/** @type {MzFile} */ x) => x.k !== f.k);
  dlg.innerHTML = dialogHtml({ f, lv, hr, files, others, V, P, prefs, opt, pal: palName() });
  document.body.appendChild(dlg);
  /** @typedef {any} Ctl3d  any control of the sidebar (input, select, canvas, button), found by its data-m; its kind is known only by the markup */
  /** @typedef {{ rt: number, mz: number }} Pt3d  a marked map point */
  const Q = (/** @type {string} */ k) => /** @type {Ctl3d} */ (dlg.querySelector(`[data-m="${k}"]`)), glc = /** @type {HTMLCanvasElement} */ (dlg.querySelector(".m3d-gl")), ovc = /** @type {HTMLCanvasElement} */ (dlg.querySelector(".m3d-ov")), rd = /** @type {HTMLElement} */ (dlg.querySelector(".m3d-read"));
  const xicc = dlg.querySelector(".m3d-xic"), spcc = dlg.querySelector(".m3d-spc"), main = dlg.querySelector(".m3d-main"), ov = /** @type {CanvasRenderingContext2D} */ (ovc.getContext("2d"));
  const num = (/** @type {HTMLInputElement} */ el) => { const v = numIt(el.value); return Number.isFinite(v) ? v : null; };

  // the most intense cells of the grid, for the «Dati» table (tdati.js)
  if (window.TDATI) TDATI.addButton(glc, () => {
    if (!V.g || !V.raw) return null;
    const { nrt, nmz } = V.g, cells = /** @type {number[][]} */ (TDATI.topCells(V.raw, nrt, nmz, 100));
    return { title: T("m3d.canvas"), head: [T("tdati.col.rt"), V.pda ? "nm" : "m/z", T("tdati.col.int")], rows: cells.map(c => [TDATI.num(V.rt[0] + (c[0] + 0.5) * (V.rt[1] - V.rt[0]) / nrt, 3), TDATI.num(V.g.log ? V.g.mz0 * Math.exp((c[1] + 0.5) * V.g.dlog) : V.g.mz0 + (c[1] + 0.5) * V.g.dmz, 3), TDATI.num(c[2], 1)]), note: T("tdati.note.map", { n: cells.length }) };
  });
  // ---- WebGL
  const cx = makeContext(glc);
  if (!cx.gl) { dlg.remove(); throw new Fail("nowebgl2", cx.errs.join("; "), {}); }
  const gl = cx.gl;
  /** @type {{ surf: Prog3d, floor: Prog3d, stick: Prog3d, row: Prog3d, line: Prog3d }} */ let PR;
  try {
    PR = { surf: prog(gl, SURF_VS, SURF_FS), floor: prog(gl, FLOOR_VS, FLOOR_FS), stick: prog(gl, STICK_VS, STICK_FS), row: prog(gl, ROW_VS, ROW_FS), line: prog(gl, LINE_VS, LINE_FS) };
  } catch (e_) { const e = /** @type {Lanciato} */ (e_); const d = diagnose(gl, { opts: cx.opts }); dlg.remove(); throw new Fail("shader", String(e && e.message || e), d); }
  glc.addEventListener("webglcontextlost", (/** @type {Event} */ e) => { e.preventDefault(); if (!alive) return; V.lost = true; msg(T("m3d.err.lost")); console.warn("mzLab 3D: context lost", diagnose(gl, { opts: cx.opts })); });
  /** @type {Record<string, WebGLTexture | null>} */ const tex = {}; const vao = gl.createVertexArray();
  const mkTex = (/** @type {string} */ id, /** @type {number} */ w, /** @type {number} */ h, /** @type {{ internal: number, format: number }} */ fmt, /** @type {number} */ type, /** @type {ArrayBufferView | null} */ data, /** @type {number} */ filter) => {
    if (!tex[id]) tex[id] = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex[id]); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, fmt.internal, w, h, 0, fmt.format, type, data);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  };
  const bufs = { stick: gl.createBuffer(), cont: gl.createBuffer(), plane: gl.createBuffer(), box: gl.createBuffer() };
  let nStick = 0, nCont = 0;
  const bgCol = () => { const c = css("--panel"); const m = /#([0-9a-f]{6})/i.exec(c); if (m) return [parseInt(m[1].slice(0, 2), 16) / 255, parseInt(m[1].slice(2, 4), 16) / 255, parseInt(m[1].slice(4), 16) / 255]; const r = /rgba?\((\d+)[ ,]+(\d+)[ ,]+(\d+)/.exec(c); return r ? [+r[1] / 255, +r[2] / 255, +r[3] / 255] : [1, 1, 1]; };

  // ---- geometry of the box: RT along x, m/z along -z (high m/z at the back, like the 2D map seen from above), height along y
  const box = () => ({ x: P.asp, y: 0.55 * P.ex, z: 1 });
  const rtAt = (/** @type {number} */ i) => V.rt[0] + (i + 0.5) * (V.rt[1] - V.rt[0]) / V.g.nrt;
  const iOf = (/** @type {number} */ rt) => (rt - V.rt[0]) / (V.rt[1] - V.rt[0]) * V.g.nrt - 0.5;
  const mzAt = (/** @type {number} */ j) => V.g.log ? V.g.mz0 * Math.exp((j + 0.5) * V.g.dlog) : V.g.mz0 + (j + 0.5) * V.g.dmz;
  const jOf = (/** @type {number} */ mz) => (V.g.log ? Math.log(mz / V.g.mz0) / V.g.dlog : (mz - V.g.mz0) / V.g.dmz) - 0.5;
  const px = (/** @type {number} */ i) => (i / (V.g.nrt - 1) - 0.5) * box().x, pz = (/** @type {number} */ j) => (0.5 - j / (V.g.nmz - 1)) * box().z;

  // ---- camera
  const eyeOf = () => { const c = V.cam, az = c.az * Math.PI / 180, el = c.el * Math.PI / 180; return [c.t[0] + c.d * Math.sin(az) * Math.cos(el), c.t[1] + c.d * Math.sin(el), c.t[2] + c.d * Math.cos(az) * Math.cos(el)]; };
  const FOV = 35 * Math.PI / 180;
  const matVP = () => m4.mul(m4.persp(FOV, V.W / V.H, 0.02, 60), m4.look(eyeOf(), V.cam.t, [0, 1, 0]));
  /** @type {any} */ let VP = null;
  const project = (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ z) => { const m = VP, w = m[3] * x + m[7] * y + m[11] * z + m[15], cx = (m[0] * x + m[4] * y + m[8] * z + m[12]) / w, cy = (m[1] * x + m[5] * y + m[9] * z + m[13]) / w; return [(cx * 0.5 + 0.5) * V.W, (0.5 - cy * 0.5) * V.H, w]; };
  const resetCam = (az = 35, el = 32) => { const b = box(), r = Math.hypot(b.x, b.z, b.y) / 2; V.cam = { az, el, d: Math.max(1.5, r * 3.6), t: [0, b.y * (V.signed ? 0 : 0.25), 0] }; V.dirty = true; };
  const setView = (/** @type {number} */ n) => { if (n === 1) resetCam(0, 89); else if (n === 2) resetCam(0, 0); else if (n === 3) resetCam(90, 0); else resetCam(35, 32); if (n !== 4) { const b = box(); V.cam.d = Math.max(1.5, Math.hypot(b.x, b.z) * 2.2); } V.dirty = true; };

  // ---- data
  /** @typedef {Record<string, any> & { m: Float32Array }} Decoded3d  the /api/map answer with its float payload decoded */
  const decode = (/** @type {Record<string, any>} */ j) => /** @type {Decoded3d} */ ({ ...j, m: b64f(j.data, Float32Array) });
  async function load() {
    const gen = ++V.gen, N = GRID(), [rt0, rt1] = V.rt, [mz0, mz1] = V.mz;
    if (!(rt1 > rt0 && mz1 > mz0 && mz0 > 0)) { msg(T("m3d.err.range")); return; }
    msg(T("m3d.loading"));
    // high resolution: the scan times of this level size the RT rows and tell which rows hold no scan (mappa3d-data.js)
    const sc = hr && V.ref == null ? await (V.sc[V.k] ||= J(`api/scanlist?k=${V.k}&level=${V.lv}`).then((/** @type {{ rt: number[] }} */ r) => r.rt, () => null)) : null; if (gen !== V.gen) return;
    const nrt = Math.min(N, Math.max(2, sc ? scansIn(sc, rt0, rt1) : Math.ceil((rt1 - rt0) / Math.max(scanStep(), 1e-4))));
    const q = `api/map?k=${V.k}&level=${V.lv}&rt0=${rt0}&rt1=${rt1}&mz0=${mz0}&mz1=${mz1}&nrt=${nrt}&nmz=${hr ? N : Math.min(N, Math.max(2, Math.ceil(mz1 - mz0)))}&mzscale=${hr ? "log" : "lin"}${prefs.bg ? "&bg=1" : ""}` +
      (V.ref != null ? `&ref=${V.ref}&norm=${V.norm}&rttol=${MAPPA.diffOpt().rttol}` : "&agg=max");
    let j; try { j = V.pda ? await (await import("./mappa-dad.js")).grid(V, p) : decode(await J(q)); } catch (e_) { const e = /** @type {Lanciato} */ (e_); msg(e && e.message ? I18N.why(e) : T("m3d.err.load")); return; }
    if (gen !== V.gen) return;
    if (j.nrt < 2 || j.nmz < 2) { msg(T("m3d.err.small")); return; }
    V.g = j; V.raw = j.m; V.signed = V.ref != null; V.pts = null; V.held = sc ? holdScans(j.m, j.nrt, j.nmz, sc, rt0, rt1) : 0;
    Q("res").textContent = T("m3d.res", { nrt: j.nrt, nmz: j.nmz }) + (j.log ? " · " + T("m3d.res.log") : "");
    const ti = Q("ti"); ti.max = String(j.nrt - 1); if (V.cur == null || V.cur.i >= j.nrt || V.cur.j >= j.nmz) V.cur = topCell(j.m, j.nmz);
    for (const [k, v, d] of /** @type {[string, number, number][]} */ ([["rt0", V.rt[0], 3], ["rt1", V.rt[1], 3], ["mz0", V.mz[0], hr ? 4 : 3], ["mz1", V.mz[1], hr ? 4 : 3]])) if (document.activeElement !== Q(k)) Q(k).value = String(+v.toFixed(d)); // never over a field being typed in
    msg("");
    if (P.mode === "sticks" && (!hr || V.signed)) { P.mode = "surf"; Q("mode").value = "surf"; }
    Q("mode").querySelector('[value="sticks"]').disabled = !hr || V.signed;
    process(); resetCam(V.cam.az, V.cam.el); readout(); await loadSticks(gen);
  }
  async function loadSticks(/** @type {number} */ gen) {
    if (P.mode !== "sticks" || !hr || V.signed) return;
    try {
      const j = await J(`api/mappunti3d?k=${V.k}&level=${V.lv}&rt0=${V.rt[0]}&rt1=${V.rt[1]}&mz0=${V.mz[0]}&mz1=${V.mz[1]}&max=${STICKS()}`);
      if (gen !== V.gen) return;
      V.pts = { n: j.n, total: j.total, rt: b64f(j.rt, Float32Array), mz: b64f(j.mz, Float64Array), y: b64f(j.inten, Float32Array) };
      uploadSticks();
    } catch (e_) { const e = /** @type {Lanciato} */ (e_); msg(e && e.message ? e.message : T("m3d.err.load")); }
  }
  function msg(/** @type {string} */ t) { let m = main.querySelector(".m3d-msg"); if (!t) { if (m) m.remove(); return; } if (!m) { m = document.createElement("div"); m.className = "m3d-msg"; m.setAttribute("role", "status"); main.appendChild(m); } m.textContent = t; }

  const scaleT = (/** @type {number} */ r) => P.hs === "lin" ? r : P.hs === "log" ? Math.log10(1 + 1000 * r) / 3 : Math.sqrt(r);
  const thr = () => P.thr ?? V.auto ?? clamp((prefs.thr ?? (V.signed ? 0.02 : 0.004)) * V.q995 / V.refv, 1e-6, 0.99);
  function process() {
    const g = V.g, raw = V.raw, n = raw.length, st = Math.max(1, n >> 17), nz = new Float32Array(Math.ceil(n / st));   // raw is a Float32Array: the sample sorts natively, the same values in the same order
    let m = 0; for (let i = 0; i < n; i += st) { const x = Math.abs(raw[i]); if (x > 0) nz[m++] = x; }
    nz.subarray(0, m).sort();
    V.q995 = m ? nz[Math.min(m - 1, Math.floor(m * 0.995))] : 1; let mx = 0; for (let i = 0; i < n; i++) { const x = Math.abs(raw[i]); if (x > mx) mx = x; }
    // high resolution with a carpet of small signals (over 5 % of the cells hold one): the default threshold is their 90th percentile, logged in the read-out tooltip
    V.auto = hr && !V.signed && mx > 0 && m > 0.05 * nz.length ? Math.min(0.5, nz[Math.floor(m * AUTOQ)] / mx) : null;
    V.refv = mx || 1;   // the true maximum, no clipping; the threshold is a fraction of it (default: the old 99.5th-percentile default, converted)
    const Z = new Float32Array(n), th = thr();
    for (let i = 0; i < n; i++) { const x = raw[i], r = Math.min(1, Math.abs(x) / V.refv); Z[i] = r < th ? 0 : (x < 0 ? -1 : 1) * scaleT(r); }
    V.Z = P.sig > 0.05 ? blur(Z, g.nrt, g.nmz, P.sig) : Z;
    let lo = 0, hi = 0; for (let i = 0; i < n; i++) { const z = V.Z[i]; if (z < lo) lo = z; if (z > hi) hi = z; }
    V.zmin = lo; V.zmax = hi || 1;
    Q("thr").value = +(th * 100).toPrecision(2);
    hist(); upload(); V.dirty = true;
  }
  const SLATE = [[206, 214, 225], [150, 166, 186], [96, 117, 143], [53, 74, 100], [24, 38, 58]], slateLut = /** @type {Record<string, Uint8ClampedArray>} */ ({});
  const palData = () => { if (V.signed) return LUT_DIV; const n = palName(); if (n !== "slate") return lutSeq(n); const b = bgCol(), dk = b[0] * 0.3 + b[1] * 0.6 + b[2] * 0.1 < 0.5, k = dk ? "d" : "l"; return slateLut[k] || (slateLut[k] = lut((dk ? SLATE.slice().reverse() : SLATE).map((c, i, a) => [i / (a.length - 1), c]))); };
  function upload() {
    const g = V.g, F = { internal: gl.R32F, format: gl.RED };
    mkTex("h", g.nmz, g.nrt, F, gl.FLOAT, V.Z, gl.NEAREST);
    // the palette changes with the palette choice and with a difference map only: the Z of a new threshold leaves it as it is
    const tab = palData(); if (V.palTab !== tab) { V.palTab = tab; mkTex("pal", 256, 1, { internal: gl.RGBA8, format: gl.RGBA }, gl.UNSIGNED_BYTE, new Uint8Array(tab.buffer.slice(0)), gl.LINEAR); }
    // the colour image of the floor: j upwards = m/z upwards
    const px4 = new Uint8Array(g.nrt * g.nmz * 4);
    for (let i = 0; i < g.nrt; i++) for (let j = 0; j < g.nmz; j++) {
      const z = V.Z[i * g.nmz + j], q = V.signed ? Math.round(127.5 - 127.5 * clamp(z, -1, 1)) : Math.round(clamp(z, 0, 1) * 255), o = (j * g.nrt + i) * 4;
      px4[o] = tab[q * 4]; px4[o + 1] = tab[q * 4 + 1]; px4[o + 2] = tab[q * 4 + 2]; px4[o + 3] = 255;
    }
    mkTex("map", g.nrt, g.nmz, { internal: gl.RGBA8, format: gl.RGBA }, gl.UNSIGNED_BYTE, px4, gl.NEAREST);
    contours();
    if (V.pts) uploadSticks();
    const ti = Q("ti"); ti.max = String(g.nrt - 1);
  }
  function uploadSticks() {
    const pt = V.pts, g = V.g, th = thr(), a = new Float32Array(pt.n * 3); let n = 0;
    const lo = Math.log(V.mz[0]), span = Math.log(V.mz[1] / V.mz[0]);
    for (let i = 0; i < pt.n; i++) {
      a[n * 3] = (pt.rt[i] - V.rt[0]) / (V.rt[1] - V.rt[0]); a[n * 3 + 1] = (Math.log(pt.mz[i]) - lo) / span;
      // background removed: a point is at most as high as its cell is after the removal, so the sticks and the surface tell the same story
      const cell = Math.min(g.nrt - 1, Math.floor(a[n * 3] * g.nrt)) * g.nmz + Math.min(g.nmz - 1, Math.max(0, Math.floor(a[n * 3 + 1] * g.nmz)));
      const r = Math.min(1, (prefs.bg ? Math.min(pt.y[i], V.raw[cell]) : pt.y[i]) / V.refv); if (r < th) continue;
      a[n * 3 + 2] = scaleT(r); n++;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, bufs.stick); gl.bufferData(gl.ARRAY_BUFFER, a.subarray(0, n * 3), gl.STATIC_DRAW); nStick = n; V.dirty = true;
  }
  // marching squares on a coarser grid, 8 levels, drawn flat on the floor
  function contours() {
    const g = V.g, st = Math.max(1, Math.ceil(Math.max(g.nrt, g.nmz) / 256)), nx = Math.ceil(g.nrt / st), ny = Math.ceil(g.nmz / st), seg = [];
    const val = (/** @type {number} */ i, /** @type {number} */ j) => Math.abs(V.Z[Math.min(g.nrt - 1, i * st) * g.nmz + Math.min(g.nmz - 1, j * st)]), tab = palData();
    const L = V.signed ? 6 : 8;
    for (let l = 1; l <= L; l++) {
      const lev = Math.max(l / (L + 1) * Math.max(Math.abs(V.zmin), V.zmax), 1e-6), t = clamp(l / (L + 1), 0, 1), q = Math.round(t * 255), col = V.signed ? [0.1, 0.1, 0.1] : [tab[q * 4] / 255, tab[q * 4 + 1] / 255, tab[q * 4 + 2] / 255];
      const X = (/** @type {number} */ i) => (Math.min(i * st, g.nrt - 1) / (g.nrt - 1) - 0.5), Zc = (/** @type {number} */ j) => (0.5 - Math.min(j * st, g.nmz - 1) / (g.nmz - 1));
      const lerp = (/** @type {number} */ a0, /** @type {number} */ a1) => (lev - a0) / (a1 - a0 || 1e-9);
      for (let i = 0; i < nx - 1; i++) for (let j = 0; j < ny - 1; j++) {
        const v0 = val(i, j), v1 = val(i + 1, j), v2 = val(i + 1, j + 1), v3 = val(i, j + 1), c = (v0 > lev ? 1 : 0) | (v1 > lev ? 2 : 0) | (v2 > lev ? 4 : 0) | (v3 > lev ? 8 : 0);
        if (c === 0 || c === 15) continue;
        const e = [[X(i) + lerp(v0, v1) * (X(i + 1) - X(i)), Zc(j)], [X(i + 1), Zc(j) + lerp(v1, v2) * (Zc(j + 1) - Zc(j))], [X(i) + lerp(v3, v2) * (X(i + 1) - X(i)), Zc(j + 1)], [X(i), Zc(j) + lerp(v0, v3) * (Zc(j + 1) - Zc(j))]];
        /** @type {Record<number, number[][]>} */ const T2 = { 1: [[3, 0]], 2: [[0, 1]], 3: [[3, 1]], 4: [[1, 2]], 5: [[3, 0], [1, 2]], 6: [[0, 2]], 7: [[3, 2]], 8: [[2, 3]], 9: [[0, 2]], 10: [[0, 1], [2, 3]], 11: [[1, 2]], 12: [[1, 3]], 13: [[0, 1]], 14: [[3, 0]] };
        for (const [s0, s1] of T2[c]) seg.push(e[s0][0], 0, e[s0][1], ...col, e[s1][0], 0, e[s1][1], ...col);
      }
    }
    const b = box(), arr = new Float32Array(seg); for (let i = 0; i < arr.length; i += 6) { arr[i] *= b.x; arr[i + 2] *= b.z; }
    V.contRaw = new Float32Array(seg); nCont = arr.length / 6;
    gl.bindBuffer(gl.ARRAY_BUFFER, bufs.cont); gl.bufferData(gl.ARRAY_BUFFER, arr, gl.STATIC_DRAW);
  }
  function hist() {
    // small histogram of |value| / reference (log scale of the ratio), with the threshold
    if (!V.raw) return;
    const c = Q("hist"), r = c.getBoundingClientRect(), d = Math.min(2, devicePixelRatio || 1); c.width = Math.max(10, Math.round((r.width || 280) * d)); c.height = Math.round(46 * d);
    const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")), W = c.width, H = c.height, nb = 64, h = new Float64Array(nb), raw = V.raw;
    for (let i = 0; i < raw.length; i += Math.max(1, raw.length >> 18)) { const x = Math.abs(raw[i]) / V.refv; if (x > 0) h[clamp(Math.floor((Math.log10(Math.min(1, x)) + 6) / 6 * nb), 0, nb - 1)]++; }
    let mx = 1; for (let i = 0; i < nb; i++) mx = Math.max(mx, Math.log1p(h[i])); g.clearRect(0, 0, W, H); g.fillStyle = css("--muted");
    for (let i = 0; i < nb; i++) { const bh = Math.log1p(h[i]) / mx * (H - 4); g.fillRect(i * W / nb + 1, H - bh, W / nb - 1, bh); }
    const th = thr(), xx = clamp((Math.log10(Math.max(th, 1e-6)) + 6) / 6, 0, 1) * W; g.strokeStyle = css("--accent"); g.lineWidth = 2 * d; g.beginPath(); g.moveTo(xx, 0); g.lineTo(xx, H); g.stroke();
  }

  // ---- drawing
  function resize() {
    const r = main.getBoundingClientRect(), d = Math.min(2, devicePixelRatio || 1); V.W = Math.max(50, r.width); V.H = Math.max(50, r.height);
    for (const c of [glc, ovc]) { c.width = Math.round(V.W * d); c.height = Math.round(V.H * d); }
    ov.setTransform(d, 0, 0, d, 0, 0); V.dpr = d; V.dirty = true; hist();
  }
  function frame(scale = 1) {
    if (!V.g || !V.Z) { gl.viewport(0, 0, glc.width, glc.height); { const bg0 = bgCol(); gl.clearColor(bg0[0], bg0[1], bg0[2], 1); }; gl.clear(gl.COLOR_BUFFER_BIT); return; }
    VP = matVP();
    const g = V.g, b = box(), bg = bgCol(), eye = eyeOf();
    gl.viewport(0, 0, glc.width, glc.height); gl.clearColor(bg[0], bg[1], bg[2], 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT); gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); gl.bindVertexArray(vao);
    const bindT = (/** @type {WebGLUniformLocation | null} */ u, /** @type {string} */ id, /** @type {number} */ unit) => { gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, tex[id]); gl.uniform1i(u, unit); };
    const cont = P.mode === "cont", floorMap = P.fl || cont;
    gl.useProgram(PR.floor.p); gl.uniformMatrix4fv(PR.floor.u.uVP, false, VP); gl.uniform3f(PR.floor.u.uBox, b.x, b.y, b.z);
    gl.uniform1f(PR.floor.u.uUse, floorMap ? 1 : 0); gl.uniform4f(PR.floor.u.uCol, bg[0] * 0.93, bg[1] * 0.93, bg[2] * 0.93, 1); bindT(PR.floor.u.uMap, "map", 3); gl.drawArrays(gl.TRIANGLES, 0, 6);
    if (P.mode === "surf") {
      const s = PR.surf; gl.useProgram(s.p); gl.uniformMatrix4fv(s.u.uVP, false, VP); gl.uniform3f(s.u.uBox, b.x, b.y, b.z); gl.uniform2i(s.u.uN, g.nrt, g.nmz);
      gl.uniform1f(s.u.uSigned, V.signed ? 1 : 0); gl.uniform1f(s.u.uLight, P.lt ? 1 : 0); gl.uniform3f(s.u.uEye, eye[0], eye[1], eye[2]);
      bindT(s.u.uH, "h", 0); bindT(s.u.uPal, "pal", 1); gl.drawArrays(gl.TRIANGLES, 0, (g.nrt - 1) * (g.nmz - 1) * 6);
    } else if (P.mode === "sticks" && nStick) {
      const s = PR.stick; gl.useProgram(s.p); gl.uniformMatrix4fv(s.u.uVP, false, VP); gl.uniform3f(s.u.uBox, b.x, b.y, b.z); bindT(s.u.uPal, "pal", 1);
      const loc = gl.getAttribLocation(s.p, "aP"); gl.bindBuffer(gl.ARRAY_BUFFER, bufs.stick); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 3, gl.FLOAT, false, 0, 0); gl.vertexAttribDivisor(loc, 1);
      gl.drawArraysInstanced(gl.LINES, 0, 2, nStick); gl.vertexAttribDivisor(loc, 0); gl.disableVertexAttribArray(loc);
    } else if (P.mode === "fall") {
      const s = PR.row; gl.useProgram(s.p); gl.uniformMatrix4fv(s.u.uVP, false, VP); gl.uniform3f(s.u.uBox, b.x, b.y, b.z); gl.uniform2i(s.u.uN, g.nrt, g.nmz); gl.uniform1f(s.u.uSigned, V.signed ? 1 : 0);
      gl.uniform3f(s.u.uBg, bg[0], bg[1], bg[2]); gl.uniform4f(s.u.uFlat, 0, 0, 0, 0); bindT(s.u.uH, "h", 0); bindT(s.u.uPal, "pal", 1);
      const step = Math.max(1, Math.ceil(g.nrt / 140));
      gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1, 1);
      const rows = Math.ceil(g.nrt / step); gl.uniform1i(s.u.uRow, 0); gl.uniform1i(s.u.uStep, step);
      gl.uniform1i(s.u.uMode, 0); gl.uniform1f(s.u.uLift, 0); gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, g.nmz * 2, rows);
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.uniform1i(s.u.uMode, 1); gl.uniform1f(s.u.uLift, 0.0006); gl.drawArraysInstanced(gl.LINE_STRIP, 0, g.nmz, rows); gl.uniform1i(s.u.uStep, 0);
    } else if (cont && nCont) {
      const s = PR.line; gl.useProgram(s.p); gl.uniformMatrix4fv(s.u.uVP, false, VP); gl.uniform1f(s.u.uA, 1);
      gl.bindBuffer(gl.ARRAY_BUFFER, bufs.cont); const lp = gl.getAttribLocation(s.p, "aP"), lc = gl.getAttribLocation(s.p, "aC");
      gl.enableVertexAttribArray(lp); gl.vertexAttribPointer(lp, 3, gl.FLOAT, false, 24, 0); gl.enableVertexAttribArray(lc); gl.vertexAttribPointer(lc, 3, gl.FLOAT, false, 24, 12);
      gl.drawArrays(gl.LINES, 0, nCont); gl.disableVertexAttribArray(lp); gl.disableVertexAttribArray(lc);
    }
    // the time plane and the spectrum line at that RT
    if (V.plane && V.cur) {
      const i = V.cur.i, x = px(i), y1 = Math.max(b.y * V.zmax, b.y * 0.2) * 1.08, y0 = V.signed ? b.y * V.zmin * 1.08 : 0, h = b.z / 2, ac = css("--accent"), m = /#([0-9a-f]{6})/i.exec(ac), c = m ? [parseInt(m[1].slice(0, 2), 16) / 255, parseInt(m[1].slice(2, 4), 16) / 255, parseInt(m[1].slice(4), 16) / 255] : [0.23, 0.26, 0.31];
      const quad = new Float32Array([x, y0, -h, ...c, x, y0, h, ...c, x, y1, -h, ...c, x, y1, -h, ...c, x, y0, h, ...c, x, y1, h, ...c]);
      const s = PR.line; gl.useProgram(s.p); gl.uniformMatrix4fv(s.u.uVP, false, VP); gl.uniform1f(s.u.uA, 0.2); gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
      gl.bindBuffer(gl.ARRAY_BUFFER, bufs.plane); gl.bufferData(gl.ARRAY_BUFFER, quad, gl.DYNAMIC_DRAW);
      const lp = gl.getAttribLocation(s.p, "aP"), lc = gl.getAttribLocation(s.p, "aC"); gl.enableVertexAttribArray(lp); gl.vertexAttribPointer(lp, 3, gl.FLOAT, false, 24, 0); gl.enableVertexAttribArray(lc); gl.vertexAttribPointer(lc, 3, gl.FLOAT, false, 24, 12);
      gl.drawArrays(gl.TRIANGLES, 0, 6); gl.depthMask(true); gl.disable(gl.BLEND); gl.disableVertexAttribArray(lp); gl.disableVertexAttribArray(lc);
      if (P.mode !== "sticks") {
        const r = PR.row; gl.useProgram(r.p); gl.uniformMatrix4fv(r.u.uVP, false, VP); gl.uniform3f(r.u.uBox, b.x, b.y, b.z); gl.uniform2i(r.u.uN, g.nrt, g.nmz); gl.uniform1f(r.u.uSigned, V.signed ? 1 : 0);
        gl.uniform4f(r.u.uFlat, c[0], c[1], c[2], 1); gl.uniform1i(r.u.uRow, i); gl.uniform1i(r.u.uMode, 1); gl.uniform1f(r.u.uLift, 0.003); gl.disable(gl.DEPTH_TEST);
        bindT(r.u.uH, "h", 0); bindT(r.u.uPal, "pal", 1); gl.drawArrays(gl.LINE_STRIP, 0, g.nmz); gl.enable(gl.DEPTH_TEST);
      }
    }
    gl.bindVertexArray(null);
    overlay(scale);
  }
  const fmtMz = (/** @type {number} */ v) => v.toFixed(hr ? 4 : 1);
  function overlay(scale = 1) {
    const g = V.g, b = box(), c = ov; c.save(); c.setTransform(V.dpr * scale, 0, 0, V.dpr * scale, 0, 0); c.clearRect(0, 0, V.W, V.H);
    const ink = css("--muted"), strong = css("--ink"); c.font = "11px system-ui, sans-serif"; c.fillStyle = ink; c.strokeStyle = ink; c.lineWidth = 1;
    const e = eyeOf(), cw = [[-b.x / 2, -b.z / 2], [b.x / 2, -b.z / 2], [b.x / 2, b.z / 2], [-b.x / 2, b.z / 2]];
    // the floor outline
    c.beginPath(); cw.forEach(([x, z], i) => { const q = project(x, 0, z); i ? c.lineTo(q[0], q[1]) : c.moveTo(q[0], q[1]); }); c.closePath(); c.stroke();
    // axes: RT on the edge nearest the viewer along x, m/z on the nearest edge along z; limited to a few ticks so labels never overlap
    const zn = e[2] > 0 ? b.z / 2 : -b.z / 2, xn = e[0] > 0 ? b.x / 2 : -b.x / 2;
    const lab = (/** @type {string} */ txt, /** @type {number[]} */ q, /** @type {number} */ dx, /** @type {number} */ dy, /** @type {CanvasTextAlign} */ al) => { c.textAlign = al; c.fillStyle = strong; c.fillText(txt, q[0] + dx, q[1] + dy); };
    const inside = (/** @type {number[]} */ ts, /** @type {number} */ lo, /** @type {number} */ hi) => ts.filter(t => t >= lo && t <= hi);
    floorAxis(c, inside(nice(rtAt(0), rtAt(g.nrt - 1), 6), rtAt(0), rtAt(g.nrt - 1)).map(t => { const x = px(iOf(t)); return { txt: String(+t.toFixed(2)), q: project(x, 0, zn), q2: project(x, 0, zn * 1.06) }; }), "RT (min)", project(0, 0, zn), project(0, 0, zn * 1.06), strong);
    floorAxis(c, inside(nice(mzAt(0), mzAt(g.nmz - 1), 6), mzAt(0), mzAt(g.nmz - 1)).map(t => { const z = pz(jOf(t)); return { txt: hr ? String(+t.toFixed(t > 1000 ? 1 : 2)) : String(Math.round(t)), q: project(xn, 0, z), q2: project(xn * 1.06, 0, z) }; }), V.pda ? "nm" : "m/z", project(xn, 0, 0), project(xn * 1.06, 0, 0), strong);
    // the vertical axis, with the intensity of a few heights
    const cx = e[0] > 0 ? -b.x / 2 : b.x / 2, cz = e[2] > 0 ? -b.z / 2 : b.z / 2, top = 1;   // the axis runs up to the maximum, also when smoothing lowers the peaks
    const a0 = project(cx, 0, cz), a1 = project(cx, b.y * top, cz); c.beginPath(); c.moveTo(a0[0], a0[1]); c.lineTo(a1[0], a1[1]); c.stroke();
    const mxv = V.refv, vals = [0, ...nice(0, mxv, 4).filter((/** @type {number} */ t) => t > 0 && t < mxv * 0.9), mxv];
    V.ticks = vals.map(v => ({ v, z: scaleT(v / mxv) })); let lastY = 1e9; for (let k = vals.length - 1; k >= 0; k--) { const { v, z } = V.ticks[k], q = project(cx, b.y * z, cz); if (k < vals.length - 1 && Math.abs(lastY - q[1]) < 24) continue; lastY = q[1]; c.beginPath(); c.moveTo(q[0] - 3, q[1]); c.lineTo(q[0] + 3, q[1]); c.stroke(); lab(v === 0 ? "0" : fmt(v), q, e[0] > 0 ? -6 : 6, 3, e[0] > 0 ? "right" : "left"); }
    // the marked points (the same list as the 2D map) that fall in the region
    try {
      MAPPA.pts(p).forEach((/** @type {Pt3d} */ s, /** @type {number} */ n) => {
        const m = markCell(s); if (!m) return;
        const q = project(px(m.i), m.z * b.y, pz(m.j)), q0 = project(px(m.i), 0, pz(m.j));
        c.strokeStyle = strong; c.beginPath(); c.moveTo(q0[0], q0[1]); c.lineTo(q[0], q[1]); c.stroke(); c.fillStyle = css("--panel"); MAPPA.shapePath(c, MAPPA.grpShape(p, n), q[0], q[1], 8); c.fill(); c.stroke();
        c.fillStyle = strong; c.textAlign = "center"; c.font = "bold 10px system-ui, sans-serif"; c.fillText(String(n + 1), q[0], q[1] + 3.5); c.font = "11px system-ui, sans-serif";
      });
    } catch (err) { /* no points */ }
    // the ray: from the floor to the surface at the cursor
    if (V.cur) {
      const i = V.cur.i, j = V.cur.j, z = V.Z[i * g.nmz + j], q = project(px(i), z * b.y, pz(j)), q0 = project(px(i), 0, pz(j));
      c.strokeStyle = css("--accent"); c.lineWidth = 2; c.beginPath(); c.moveTo(q0[0], q0[1]); c.lineTo(q[0], q[1]); c.stroke();
      c.fillStyle = css("--accent"); c.beginPath(); c.arc(q[0], q[1], 4, 0, 7); c.fill(); c.beginPath(); c.arc(q0[0], q0[1], 3, 0, 7); c.fill();
    }
    c.restore();
  }
  // a marked point sits on the CELL that holds it, at the height of that cell (the grid keeps the maximum per cell, so the marker is on the top of the peak, not on the interpolated slope)
  const markCell = (/** @type {Pt3d} */ s) => { const g = V.g, i = Math.round(iOf(s.rt)), j = Math.round(jOf(s.mz)); return i < 0 || j < 0 || i > g.nrt - 1 || j > g.nmz - 1 ? null : { i, j, z: V.Z[i * g.nmz + j] }; };
  const heightAt = (/** @type {number} */ fi, /** @type {number} */ fj) => {
    const g = V.g, i0 = clamp(Math.floor(fi), 0, g.nrt - 2), j0 = clamp(Math.floor(fj), 0, g.nmz - 2), u = clamp(fi - i0, 0, 1), w = clamp(fj - j0, 0, 1), Z = V.Z, n = g.nmz;
    return (Z[i0 * n + j0] * (1 - u) + Z[(i0 + 1) * n + j0] * u) * (1 - w) + (Z[i0 * n + j0 + 1] * (1 - u) + Z[(i0 + 1) * n + j0 + 1] * u) * w;
  };
  // ---- the mouse ray meets the height grid (CPU)
  function pick(/** @type {number} */ mx, /** @type {number} */ my) {
    if (!V.g) return null;
    const b = box(), g = V.g, e = eyeOf(), c = V.cam, f = norm3(sub3(c.t, e)), r = norm3(cross3(f, [0, 1, 0])), u = cross3(r, f), th = Math.tan(FOV / 2), asp = V.W / V.H;
    const nx = (mx / V.W) * 2 - 1, ny = 1 - (my / V.H) * 2, d = norm3([f[0] + r[0] * nx * th * asp + u[0] * ny * th, f[1] + r[1] * nx * th * asp + u[1] * ny * th, f[2] + r[2] * nx * th * asp + u[2] * ny * th]);
    const lo = [-b.x / 2, V.signed ? b.y * V.zmin - 0.01 : -0.01, -b.z / 2], hi = [b.x / 2, b.y * Math.max(V.zmax, 0.05) + 0.01, b.z / 2];
    let t0 = 0, t1 = 1e9;
    for (let k = 0; k < 3; k++) {
      if (Math.abs(d[k]) < 1e-9) { if (e[k] < lo[k] || e[k] > hi[k]) return null; continue; }
      let a = (lo[k] - e[k]) / d[k], bb = (hi[k] - e[k]) / d[k]; if (a > bb) [a, bb] = [bb, a]; t0 = Math.max(t0, a); t1 = Math.min(t1, bb); if (t0 > t1) return null;
    }
    const ns = clamp(2 * (g.nrt + g.nmz), 200, 3000), dt = (t1 - t0) / ns;
    const fo = (/** @type {number} */ t) => { const x = e[0] + d[0] * t, z = e[2] + d[2] * t, fi = (x / b.x + 0.5) * (g.nrt - 1), fj = (0.5 - z / b.z) * (g.nmz - 1); return [fi, fj, e[1] + d[1] * t - heightAt(fi, fj) * b.y]; };
    let prev = fo(t0), /** @type {any} */ hit = null;
    for (let s = 1; s <= ns; s++) {
      const t = t0 + s * dt, cu = fo(t);
      if ((prev[2] > 0) !== (cu[2] > 0)) { let a = t - dt, bq = t; for (let k = 0; k < 12; k++) { const m = (a + bq) / 2, fm = fo(m); if ((fm[2] > 0) === (prev[2] > 0)) a = m; else bq = m; } hit = fo(bq); break; }
      prev = cu;
    }
    if (!hit && Math.abs(d[1]) > 1e-9) { const t = -e[1] / d[1]; if (t > 0) { const x = e[0] + d[0] * t, z = e[2] + d[2] * t; if (Math.abs(x) <= b.x / 2 && Math.abs(z) <= b.z / 2) hit = [(x / b.x + 0.5) * (g.nrt - 1), (0.5 - z / b.z) * (g.nmz - 1), 0]; } }
    return hit ? { i: clamp(Math.round(hit[0]), 0, g.nrt - 1), j: clamp(Math.round(hit[1]), 0, g.nmz - 1), fi: hit[0], fj: hit[1] } : null;
  }

  // ---- read-out and the two small plots
  function readout() {
    if (!V.cur || !V.g) { rd.textContent = ""; return; }
    const g = V.g, { i, j } = V.cur, v = V.raw[i * g.nmz + j], rt = rtAt(i), mz = mzAt(j);
    const cell = !hr && !V.pda && g.dmz >= 0.9 ? T("m3d.read.nom", { n: Math.round(g.mz0 + j * g.dmz + 0.2) }) : "";
    rd.textContent = (V.lock ? T("mappa.read.locked") + " · " : "") + `${f.label}${V.ref != null ? " − " + (E.files[V.ref] || {}).label : ""} · RT ${rt.toFixed(2)} min · ${V.pda ? "nm" : "m/z"} ${fmtMz(mz)}${cell ? " (" + cell + ")" : ""} · ${T("mappa.read.int")} ${(V.signed && v > 0 ? "+" : "") + fmt(v)}` + ASSE.tag();
    const auto = [P.bg == null && prefs.bg ? T("m3d.auto.bg") : "", V.held ? T("m3d.auto.hold", { n: V.held }) : "", P.thr == null && V.auto != null ? T("m3d.auto.thr") : "", P.pal == null && palName() === "slate" ? T("m3d.auto.pal") : ""].filter(Boolean); rd.title = T("m3d.read.ref", { v: fmt(V.refv) }) + (auto.length ? " · " + T("m3d.read.auto", { l: auto.join(", ") }) : "");
    Q("ti").value = String(i); Q("tt").textContent = `RT ${rt.toFixed(2)}`;
    mini();
  }
  function mini() {
    const g = V.g, { i, j } = V.cur, col = new Float32Array(g.nrt), row = V.raw.subarray(i * g.nmz, (i + 1) * g.nmz);
    for (let a = 0; a < g.nrt; a++) col[a] = V.raw[a * g.nmz + j];
    plot(xicc, null, col, i, T(V.pda ? "m3d.xic.uv" : "m3d.xic", { mz: fmtMz(mzAt(j)) }), [rtAt(0).toFixed(1), rtAt(g.nrt - 1).toFixed(1)]);
    plot(spcc, null, row, j, T(V.pda ? "m3d.spc.uv" : "m3d.spc", { rt: rtAt(i).toFixed(2) }), [fmtMz(mzAt(0)), fmtMz(mzAt(g.nmz - 1))]);
  }

  // ---- interaction
  const setCur = (/** @type {number} */ i, /** @type {number} */ j) => { const g = V.g; if (!g) return; i = clamp(i, 0, g.nrt - 1); j = clamp(j, 0, g.nmz - 1); if (V.cur && V.cur.i === i && V.cur.j === j) return; V.cur = { i, j }; readout(); V.dirty = true; };
  const ptrs = new Map();
  /** @type {Record<string, any> | null} */
  let drag = null; let moved = 0, lastPinch = 0, lpT = 0, lpDone = false;
  glc.addEventListener("pointerdown", (/** @type {PointerEvent} */ e) => {
    glc.setPointerCapture(e.pointerId); ptrs.set(e.pointerId, { x: e.offsetX, y: e.offsetY }); moved = 0;
    drag = { x: e.offsetX, y: e.offsetY, g: ASSE.gest(true), ox: 0, oy: 0, pan: e.shiftKey || e.button === 2 || e.button === 1 }; if (ptrs.size === 2) lastPinch = 0; glc.focus({ preventScroll: true });
    clearTimeout(lpT); lpDone = false;
    // long press = the menu
    if (e.pointerType !== "mouse" && ptrs.size === 1) { const at = { x: e.offsetX, y: e.offsetY, cx: e.clientX, cy: e.clientY }; lpT = setTimeout(() => { if (ptrs.size === 1 && moved < 8) { lpDone = true; openMenu({ ...at, lp: true }); } }, 550); }
  });
  /** @type {number[] | null} */ let hov = null; let hovRaf = 0;
  function hoverPick() { hovRaf = 0; if (!alive || V.lock || !hov) return; const h = pick(hov[0], hov[1]); if (h) setCur(h.i, h.j); }
  glc.addEventListener("pointermove", (/** @type {PointerEvent} */ e) => {
    const q = ptrs.get(e.pointerId);
    // locked: the cursor stays
    if (!q) { if (V.lock) return; hov = [e.offsetX, e.offsetY]; hovRaf ||= FRAME.next(hoverPick); return; }   // the ray is cast once per frame, at the last position
    const dx = e.offsetX - q.x, dy = e.offsetY - q.y; q.x = e.offsetX; q.y = e.offsetY; moved += Math.abs(dx) + Math.abs(dy);
    if (ptrs.size === 2) {                                  // two fingers: move, and pinch = zoom
      const [A, B] = [...ptrs.values()], dist = Math.hypot(A.x - B.x, A.y - B.y); if (lastPinch) V.cam.d = clamp(V.cam.d * lastPinch / dist, 0.2, 12); lastPinch = dist; panBy(dx / 2, dy / 2); V.dirty = true; return;
    }
    if (drag && drag.pan) { drag.ox += dx; drag.oy += dy; const c = ASSE.clip(drag.g, e, dx, dy, drag.ox, drag.oy); panBy(c.dx, c.dy); } else { V.cam.az -= dx * 0.4; V.cam.el = clamp(V.cam.el + dy * 0.4, -89, 89); }
    V.dirty = true;
  });
  const up = (/** @type {PointerEvent} */ e) => {
    const had = ptrs.delete(e.pointerId); if (!had) return; lastPinch = 0; clearTimeout(lpT);
    if (moved < 5 && ptrs.size === 0 && e.type === "pointerup" && !lpDone) {
      // a click that does not move = fix the point
      if (e.button === 0) click(e);
      // a right click that does not move = the menu (a drag moves the view)
      else if (e.button === 2) openMenu({ x: e.offsetX, y: e.offsetY, cx: e.clientX, cy: e.clientY });
    }
    drag = null;
  };
  glc.addEventListener("pointerup", up); glc.addEventListener("pointercancel", up);
  glc.addEventListener("contextmenu", (/** @type {Event} */ e) => e.preventDefault());
  function panBy(/** @type {number} */ dx, /** @type {number} */ dy) {
    const e = eyeOf(), c = V.cam, f = norm3(sub3(c.t, e)), r = norm3(cross3(f, [0, 1, 0])), u = cross3(r, f), k = 2 * c.d * Math.tan(FOV / 2) / V.H;
    for (let a = 0; a < 3; a++) c.t[a] += (-dx * r[a] + dy * u[a]) * k;
  }
  glc.addEventListener("wheel", (/** @type {WheelEvent} */ e) => { e.preventDefault(); V.cam.d = clamp(V.cam.d * Math.exp(e.deltaY * 0.0012), 0.2, 12); V.dirty = true; }, { passive: false });
  function click(/** @type {MouseEvent} */ e) {
    const h = pick(e.offsetX, e.offsetY); if (!h) return; setCur(h.i, h.j);
    // as in 2D: a click only fixes the point; «Mark» adds it to the list
    if (!MAPPA.st(p).mark) return;
    MAPPA.addPointAt(p, rtAt(h.i), mzAt(h.j), V.g.log ? mzAt(h.j) * V.g.dlog : V.g.dmz).then(() => { V.dirty = true; });
  }
  glc.addEventListener("dblclick", (/** @type {MouseEvent} */ e) => {
    const h = pick(e.offsetX, e.offsetY); if (!h) return;
    const g = V.g, b = box(); let near = -1, bd = 14 * 14;
    try { MAPPA.pts(p).forEach((/** @type {Pt3d} */ s, /** @type {number} */ n) => { const m = markCell(s); if (!m) return; const q = project(px(m.i), m.z * b.y, pz(m.j)), d2 = (q[0] - e.offsetX) ** 2 + (q[1] - e.offsetY) ** 2; if (d2 < bd) { bd = d2; near = n; } }); } catch (err) { /* none */ }
    if (near >= 0) { const s = MAPPA.pts(p)[near]; close(); MAPPA.spectrumAt(p, s.rt); return; }
    close(); MAPPA.spectrumAt(p, rtAt(h.i));       // double click = the spectrum of that point
  });
  const stepCur = (/** @type {number} */ di, /** @type {number} */ dj) => { if (!V.cur) return; V.plane = true; dlg.querySelector('[data-m="pl"]').checked = true; setCur(V.cur.i + di, V.cur.j + dj); };
  dlg.addEventListener("keydown", e => {
    if (/** @type {any} */ (e.target).matches("input[type=text],input.mzf,select") ) return;
    const k = e.key; let used = true;
    if (ASSE.key(e)) { e.preventDefault(); readout(); return; }
    // the locked axis keeps the other one still
    if (ASSE.fix === "x" ? k === "ArrowUp" || k === "ArrowDown" : ASSE.fix === "y" && (k === "ArrowLeft" || k === "ArrowRight")) { e.preventDefault(); return; }
    if (k === "ArrowLeft") stepCur(-1, 0); else if (k === "ArrowRight") stepCur(1, 0); else if (k === "ArrowUp") stepCur(0, 1); else if (k === "ArrowDown") stepCur(0, -1);
    else if (k === "+" || k === "=") V.cam.d = clamp(V.cam.d * 0.85, 0.2, 12); else if (k === "-" || k === "_") V.cam.d = clamp(V.cam.d / 0.85, 0.2, 12);
    else if (k >= "1" && k <= "4") setView(+k); else if (k === "r" || k === "R") reset();
    else if (k === "l" || k === "L") toggleLock(); else if (k === "?") MAPPA.help("3d");
    else if (k === "ContextMenu" || (k === "F10" && e.shiftKey)) { const r = glc.getBoundingClientRect(); openMenu({ cur: true, cx: r.left + r.width / 2, cy: r.top + r.height / 2, kbd: true }); }
    else used = false;
    if (used) { e.preventDefault(); V.dirty = true; }
  });
  function reset() { Object.assign(P, { ex: 1, asp: DEF.asp }); Q("ex").value = 1; Q("asp").value = DEF.asp; P.sig = hr ? 0 : 1; Q("sig").value = P.sig; V.rt = [a.x0, a.x1]; V.mz = [a.y0, a.y1]; resetCam(35, 32); savePrefs(); load(); }

  // ---- navigation: the commands, the menu and the bar are the ones of the 2D map (actions of azioni.js registered by mappa.js)
  const cellOf = (/** @type {{ i: number, j: number } | null} */ h) => h && { rt: rtAt(h.i), mz: mzAt(h.j), v: V.raw[h.i * V.g.nmz + h.j] };
  const ctxEl = () => document.getElementById("ctx");
  /** @param {{ i: number, j: number } | null} hit */
  function ad3(hit) {
    return {
      view: "map3d", kind: "3d", p, k: V.k, pt: () => cellOf(V.lock ? V.cur : hit || V.cur), locked: () => V.lock, toggleLock,
      resetAll: () => { resetCam(35, 32); },
      camera: (/** @type {number} */ n) => setView(n), zoomBy: (/** @type {number} */ f) => { V.cam.d = clamp(V.cam.d * f, 0.2, 12); V.dirty = true; },
      // the menu must live inside the modal dialog to be seen and used
      host: () => dlg.appendChild(/** @type {any} */ (ctxEl())),
      // the XIC and the spectrum appear in the panels of the page
      after: () => { close(); }
    };
  }
  function toggleLock() { V.lock = !V.lock; MAPPA.lockBtn(navBar, V.lock); readout(); }
  /** @param {{ cur?: boolean, x?: number, y?: number, cx: number, cy: number, kbd?: boolean, lp?: boolean }} at */
  function openMenu(at) {
    const hit = at.cur ? null : pick(/** @type {number} */ (at.x), /** @type {number} */ (at.y));
    if (hit && !V.lock) setCur(hit.i, hit.j);
    MAPPA.showMenu(ad3(hit), { preventDefault() {}, clientX: at.cx, clientY: at.cy, kbd: !!at.kbd, lp: !!at.lp });
  }
  const navBar = MAPPA.barFor(() => ad3(null), "3d"); dlg.querySelector(".m3d-top").after(navBar);
  // Esc closes the menu first, not the viewer
  dlg.addEventListener("keydown", e => { const c = ctxEl(); if (e.key === "Escape" && c && !c.hidden && dlg.contains(c)) { e.preventDefault(); e.stopPropagation(); c.hidden = true; glc.focus({ preventScroll: true }); } }, true);
  dlg.addEventListener("cancel", e => { const c = ctxEl(); if (c && !c.hidden && dlg.contains(c)) { e.preventDefault(); c.hidden = true; } });

  // ---- sidebar
  /** @param {string} k @param {string} ev @param {(e: MouseEvent & { target: Ctl3d }) => void} fn */
  const on = (k, ev, fn) => Q(k).addEventListener(ev, /** @type {EventListener} */ (fn));
  const more = /** @type {HTMLDetailsElement} */ (dlg.querySelector("[data-m=more]")); more.addEventListener("toggle", () => { P.more = more.open; savePrefs(); });
  on("close", "click", () => close()); on("tog", "click", () => { dlg.classList.toggle("hid"); P.side = !dlg.classList.contains("hid"); savePrefs(); resize(); });
  on("file", "change", e => { V.k = +e.target.value; if (V.ref === V.k) { V.ref = null; Q("ref").value = ""; } load(); });
  on("ref", "change", e => { V.ref = e.target.value === "" ? null : +e.target.value; if (V.ref != null && P.mode === "sticks") { P.mode = "surf"; Q("mode").value = "surf"; } load(); });
  on("norm", "change", e => { V.norm = e.target.value; if (V.ref != null) load(); });
  const rangeIn = () => { const r0 = num(Q("rt0")), r1 = num(Q("rt1")), m0 = num(Q("mz0")), m1 = num(Q("mz1")); if (r0 != null && r1 != null && r1 > r0 && m0 != null && m1 != null && m1 > m0 && m0 > 0) { V.rt = [r0, r1]; V.mz = [m0, m1]; load(); } else msg(T("m3d.err.range")); };
  on("apply", "click", rangeIn); ["rt0", "rt1", "mz0", "mz1"].forEach(k => on(k, "change", rangeIn));
  on("sync", "click", () => { const b2 = p._a; if (!b2) return; V.rt = [b2.x0, b2.x1]; V.mz = [b2.y0, b2.y1]; load(); });
  on("mode", "change", e => { P.mode = e.target.value; savePrefs(); if (P.mode === "sticks" && !V.pts) loadSticks(V.gen); V.dirty = true; });
  on("hs", "change", e => { P.hs = e.target.value; savePrefs(); process(); });
  on("ex", "input", e => { P.ex = +e.target.value; savePrefs(); contours(); V.dirty = true; });
  on("asp", "input", e => { P.asp = +e.target.value; savePrefs(); contours(); V.dirty = true; });
  on("pal", "change", e => { P.pal = e.target.value; savePrefs(); upload(); V.dirty = true; });
  on("lt", "change", e => { P.lt = e.target.checked; savePrefs(); V.dirty = true; });
  on("fl", "change", e => { P.fl = e.target.checked; savePrefs(); V.dirty = true; });
  on("pl", "change", e => { V.plane = e.target.checked; V.dirty = true; });
  on("thr", "change", e => { const v = num(e.target); if (v != null && v >= 0 && v < 100) { P.thr = v / 100; savePrefs(); process(); if (V.pts) uploadSticks(); } });
  on("bg", "change", e => { P.bg = prefs.bg = e.target.checked; savePrefs(); load(); });
  on("sig", "input", e => { P.sig = +e.target.value; savePrefs(); process(); });
  on("hist", "click", e => { const r = e.target.getBoundingClientRect(), t = Math.pow(10, (e.clientX - r.left) / r.width * 6 - 6); P.thr = +Math.min(0.99, t).toPrecision(2); savePrefs(); process(); if (V.pts) uploadSticks(); });
  [1, 2, 3, 4].forEach(n => on("v" + n, "click", () => setView(n))); on("reset", "click", reset);
  on("ti", "input", e => { V.plane = true; dlg.querySelector('[data-m="pl"]').checked = true; if (V.cur) setCur(+e.target.value, V.cur.j); });
  const playBtn = Q("play");
  if (REDUCED()) { playBtn.hidden = true; }
  const stop = () => { if (V.playing) { FRAME.cancel(V.playing); V.playing = 0; } playBtn.innerHTML = "&#9654;"; playBtn.setAttribute("aria-label", T("m3d.play")); };
  on("play", "click", () => {
    if (V.playing) { stop(); return; }
    V.plane = true; dlg.querySelector('[data-m="pl"]').checked = true; playBtn.innerHTML = "&#10074;&#10074;"; playBtn.setAttribute("aria-label", T("m3d.pause"));
    let t0 = performance.now(), i0 = V.cur ? V.cur.i : 0; const dur = 12000;
    const tick = (/** @type {number} */ t) => { const g = V.g; if (!g) return; const i = Math.min(g.nrt - 1, i0 + Math.round((t - t0) / dur * g.nrt)); setCur(i, V.cur.j); if (i >= g.nrt - 1) { stop(); return; } V.playing = FRAME.next(tick); };
    V.playing = FRAME.next(tick);
  });
  on("png", "click", () => exportPng());
  function exportPng() {
    if (!V.g) return; const d = V.dpr, s = pngScale(V.W, V.H, d);
    const w0 = glc.width, h0 = glc.height;
    glc.width = Math.round(V.W * d * s); glc.height = Math.round(V.H * d * s); ovc.width = glc.width; ovc.height = glc.height;
    frame(s);
    const out = document.createElement("canvas"); out.width = glc.width; out.height = glc.height; const o = /** @type {CanvasRenderingContext2D} */ (out.getContext("2d")); o.drawImage(glc, 0, 0); o.drawImage(ovc, 0, 0);
    glc.width = w0; glc.height = h0; ovc.width = w0; ovc.height = h0; ov.setTransform(d, 0, 0, d, 0, 0); V.dirty = true;
    out.toBlob(bl => { saveBlob(bl, `${f.label}_3d.png`); }, "image/png");
  }

  // ---- life cycle
  let raf = 0, alive = true;
  const loop = () => { if (!alive) return; if (V.dirty) { V.dirty = false; frame(); } raf = FRAME.next(loop); };
  let offRo = () => {};
  function close() { if (dlg.open) dlg.close(); }
  dlg.addEventListener("close", () => {
    alive = false; stop(); FRAME.cancel(raf); FRAME.cancel(hovRaf); offRo(); const ext = gl.getExtension("WEBGL_lose_context"); if (ext) ext.loseContext(); { const c = ctxEl(); if (c && dlg.contains(c)) document.body.appendChild(c); } dlg.remove();
    try { draw(p); } catch (e) { /* the panel is gone */ }
    if (opener && opener.isConnected) opener.focus();
  });
  // for the tests
  window.__m3d = { V, P, ptrs, markCell, setView, pick, project: (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ z) => project(x, y, z), box, rtAt, mzAt, px, pz, heightAt, frame, close };
  dlg.showModal(); resize(); offRo = FRAME.ro(main, () => resize()); glc.focus({ preventScroll: true });
  load().then(() => { raf = FRAME.next(loop); });
}
