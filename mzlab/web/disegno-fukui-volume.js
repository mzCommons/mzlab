// @ts-check
// Surface nets for fukui-view/1. Keep the mesh in the conformer's frame (angstroms);
// a camera change only transforms the resulting triangles, never the sampled fields.
/** @typedef {{unit: string, n: number[], axes: number[][], origin: number[], step: number, f_plus: number[], f_minus: number[]}} Volume */
/** @typedef {import("./disegno-fukui-map.js").Index} Index */
/** @typedef {{positive: Float32Array, negative: Float32Array, level: number}} Mesh */

const MAX_TRIANGLES = 75000; // bound both the interactive geometry and the exported SVG
/** @type {WeakMap<Volume, Partial<Record<Index, Mesh>>>} */
const meshes = new WeakMap();

/** @param {Volume} v */
function valid(v) {
  if (v.unit !== "e/A3" || !(v.step >= 0.1 && v.step <= 1) || !Number.isFinite(v.step)) return false;
  if (!Array.isArray(v.n) || v.n.length !== 3 || !v.n.every(n => Number.isInteger(n) && n >= 2)) return false;
  if (!Array.isArray(v.origin) || v.origin.length !== 3 || !v.origin.every(Number.isFinite)) return false;
  if (!Array.isArray(v.axes) || v.axes.length !== 3 || !v.axes.every((row, i) =>
    Array.isArray(row) && row.length === 3 && row.every((x, j) => x === Number(i === j)))) return false;
  const size = v.n[0] * v.n[1] * v.n[2];
  return size <= 1000000 && Array.isArray(v.f_plus) && Array.isArray(v.f_minus) &&
    v.f_plus.length === size && v.f_minus.length === size;
}

// A cell has one vertex at the mean of its edge crossings. Bits 0, 1 and 2 of
// a corner number are its x, y and z offsets, matching the x-fastest grid.
/** @param {Float64Array} values @param {number} iso @param {Float32Array} points @param {number} p
 * @param {Volume} v @param {number} x @param {number} y @param {number} z */
function vertex(values, iso, points, p, v, x, y, z) {
  let sx = 0, sy = 0, sz = 0, count = 0;
  for (let bit = 1; bit <= 4; bit *= 2) {
    for (let i = 0; i < 8; i++) {
      if (i & bit) continue;
      const a = values[i], b = values[i + bit];
      if ((a >= iso) === (b >= iso)) continue;
      const t = (iso - a) / (b - a);
      sx += bit === 1 ? t : i & 1;
      sy += bit === 2 ? t : (i >> 1) & 1;
      sz += bit === 4 ? t : i >> 2;
      count++;
    }
  }
  // The boundary cells have zero thickness, clipping each open surface at the grid edge.
  points[p] = v.origin[0] + v.step * Math.max(0, Math.min(v.n[0] - 1, x - 1 + sx / count));
  points[p + 1] = v.origin[1] + v.step * Math.max(0, Math.min(v.n[1] - 1, y - 1 + sy / count));
  points[p + 2] = v.origin[2] + v.step * Math.max(0, Math.min(v.n[2] - 1, z - 1 + sz / count));
}

/** @param {Volume} v @param {ArrayLike<number>} field @param {number} iso @param {number} budget */
function net(v, field, iso, budget) {
  const [nx, ny, nz] = v.n, row = nx + 1, plane = row * (ny + 1);
  // A face only needs vertices in the current and preceding slices.
  const points = new Float32Array(6 * plane), values = new Float64Array(8);
  const triangles = new Float32Array(9 * Math.min(budget, 6 * nx * ny * nz));
  let used = 0;
  function emit(/** @type {number} */ p) {
    triangles[used++] = points[p]; triangles[used++] = points[p + 1]; triangles[used++] = points[p + 2];
  }
  // Join the four cells around each crossing once. Wind away from the signed lobe.
  function quad(/** @type {number} */ p, /** @type {number} */ a, /** @type {number} */ b) {
    if (used + 18 > triangles.length) return false;
    if ((values[0] >= iso) !== (iso > 0)) [a, b] = [b, a];
    emit(p); emit(p - a); emit(p - a - b);
    emit(p); emit(p - a - b); emit(p - b);
    return true;
  }
  for (let z = 0; z <= nz; z++) {
    const dz = z && z < nz ? nx * ny : 0;
    const slice = z % 2, back = slice ? 3 * plane : -3 * plane;
    for (let y = 0; y <= ny; y++) {
      const dy = y && y < ny ? nx : 0;
      const base = nx * (Math.max(0, y - 1) + ny * Math.max(0, z - 1));
      for (let x = 0; x <= nx; x++) {
        const dx = x && x < nx ? 1 : 0, i = base + Math.max(0, x - 1);
        values[0] = field[i]; values[1] = field[i + dx];
        values[2] = field[i + dy]; values[3] = field[i + dy + dx];
        values[4] = field[i + dz]; values[5] = field[i + dz + dx];
        values[6] = field[i + dz + dy]; values[7] = field[i + dz + dy + dx];
        const high = values[0] >= iso;
        let j = 1;
        while (j < 8 && (values[j] >= iso) === high) j++;
        if (j === 8) continue;
        const p = 3 * (x + row * y + plane * slice);
        vertex(values, iso, points, p, v, x, y, z);
        if (!x || !y || !z) continue;
        if ((values[1] >= iso) !== high && !quad(p, 3 * row, back)) return null;
        if ((values[2] >= iso) !== high && !quad(p, back, 3)) return null;
        if ((values[4] >= iso) !== high && !quad(p, 3, 3 * row)) return null;
      }
    }
  }
  return triangles.slice(0, used);
}

/** The surface holds this share of the positive density: enough to show where the index gathers, without a shell around every atom. */
const SHARE = 0.4;
/** @param {ArrayLike<number>} field */
function levelOf(field) {
  const up = Float64Array.from(field).filter(x => x > 0).sort();
  let left = up.reduce((s, x) => s + x, 0) * SHARE, i = up.length;
  while (i > 0 && left > 0) left -= up[--i];
  return up.length ? Math.min(up[i], 0.9 * up[up.length - 1]) : 0;   // never at the very peak: there is no surface there
}

/** @param {import("./disegno-fukui-map.js").View & {volume?: Volume}} view @param {Index} index
 * @returns {Mesh | null} Flat xyz triples, three per triangle, or null if unavailable. */
export function surface(view, index) {
  const v = view.volume;
  if (!v || !valid(v)) return null;
  const cached = meshes.get(v) || {};
  if (cached[index]) return cached[index];
  const field = index === "f_zero" ? new Float64Array(v.f_plus.length) : v[index];
  for (let i = 0; i < field.length; i++) {
    const a = v.f_plus[i], b = v.f_minus[i];
    if (!Number.isFinite(a) || !Number.isFinite(b)) return null;
    if (index === "f_zero") field[i] = (a + b) / 2;
  }
  // The same magnitude for both signs, so that a purple lobe is as dense as an orange one.
  const level = levelOf(field);
  if (!level) return null;
  const positive = net(v, field, level, MAX_TRIANGLES);
  if (!positive) return null;
  const negative = net(v, field, -level, MAX_TRIANGLES - positive.length / 9);
  if (!negative) return null;
  const mesh = { positive, negative, level };
  cached[index] = mesh;
  meshes.set(v, cached);
  return mesh;
}
