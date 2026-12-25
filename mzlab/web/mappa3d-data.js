// @ts-strict
// @ts-noany
// Helpers of the 3D map viewer (mappa3d.js): the smoothing of the height grid, the RT rows of a grid that hold no scan (a DDA run measures MS1 at uneven times) and the
// tick labels of the two floor axes, placed along the direction the tick points to on the screen. Interface only: no value is computed
// here that the engine does not give.

/** How many scans fall in [rt0, rt1]: the grid needs no more RT rows than this. @param {ArrayLike<number>} rts @param {number} rt0 @param {number} rt1 */
export function scansIn(rts, rt0, rt1) { let n = 0; for (let i = 0; i < rts.length; i++) if (rts[i] >= rt0 && rts[i] <= rt1) n++; return n; }

/** A scan lasts until the next one: an RT row between two scans that holds none repeats the row of the scan before it, so a peak is not cut
 * into a comb of empty rows. Rows before the first scan and after the last stay empty; no value is interpolated and m/z cells are never touched.
 * The row of a scan is the engine's own (`mapcells.rs`: floor((rt - rt0) / span * nrt), clipped). Returns the rows it filled.
 * @param {Float32Array} raw @param {number} nrt @param {number} nmz @param {ArrayLike<number>} rts @param {number} rt0 @param {number} rt1 */
export function holdScans(raw, nrt, nmz, rts, rt0, rt1) {
  const has = new Uint8Array(nrt); let first = nrt, last = -1;
  for (let k = 0; k < rts.length; k++) {
    const t = rts[k]; if (!(t >= rt0 && t <= rt1)) continue;
    const i = Math.min(nrt - 1, Math.max(0, Math.floor((t - rt0) / (rt1 - rt0) * nrt))); has[i] = 1; if (i < first) first = i; if (i > last) last = i;
  }
  let filled = 0;
  for (let i = first + 1, prev = first; i < last; i++) {
    if (has[i]) { prev = i; continue; }
    raw.copyWithin(i * nmz, prev * nmz, (prev + 1) * nmz); filled++;
  }
  return filled;
}

/** Gaussian smoothing of the height grid, sigma `s` in cells (edges repeat). The weights are added in the same order for every cell, first along m/z and then
 * along RT; a row without heights is skipped, and along RT whole rows are added so that the memory is read in order. */
export function blur(/** @type {Float32Array} */ Z, /** @type {number} */ nx, /** @type {number} */ ny, /** @type {number} */ s) {
  const r = Math.ceil(3 * s), k = new Float32Array(2 * r + 1); let sum = 0;
  for (let i = -r; i <= r; i++) { k[i + r] = Math.exp(-i * i / (2 * s * s)); sum += k[i + r]; } for (let i = 0; i < k.length; i++) k[i] /= sum;
  const t = new Float32Array(Z.length), o = new Float32Array(Z.length), wide = new Float64Array(ny + 2 * r), acc = new Float64Array(ny), full = new Uint8Array(nx);
  for (let i = 0; i < nx; i++) {
    const row = Z.subarray(i * ny, (i + 1) * ny); let j = 0; while (j < ny && row[j] === 0) j++;
    if (j === ny) continue;
    full[i] = 1; wide.set(row, r); wide.fill(row[0], 0, r); wide.fill(row[ny - 1], ny + r);
    for (j = 0; j < ny; j++) { let a = 0; for (let d = 0; d <= 2 * r; d++) a += k[d] * wide[j + d]; t[i * ny + j] = a; }
  }
  for (let i = 0; i < nx; i++) {
    acc.fill(0);
    for (let d = -r; d <= r; d++) {
      const f = Math.min(nx - 1, Math.max(0, i + d)), w = k[d + r]; if (!full[f]) continue;
      for (let j = 0, q = f * ny; j < ny; j++, q++) acc[j] += w * t[q];
    }
    o.set(acc, i * ny);
  }
  return o;
}

/** The measures of a grid that its picture starts from, on at most 131,072 to 262,143 of its cells: the 99.5th percentile and the maximum (of all the cells) of the absolute values that are not zero, and
 * the percentile `q` as a share of the maximum (`auto`, at most 0.5) when over 5 % of the cells hold a signal. `of` = the grid measured.
 * @param {Float32Array} raw @param {number} q @returns {{ of: Float32Array, q995: number, max: number, auto: number | null, bins?: Float64Array }} */
export function signals(raw, q) {
  const n = raw.length, st = Math.max(1, n >> 17), nz = new Float32Array(Math.ceil(n / st));   // a Float32Array sorts natively
  let m = 0; for (let i = 0; i < n; i += st) { const x = Math.abs(raw[i]); if (x > 0) nz[m++] = x; }
  nz.subarray(0, m).sort();
  let max = 0; for (let i = 0; i < n; i++) { const x = Math.abs(raw[i]); if (x > max) max = x; }
  return { of: raw, max, q995: m ? nz[Math.min(m - 1, Math.floor(m * 0.995))] : 1, auto: max > 0 && m > 0.05 * nz.length ? Math.min(0.5, nz[Math.floor(m * q)] / max) : null };
}

/** How many cells fall in each of `nb` equal steps of log10(|value| / top), from a millionth to 1. @param {Float32Array} raw @param {number} top @param {number} nb */
export function signalBins(raw, top, nb) {
  const h = new Float64Array(nb), st = Math.max(1, raw.length >> 18);
  for (let i = 0; i < raw.length; i += st) { const x = Math.abs(raw[i]) / top; if (x > 0) h[Math.min(nb - 1, Math.max(0, Math.floor((Math.log10(Math.min(1, x)) + 6) / 6 * nb)))]++; }
  return h;
}

/** Marching squares: the edges (0 = towards the next RT row at this m/z, then around) that a contour line joins, by which corners are above the level.
 * @type {number[][][]} */
const JOINS = [[], [[3, 0]], [[0, 1]], [[3, 1]], [[1, 2]], [[3, 0], [1, 2]], [[0, 2]], [[3, 2]], [[2, 3]], [[0, 2]], [[0, 1], [2, 3]], [[1, 2]], [[1, 3]], [[0, 1]], [[3, 0]], []];
/** The contour lines of |height| on the floor: marching squares on a grid of at most 256 cells a side, 8 levels up to `top` (6 dark ones without a palette: a difference map).
 * Six numbers a point (x and z from -0.5 to 0.5 with y = 0, then the colour), two points a segment.
 * @param {Float32Array} Z @param {number} nrt @param {number} nmz @param {ArrayLike<number> | null} tab @param {number} top */
export function floorLines(Z, nrt, nmz, tab, top) {
  const st = Math.max(1, Math.ceil(Math.max(nrt, nmz) / 256)), nx = Math.ceil(nrt / st), ny = Math.ceil(nmz / st), L = tab ? 8 : 6, seg = [], H = new Float32Array(nx * ny);
  for (let i = 0; i < nx; i++) for (let j = 0; j < ny; j++) H[i * ny + j] = Math.abs(Z[Math.min(nrt - 1, i * st) * nmz + Math.min(nmz - 1, j * st)]);
  const X = (/** @type {number} */ i) => Math.min(i * st, nrt - 1) / (nrt - 1) - 0.5, Y = (/** @type {number} */ j) => 0.5 - Math.min(j * st, nmz - 1) / (nmz - 1);
  for (let l = 1; l <= L; l++) {
    const lev = Math.max(l / (L + 1) * top, 1e-6), q = Math.round(l / (L + 1) * 255) * 4, col = tab ? [tab[q] / 255, tab[q + 1] / 255, tab[q + 2] / 255] : [0.1, 0.1, 0.1];
    const lerp = (/** @type {number} */ a0, /** @type {number} */ a1) => (lev - a0) / (a1 - a0 || 1e-9);
    for (let i = 0; i < nx - 1; i++) for (let j = 0, p = i * ny; j < ny - 1; j++, p++) {
      const v0 = H[p], v1 = H[p + ny], v2 = H[p + ny + 1], v3 = H[p + 1], c = (v0 > lev ? 1 : 0) | (v1 > lev ? 2 : 0) | (v2 > lev ? 4 : 0) | (v3 > lev ? 8 : 0);
      if (c === 0 || c === 15) continue;
      const x0 = X(i), x1 = X(i + 1), y0 = Y(j), y1 = Y(j + 1), e = [[x0 + lerp(v0, v1) * (x1 - x0), y0], [x1, y0 + lerp(v1, v2) * (y1 - y0)], [x0 + lerp(v3, v2) * (x1 - x0), y1], [x0, y0 + lerp(v0, v3) * (y1 - y0)]];
      for (const [a, b] of JOINS[c]) seg.push(e[a][0], 0, e[a][1], ...col, e[b][0], 0, e[b][1], ...col);
    }
  }
  return new Float32Array(seg);
}

/** @typedef {{ txt: string, q: number[], q2: number[] }} Tick3d  a tick: its label, its foot on the floor edge and its outer end, both in screen px */
/** Ticks, labels and title of one floor axis. The label sits past the outer end of its tick, along the tick: the box can be turned any way,
 * so "outwards" is read on the screen and never assumed to be right or down. Labels closer than a label's size along the axis are dropped.
 * @param {CanvasRenderingContext2D} c @param {Tick3d[]} ticks @param {string} title @param {number[]} m foot of the title, mid edge @param {number[]} m2 its outer end @param {string} ink */
export function floorAxis(c, ticks, title, m, m2, ink) {
  const dir = (/** @type {number[]} */ a, /** @type {number[]} */ b) => { const x = b[0] - a[0], y = b[1] - a[1], l = Math.hypot(x, y) || 1; return [x / l, y / l]; };
  const text = (/** @type {string} */ s, /** @type {number[]} */ at, /** @type {number[]} */ d, /** @type {number} */ far) => {
    c.textAlign = d[0] > 0.35 ? "left" : d[0] < -0.35 ? "right" : "center"; c.textBaseline = "middle"; c.fillStyle = ink;
    c.fillText(s, at[0] + d[0] * far, at[1] + d[1] * (far + 4));
  };
  let wide = 0;
  if (ticks.length) {
    const u = dir(ticks[0].q, ticks[ticks.length - 1].q), gap = 16 + 30 * Math.abs(u[0]), pos = (/** @type {Tick3d} */ t) => t.q[0] * u[0] + t.q[1] * u[1];
    let prev = -1e9;
    for (const t of ticks.slice().sort((a, b) => pos(a) - pos(b))) {
      const s = pos(t); if (s - prev < gap) continue; prev = s;
      c.beginPath(); c.moveTo(t.q[0], t.q[1]); c.lineTo(t.q2[0], t.q2[1]); c.stroke(); text(t.txt, t.q2, dir(t.q, t.q2), 5);
      wide = Math.max(wide, c.measureText(t.txt).width);
    }
  }
  // the title clears the widest label when the labels run sideways, one line of text when they sit under the axis
  const d = dir(m, m2); text(title, m2, d, 14 + (wide + 8) * Math.abs(d[0]) + 10 * Math.abs(d[1]));
  c.textBaseline = "alphabetic";
}

/** The cell of the highest absolute value of a `nrt x nmz` grid (row i = RT, column j = m/z): where the read-out cursor starts; the middle when the grid is empty.
 * @param {ArrayLike<number>} m @param {number} nmz @returns {{ i: number, j: number }} */
export function topCell(m, nmz) {
  let b = -1, v = 0;
  for (let k = 0; k < m.length; k++) { const x = Math.abs(m[k]); if (x > v) { v = x; b = k; } }
  return b < 0 ? { i: Math.floor(m.length / nmz / 2), j: Math.floor(nmz / 2) } : { i: Math.floor(b / nmz), j: b % nmz };
}
