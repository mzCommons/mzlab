// @ts-check
// Picture of the Reactivity tab (docs/agenti/reactivity.md) from a `fukui-view/1`: the density of f+, f- or f0 seen from above, or a disc with the value of every
// atom, under the bonds of the 3D shape. One colour scale for the three indices (ColorBrewer PuOr: purple below zero, orange above, white at zero), so they can be
// compared. The coordinates and the numbers are those of the engine: here they are only drawn.

/** @typedef {{ i: number, el: string, x: number, y: number, z: number, q: number, f_plus: number, f_zero: number, f_minus: number }} Atom */
/** @typedef {{ unit: string, step: number, nx: number, ny: number, x0: number, y0: number, f_plus: number[], f_minus: number[] }} DensityMap */
/** @typedef {{ schema: string, engine: string, method: string, solvent: string, geometry: string, conformers: number, open_stereo: number, atoms: Atom[], bonds: [number, number, number][], energy_eh: [number, number, number], map: DensityMap }} View */
/** @typedef {"f_minus" | "f_plus" | "f_zero"} Index */
/** @typedef {"density" | "atoms"} Mode */

export const INDICES = /** @type {const} */ (["f_minus", "f_plus", "f_zero"]);
/** the sign as a character, never only as a colour @param {number} v @param {number} n */
export const signed = (v, n) => { const t = Math.abs(v).toFixed(n); return (v < 0 && Number(t) ? "\u2212" : "") + t; };
const esc = (/** @type {string} */ s) => s.replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c] || c);
const INK = "#1c2733", HETERO = new Set(["N", "O", "S", "P", "F", "Cl", "Br", "I", "Si"]);
const UP = [[255, 255, 255], [254, 224, 182], [253, 184, 99], [224, 130, 20], [179, 88, 6], [127, 59, 8]];
const DOWN = [[255, 255, 255], [216, 218, 235], [178, 171, 210], [128, 115, 172], [84, 39, 136], [45, 0, 75]];

/** @param {number} t share of the top of the scale, -1 to 1 @returns {number[]} red, green, blue */
export function ramp(t) {
  const P = t < 0 ? DOWN : UP, x = Math.min(1, Math.abs(t)) * 5, i = Math.min(4, Math.floor(x));
  return P[i].map((a, k) => Math.round(a + (P[i + 1][k] - a) * (x - i)));
}
const rgb = (/** @type {number} */ t) => `rgb(${ramp(t).join(",")})`;

/** The numbers of one index on the grid; f0 is the mean of the other two. @param {View} v @param {Index} k */
const grid = (v, k) => (k === "f_zero" ? v.map.f_plus.map((p, i) => (p + v.map.f_minus[i]) / 2) : v.map[k]);

/** Ends of the scale shared by the three indices; the part below zero is at least a quarter of the part above. @param {View} v @param {Mode} mode */
export function scaleOf(v, mode) {
  const all = mode === "density" ? [v.map.f_plus, v.map.f_minus] : [v.atoms.map(a => a.f_plus), v.atoms.map(a => a.f_minus)];
  let top = 1e-9, low = 0;
  for (const list of all) for (const x of list) { if (x > top) top = x; if (x < low) low = x; }
  return { top, low: Math.max(top / 4, -low) };
}

/** The heavy atoms with the highest values. @param {View} v @param {Index} k */
export const highest = (v, k) => v.atoms.filter(a => a.el !== "H").sort((a, b) => b[k] - a[k]).slice(0, 3);

/** Two heavy atoms that cover each other in the picture: the molecule is not flat. @param {View} v */
export function covered(v) {
  const h = v.atoms.filter(a => a.el !== "H");
  return h.some((a, i) => h.slice(i + 1).some(b => Math.hypot(a.x - b.x, a.y - b.y) < 0.6));
}

/** Where each pixel falls on the grid (nearest edge kept outside it) and the weights of its four grid points: a cubic curve through them, so that no grid shows in a large picture.
 *  @param {number} n pixels @param {number} size grid points @param {(i: number) => number} at place of a pixel in grid steps */
function weights(n, size, at) {
  const P = new Int32Array(4 * n), W = new Float64Array(4 * n);
  for (let i = 0; i < n; i++) {
    const x = Math.max(0, Math.min(size - 1, at(i))), a = Math.floor(x), t = x - a;
    [((2 - t) * t - 1) * t / 2, ((3 * t - 5) * t * t + 2) / 2, ((4 - 3 * t) * t + 1) * t / 2, (t - 1) * t * t / 2]
      .forEach((c, m) => { P[4 * i + m] = Math.max(0, Math.min(size - 1, a + m - 1)); W[4 * i + m] = c; });
  }
  return { P, W };
}

/** The density as a PNG data address, three pixels per unit of the drawing. @param {View} v @param {Index} k @param {number} top @param {number} w @param {number} h
 *  @param {number} left @param {number} up @param {number} sc */
function paint(v, k, top, w, h, left, up, sc) {
  const c = document.createElement("canvas"), r = 3, Z = grid(v, k), { nx, ny, x0, y0, step } = v.map;
  c.width = w * r; c.height = h * r;
  const X = weights(c.width, nx, i => (left + i / r / sc - x0) / step), Y = weights(c.height, ny, j => (up - j / r / sc - y0) / step), row = new Float64Array(nx);
  const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")), I = g.createImageData(c.width, c.height);
  for (let j = 0, o = 0; j < c.height; j++) {
    row.fill(0);
    for (let m = 4 * j; m < 4 * j + 4; m++) for (let a = 0, q = Y.P[m] * nx; a < nx; a++) row[a] += Y.W[m] * Z[q + a];
    for (let i = 0; i < c.width; i++, o += 4) {
      let z = 0;
      for (let m = 4 * i; m < 4 * i + 4; m++) z += X.W[m] * row[X.P[m]];
      const p = ramp(z / top);
      I.data[o] = p[0]; I.data[o + 1] = p[1]; I.data[o + 2] = p[2]; I.data[o + 3] = 255;
    }
  }
  g.putImageData(I, 0, 0);
  return c.toDataURL();
}

/** Free places for the values of the atoms: around each disc the direction farthest from discs, bonds and values already placed; a value without room is left out
 *  (it stays in the CSV). @param {{ x: number, y: number, r: number, t: string }[]} discs @param {number[][]} lines @param {number} w @param {number} h @param {number} fs */
export function placeValues(discs, lines, w, h, fs) {
  /** @type {({ x: number, y: number } | null)[]} */ const out = [];
  const boxes = /** @type {number[][]} */ ([]), hits = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
  for (const d of discs) {
    const tw = d.t.length * fs * 0.56, dist = d.r + 3;
    let best = -1, at = null, box = /** @type {number[]} */ ([]);
    for (let s = 0; s < 24; s++) {
      const a = s * Math.PI / 12, x = d.x + Math.cos(a) * (dist + tw / 2), y = d.y + Math.sin(a) * (dist + fs * 0.5), b = [x - tw / 2, y - fs * 0.5, x + tw / 2, y + fs * 0.5];
      if (b[0] < 1 || b[1] < 1 || b[2] > w - 1 || b[3] > h - 1 || boxes.some(o => hits(b, o))) continue;
      const far = (/** @type {number} */ px, /** @type {number} */ py) => Math.hypot(Math.max(b[0] - px, 0, px - b[2]), Math.max(b[1] - py, 0, py - b[3]));
      let room = Infinity;
      for (const o of discs) if (o !== d) room = Math.min(room, far(o.x, o.y) - o.r);
      for (const [x1, y1, x2, y2] of lines) for (let u = 0; u <= 8; u++) room = Math.min(room, far(x1 + (x2 - x1) * u / 8, y1 + (y2 - y1) * u / 8) - 0.5);
      if (room > best) { best = room; at = { x, y }; box = b; }
    }
    if (at) boxes.push(box);
    out.push(at);
  }
  return out;
}

/**
 * The picture as SVG text, `w` units wide, on white (it is also the exported image).
 * @param {View} v @param {Index} k @param {Mode} mode @param {{ w?: number, label: string, bar?: string, note?: string }} o `label`: text for a screen reader;
 *  `bar`: title above the picture and the colour scale under it (the export); `note`: line under the scale
 */
export function pictureSvg(v, k, mode, o) {
  const w = o.w || 304, A = v.atoms, pad = 1.15, sc0 = { x: A.map(a => a.x), y: A.map(a => a.y) }, S = scaleOf(v, mode);
  let left = minOf(sc0.x) - pad, up = maxOf(sc0.y) + pad, wide = maxOf(sc0.x) + pad - left, high = up - minOf(sc0.y) + pad;
  if (wide < 7) { left -= (7 - wide) / 2; wide = 7; }                       // a small molecule is not blown up to the whole width
  if (high < wide * 0.4) { up += (wide * 0.4 - high) / 2; high = wide * 0.4; }
  const sc = w / wide, h = Math.round(high * sc), fs = Math.max(7, Math.min(12.5, sc * 0.5)), n1 = (/** @type {number} */ x) => +x.toFixed(1);
  const P = A.map(a => ({ x: (a.x - left) * sc, y: (up - a.y) * sc })), top3 = new Set(highest(v, k).map(a => a.i));
  const near = A.map(() => /** @type {number[]} */ ([]));
  for (const [a, b] of v.bonds) { near[a].push(b); near[b].push(a); }
  const onHetero = (/** @type {number} */ i) => A[i].el === "H" && near[i].some(j => A[j].el === "N" || A[j].el === "O");
  const named = A.map((a, i) => (a.el === "H" ? onHetero(i) || A.length < 4 : HETERO.has(a.el) || (mode === "density" && top3.has(i)) || near[i].every(j => A[j].el === "H")));
  const shown = A.map((a, i) => a.el !== "H" || named[i]);
  let body = "";
  if (mode === "density") body += `<image href="${paint(v, k, S.top, w, h, left, up, sc)}" width="${w}" height="${h}"/>`;
  const size = (/** @type {number} */ f) => sc * (0.13 + 0.42 * Math.sqrt(Math.abs(f) / S.top));
  if (mode === "atoms") for (const a of [...A].sort((x, y) => x.z - y.z)) if (a.el !== "H")
    body += `<circle cx="${n1(P[a.i].x)}" cy="${n1(P[a.i].y)}" r="${n1(size(a[k]))}" fill="${rgb(a[k] / S.top)}"${a[k] < 0 ? ' stroke="#542788"' : ""}/>`;
  let lines = ""; const segs = /** @type {number[][]} */ ([]);
  for (const [a, b, order] of v.bonds) {
    if (!shown[a] || !shown[b]) continue;
    const p = P[a], q = P[b], dx = q.x - p.x, dy = q.y - p.y, L = Math.hypot(dx, dy);
    if (L < 1) continue;
    const s = Math.min(0.45, named[a] ? fs * 0.66 / L : 0), t = 1 - Math.min(0.45, named[b] ? fs * 0.66 / L : 0), gap = Math.min(1.8, sc * 0.07);
    const ln = (/** @type {number} */ off, /** @type {number} */ f, /** @type {number} */ g, dash = false) => {
      const c = [p.x + dx * f - dy / L * off, p.y + dy * f + dx / L * off, p.x + dx * g - dy / L * off, p.y + dy * g + dx / L * off].map(n1);
      lines += `<line x1="${c[0]}" y1="${c[1]}" x2="${c[2]}" y2="${c[3]}"${dash ? ' stroke-dasharray="3 2.5"' : ""}/>`;
    };
    segs.push([p.x, p.y, q.x, q.y]);
    if (order === 2) { ln(-gap, s, t); ln(gap, s, t); }
    else if (order === 3) { ln(-1.7 * gap, s, t); ln(0, s, t); ln(1.7 * gap, s, t); }
    else if (order === 4) {                                                  // the dashed line goes to the side of the ring: where the other aromatic neighbours are
      let side = 0;
      for (const [x, y, r] of v.bonds) if (r === 4 && (x === a || y === a || x === b || y === b)) for (const j of [x, y]) if (j !== a && j !== b) side += Math.sign((P[j].x - p.x) * -dy + (P[j].y - p.y) * dx);
      ln(0, s, t); ln((side < 0 ? -2.2 : 2.2) * gap, Math.max(s, 0.14), Math.min(t, 0.86), true);
    } else ln(0, s, t);
  }
  let text = "";
  const put = (/** @type {number} */ x, /** @type {number} */ y, /** @type {string} */ t, /** @type {number} */ f, bold = false) => {
    text += `<text x="${n1(x)}" y="${n1(y)}" text-anchor="middle" font-size="${n1(f)}"${bold ? ' font-weight="600"' : ""} stroke="#fff" stroke-width="${n1(f * 0.21)}" stroke-linejoin="round" paint-order="stroke">${t}</text>`; };
  A.forEach((a, i) => { if (named[i]) put(P[i].x, P[i].y + fs * 0.35, esc(a.el) + (mode === "density" && a.el !== "H" ? `<tspan font-size="${n1(fs * 0.72)}" dy="${n1(fs * 0.2)}">${i + 1}</tspan>` : ""), fs, true); });
  if (mode === "atoms") {
    const order = A.filter(a => a.el !== "H").sort((a, b) => Math.abs(b[k]) - Math.abs(a[k])), vs = fs * 0.82;
    const at = placeValues(order.map(a => ({ ...P[a.i], r: size(a[k]), t: signed(a[k], 2) })), segs, w, h, vs);
    order.forEach((a, i) => { const p = at[i]; if (p) put(p.x, p.y + vs * 0.35, signed(a[k], 2), vs); });
  }
  const over = o.bar ? 26 : 0, under = o.bar ? (o.note ? 52 : 36) : 0, H = h + over + under;
  let extra = "";
  if (o.bar) {
    const stops = Array.from({ length: 21 }, (_, i) => `<stop offset="${i * 5}%" stop-color="${rgb((-S.low + (S.top + S.low) * i / 20) / S.top)}"/>`).join(""), y = h + over + 8, zero = 10 + (w - 20) * S.low / (S.top + S.low);
    const say = (/** @type {number} */ x, /** @type {string} */ t, /** @type {string} */ anchor) => `<text x="${n1(x)}" y="${y + 20}" text-anchor="${anchor}" font-size="10">${t}</text>`;
    extra = `<text x="10" y="17" font-size="12.5" font-weight="600">${esc(o.bar)}</text><defs><linearGradient id="fk-ramp">${stops}</linearGradient></defs><rect x="10" y="${y}" width="${w - 20}" height="8" fill="url(#fk-ramp)" stroke="#c5ccd6" stroke-width=".5"/>`
      + say(10, signed(-S.low, 2), "start") + say(zero, "0", "middle") + say(w - 10, signed(S.top, 2) + (mode === "density" ? " e/\u00C5\u00B2" : ""), "end")
      + (o.note ? `<text x="10" y="${y + 35}" font-size="9" fill="#5b6675">${esc(o.note)}</text>` : "");
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${H}" width="${w}" height="${H}" role="img" aria-label="${esc(o.label)}" font-family="Inter,system-ui,sans-serif" fill="${INK}"><rect width="${w}" height="${H}" fill="#fff"/>`
    + `<g${over ? ` transform="translate(0 ${over})"` : ""}>${body}<g stroke="${INK}" stroke-width="${n1(Math.max(0.9, Math.min(1.5, sc * 0.06)))}" stroke-linecap="round">${lines}</g>${text}</g>${extra}</svg>`;
}

/** The colour scale of the page as a CSS gradient, with the place of zero in percent. @param {{ top: number, low: number }} s */
export function scaleCss(s) {
  const all = s.top + s.low;
  return { css: `linear-gradient(90deg,${Array.from({ length: 21 }, (_, i) => `${rgb((-s.low + all * i / 20) / s.top)} ${i * 5}%`).join(",")})`, zero: 100 * s.low / all };
}
