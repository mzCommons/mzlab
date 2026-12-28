// @ts-check
// Picture of the Reactivity tab (docs/agenti/reactivity.md) from a `fukui-view/1`: the density of f+, f- or f0 seen from above, or a disc with the value of every
// atom, under the bonds. The picture answers one question: which atoms are the likely sites. So the colours span the index on show (ColorBrewer PuOr: purple below zero,
// orange above, white at zero; the ends are written on the scale), the three highest atoms carry name and value, and only clear values are written: the others are in
// the tooltip of each atom and in the CSV. The numbers are those of the engine: here they are only drawn.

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

/** Ends of the scale of one index, from what the picture shows (hydrogens have no disc); the part below zero is at least a quarter of the part above.
 *  @param {View} v @param {Mode} mode @param {Index} k */
export function scaleOf(v, mode, k) {
  let top = 1e-9, low = 0;
  for (const x of mode === "density" ? grid(v, k) : v.atoms.filter(a => a.el !== "H").map(a => a[k])) { if (x > top) top = x; if (x < low) low = x; }
  return { top, low: Math.max(top / 4, -low) };
}

/** The heavy atoms with the highest values. @param {View} v @param {Index} k */
export const highest = (v, k) => v.atoms.filter(a => a.el !== "H").sort((a, b) => b[k] - a[k]).slice(0, 3);

/** Name and value of an atom, as in the table under the picture. @param {Atom} a @param {Index} k @param {number} n */
export const nameValue = (a, k, n) => `${a.el}${a.i + 1} ${signed(a[k], n)}`;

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

const turn = (/** @type {number} */ ax, /** @type {number} */ ay, /** @type {number} */ bx, /** @type {number} */ by, /** @type {number} */ cx, /** @type {number} */ cy) => (bx - ax) * (cy - ay) - (by - ay) * (cx - ax) > 0;
/** Two segments cut each other. @param {number} ax @param {number} ay @param {number} bx @param {number} by @param {number} cx @param {number} cy @param {number} dx @param {number} dy */
const crosses = (ax, ay, bx, by, cx, cy, dx, dy) => turn(ax, ay, bx, by, cx, cy) !== turn(ax, ay, bx, by, dx, dy) && turn(cx, cy, dx, dy, ax, ay) !== turn(cx, cy, dx, dy, bx, by);

/** Free places for the values of the atoms: around each disc the direction farthest from discs, bonds and values already placed; a value without room is left out
 *  (it stays in the CSV). A disc without text only takes its place. `enough`: more room than this is not better, so a label keeps its side while the molecule turns.
 *  With no clean place beside its disc a value goes farther out, and `lead` is the end of the line that ties it to the disc.
 *  @param {{ x: number, y: number, r: number, t: string }[]} discs @param {number[][]} lines @param {number} w @param {number} h @param {number} fs @param {number} [enough] */
export function placeValues(discs, lines, w, h, fs, enough = Infinity) {
  /** @type {({ x: number, y: number, lead: number[] | null } | null)[]} */ const out = [];
  const boxes = /** @type {number[][]} */ ([]), hits = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
  for (const d of discs) {
    if (!d.t) { out.push(null); continue; }
    const tw = d.t.length * fs * 0.63;
    let best = -Infinity, at = null, box = /** @type {number[]} */ ([]);
    for (let s = 0; s < 120 && !(s % 24 === 0 && best >= 2); s++) {
      const dist = d.r + 3 + Math.floor(s / 24) * fs * 0.9;
      const a = s * Math.PI / 12, x = d.x + Math.cos(a) * (dist + tw / 2), y = d.y + Math.sin(a) * (dist + fs * 0.5), b = [x - tw / 2, y - fs * 0.5, x + tw / 2, y + fs * 0.5];
      if (b[0] < 1 || b[1] < 1 || b[2] > w - 1 || b[3] > h - 1 || boxes.some(o => hits(b, o))) continue;
      const far = (/** @type {number} */ px, /** @type {number} */ py) => Math.hypot(Math.max(b[0] - px, 0, px - b[2]), Math.max(b[1] - py, 0, py - b[3]));
      let room = Infinity;
      for (const o of discs) if (o !== d) room = Math.min(room, far(o.x, o.y) - o.r);
      for (const [x1, y1, x2, y2] of lines) for (let u = 0; u <= 8; u++) room = Math.min(room, far(x1 + (x2 - x1) * u / 8, y1 + (y2 - y1) * u / 8) - 0.5);
      // a line to a far label that cuts a bond would point at the wrong atom
      if (s >= 24 && lines.some(([x1, y1, x2, y2]) => Math.min(Math.hypot(x1 - d.x, y1 - d.y), Math.hypot(x2 - d.x, y2 - d.y)) > 1 && crosses(d.x, d.y, x, y, x1, y1, x2, y2))) room -= 2 * fs;
      room = Math.min(room, enough);
      if (room > best) { best = room; at = { x, y, lead: s < 24 ? null : [Math.max(b[0], Math.min(b[2], d.x)), Math.max(b[1], Math.min(b[3], d.y))] }; box = b; }
    }
    if (at) boxes.push(box);
    out.push(at);
  }
  return out;
}

/** Centre of the smallest ring of a bond, where the second line of a double bond goes; null outside rings. @param {number[][]} near @param {{ x: number, y: number }[]} P
 *  @param {number} a @param {number} b */
function ringCentre(near, P, a, b) {
  const from = new Map([[a, -1]]), queue = [a];
  for (const i of queue) {
    for (const j of near[i]) if (!from.has(j) && !(i === a && j === b)) { from.set(j, i); queue.push(j); }
    if (from.has(b)) break;
  }
  if (!from.has(b)) return null;
  let x = 0, y = 0, n = 0;
  for (let i = b; i >= 0; i = /** @type {number} */ (from.get(i))) { x += P[i].x; y += P[i].y; n++; }
  return { x: x / n, y: y / n };
}

/** Colour scale of an exported picture. @param {{ top: number, low: number }} S @param {number} w @param {number} y @param {string} [unit] @param {number} [fs] */
export function scaleBar(S, w, y, unit = "", fs = 10) {
  const stops = Array.from({ length: 21 }, (_, i) => `<stop offset="${i * 5}%" stop-color="${rgb((-S.low + (S.top + S.low) * i / 20) / S.top)}"/>`).join(""), zero = 10 + (w - 20) * S.low / (S.top + S.low);
  const say = (/** @type {number} */ x, /** @type {string} */ t, /** @type {string} */ anchor) => `<text x="${x.toFixed(1)}" y="${y + 10 + fs}" text-anchor="${anchor}" font-size="${fs}">${t}</text>`;
  return `<defs><linearGradient id="fk-ramp">${stops}</linearGradient></defs><rect x="10" y="${y}" width="${w - 20}" height="8" fill="url(#fk-ramp)" stroke="#c5ccd6" stroke-width=".5"/>`
    + say(10, signed(-S.low, 2), "start") + say(zero, "0", "middle") + say(w - 10, signed(S.top, 2) + unit, "end");
}

/**
 * The picture as SVG text, `w` units wide, on white (it is also the exported image).
 * @param {View} v @param {Index} k @param {Mode} mode @param {{ w?: number, label: string, bar?: string, note?: string }} o `label`: text for a screen reader;
 *  `bar`: title above the picture and the colour scale under it (the export); `note`: line under the scale
 */
export function pictureSvg(v, k, mode, o) {
  const w = o.w || 304, A = v.atoms, S = scaleOf(v, mode, k), tiny = A.length < 4;
  const near = A.map(() => /** @type {number[]} */ ([]));
  for (const [a, b] of v.bonds) { near[a].push(b); near[b].push(a); }
  // Hydrogens are written with their atom (OH, NH2) as in any drawing: no letter and no bond of their own.
  const shown = A.map(a => a.el !== "H" || tiny), V = A.filter(a => shown[a.i]);
  const hs = A.map((a, i) => (shown[i] && !tiny ? near[i].filter(j => A[j].el === "H").length : 0));
  const pad = 1.25, xs = V.map(a => a.x), ys = V.map(a => a.y);
  let left = minOf(xs) - pad, up = maxOf(ys) + pad, wide = maxOf(xs) + pad - left, high = up - minOf(ys) + pad; // then room for a label above and below
  { const row = Math.max(0, wide / 14 - 0.6); up += row; high += 2 * row; left -= row; wide += 2 * row; }
  if (wide < 7) { left -= (7 - wide) / 2; wide = 7; }                       // a small molecule is not blown up to the whole width
  if (high < wide * 0.5) { up += (wide * 0.5 - high) / 2; high = wide * 0.5; }
  const sc = w / wide, h = Math.round(high * sc), fs = Math.max(w / 30, Math.min(w / 21, sc * 0.6)), n1 = (/** @type {number} */ x) => +x.toFixed(1);
  const P = A.map(a => ({ x: (a.x - left) * sc, y: (up - a.y) * sc })), top3 = highest(v, k), best = new Set(top3.map(a => a.i));
  const named = A.map((a, i) => shown[i] && (a.el === "H" || HETERO.has(a.el) || near[i].every(j => A[j].el === "H")));
  let body = "";
  if (mode === "density") body += `<image href="${paint(v, k, S.top, w, h, left, up, sc)}" width="${w}" height="${h}"/>`;
  const share = (/** @type {Atom} */ a) => Math.abs(a[k]) / S.top;
  const size = (/** @type {Atom} */ a) => Math.max(named[a.i] ? fs * 0.62 : 0, sc * (0.12 + 0.46 * Math.sqrt(share(a))));
  // A value near zero leaves the skeleton clean; its place still answers the pointer.
  if (mode === "atoms") for (const a of [...V].sort((x, y) => x.z - y.z)) if (a.el !== "H")
    body += `<circle cx="${n1(P[a.i].x)}" cy="${n1(P[a.i].y)}" r="${n1(size(a))}" ${share(a) < 0.05 ? 'fill="none" pointer-events="all"' : `fill="${rgb(a[k] / S.top)}"`}><title>${nameValue(a, k, 3)}</title></circle>`;
  let lines = ""; const segs = /** @type {number[][]} */ ([]);
  for (const [a, b, order] of v.bonds) {
    if (!shown[a] || !shown[b]) continue;
    const p = P[a], q = P[b], dx = q.x - p.x, dy = q.y - p.y, L = Math.hypot(dx, dy);
    if (L < 1) continue;
    const s = Math.min(0.45, named[a] ? fs * 0.66 / L : 0), t = 1 - Math.min(0.45, named[b] ? fs * 0.66 / L : 0), gap = Math.min(w / 150, sc * 0.08);
    const ln = (/** @type {number} */ off, /** @type {number} */ f, /** @type {number} */ g, dash = false) => {
      const c = [p.x + dx * f - dy / L * off, p.y + dy * f + dx / L * off, p.x + dx * g - dy / L * off, p.y + dy * g + dx / L * off].map(n1);
      lines += `<line x1="${c[0]}" y1="${c[1]}" x2="${c[2]}" y2="${c[3]}"${dash ? ' stroke-dasharray="3 2.5"' : ""}/>`;
    };
    segs.push([p.x, p.y, q.x, q.y]);
    const c = order === 2 || order === 4 ? ringCentre(near, P, a, b) : null;
    if (c) {                                                                 // the second line goes inside the ring; dashed where the engine says only "aromatic"
      const side = (c.x - p.x) * -dy + (c.y - p.y) * dx < 0 ? -2.4 : 2.4;
      ln(0, s, t); ln(side * gap, Math.max(s, 0.14), Math.min(t, 0.86), order === 4);
    } else if (order === 2) { ln(-gap, s, t); ln(gap, s, t); }
    else if (order === 3) { ln(-1.7 * gap, s, t); ln(0, s, t); ln(1.7 * gap, s, t); }
    else ln(0, s, t);
  }
  let text = "";
  const put = (/** @type {number} */ x, /** @type {number} */ y, /** @type {string} */ t, /** @type {number} */ f, bold = false, light = false, anchor = "middle") => {
    text += `<text x="${n1(x)}" y="${n1(y)}" text-anchor="${anchor}" font-size="${n1(f)}"${bold ? ' font-weight="700"' : ""}${light ? ' fill="#fff"' : ` stroke="#fff" stroke-width="${n1(f * 0.24)}" stroke-linejoin="round" paint-order="stroke"`}>${t}</text>`; };
  const taken = /** @type {{ x: number, y: number, r: number, t: string }[]} */ ([]);
  for (const a of V) if (named[a.i]) {
    const p = P[a.i], y = p.y + fs * 0.35, H = hs[a.i];
    if (H) {                                                                 // on the free side: right, left, below, above
      const from = mode === "atoms" && share(a) >= 0.05 ? size(a) + 1 : fs * 0.42;
      let best = -Infinity, at = [1, 0];
      for (const [ux, uy] of [[1, 0], [-1, 0], [0, 1], [0, -1]]) {
        const cx = p.x + ux * (from + fs * 0.45), cy = p.y + uy * (from + fs * 0.5);
        const room = Math.min(fs * 0.8, ...V.filter(b => b !== a).map(b => Math.hypot(P[b.i].x - cx, P[b.i].y - cy) - fs * 0.5), ...taken.map(b => Math.hypot(b.x - cx, b.y - cy) - b.r), ...near[a.i].filter(b => shown[b]).map(b => Math.hypot((P[b].x + p.x) / 2 - cx, (P[b].y + p.y) / 2 - cy)));
        if (room > best + 0.5) { best = room; at = [ux, uy]; }
      }
      const [ux, uy] = at;
      put(p.x + ux * from, y + uy * (from + fs * 0.45), "H" + (H > 1 ? `<tspan font-size="${n1(fs * 0.72)}" dy="${n1(fs * 0.2)}">${H}</tspan>` : ""), fs, false, false, ux > 0 ? "start" : ux < 0 ? "end" : "middle");
      taken.push({ x: p.x + ux * (from + fs * 0.4), y: p.y + uy * (from + fs * 0.45), r: fs * 0.55, t: "" });
    }
    put(p.x, y, esc(a.el), fs, true, mode === "atoms" && a[k] / S.top > 0.6);
  }
  // The three highest atoms by name and value; then, in the view of the atoms, the other values that are at least a fifth of the first.
  const rest = mode === "atoms" ? V.filter(a => a.el !== "H" && !best.has(a.i) && a[k] >= S.top / 5).sort((a, b) => b[k] - a[k]).slice(0, 5) : [];
  const label = (/** @type {Atom[]} */ list, /** @type {(a: Atom) => string} */ say, /** @type {number} */ f, /** @type {boolean} */ bold) => {
    const ids = new Set(list.map(a => a.i)), others = V.filter(a => !ids.has(a.i)).map(a => ({ ...P[a.i], r: mode === "atoms" ? size(a) : named[a.i] ? fs * 0.6 : 1, t: "" }));
    const at = placeValues([...list.map(a => ({ ...P[a.i], r: mode === "atoms" ? size(a) : fs * 0.6, t: say(a) })), ...others, ...taken], segs, w, h, f);
    list.forEach((a, i) => { const p = at[i]; if (!p) return;
      if (p.lead) lines += `<line x1="${n1(P[a.i].x)}" y1="${n1(P[a.i].y)}" x2="${n1(p.lead[0])}" y2="${n1(p.lead[1])}" stroke="#7b8696" stroke-width="${n1(w / 380)}"/>`;
      put(p.x, p.y + f * 0.35, say(a), f, bold); taken.push({ x: p.x, y: p.y, r: f * 1.4, t: "" }); });
  };
  label(top3.filter(a => a[k] > 0), a => nameValue(a, k, 2), fs, true);
  label(rest, a => signed(a[k], 2), fs * 0.85, false);
  const over = o.bar ? 26 : 0, under = o.bar ? (o.note ? 52 : 36) : 0, H = h + over + under;
  const extra = o.bar ? `<text x="10" y="17" font-size="12.5" font-weight="600">${esc(o.bar)}</text>` + scaleBar(S, w, h + over + 8, mode === "density" ? " e/\u00C5\u00B2" : "")
      + (o.note ? `<text x="10" y="${h + over + 43}" font-size="9" fill="#5b6675">${esc(o.note)}</text>` : "") : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${H}" width="${w}" height="${H}" role="img" aria-label="${esc(o.label)}" font-family="Inter,system-ui,sans-serif" fill="${INK}"><rect width="${w}" height="${H}" fill="#fff"/>`
    + `<g${over ? ` transform="translate(0 ${over})"` : ""}>${body}<g stroke="${INK}" stroke-width="${n1(Math.max(w / 270, Math.min(w / 170, sc * 0.07)))}" stroke-linecap="round" pointer-events="none">${lines}</g><g pointer-events="none">${text}</g></g>${extra}</svg>`;
}

/** The colour scale of the page as a CSS gradient, with the place of zero in percent. @param {{ top: number, low: number }} s */
export function scaleCss(s) {
  const all = s.top + s.low;
  return { css: `linear-gradient(90deg,${Array.from({ length: 21 }, (_, i) => `${rgb((-s.low + all * i / 20) / s.top)} ${i * 5}%`).join(",")})`, zero: 100 * s.low / all };
}
