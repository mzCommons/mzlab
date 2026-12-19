// @ts-check
// Map of the Fukui indices on the structure of the user's own 3D record (docs/agenti/reactivity.md): the atoms are projected onto their best plane (the two widest
// axes) and drawn with the bonds of the file; the colour is one signed scale shared by f+, f0 and f- (blue negative, orange positive, white zero: safe for the common
// colour blindnesses) and the sign is also in the shape (filled disc for >= 0, ring with a minus for < 0). Pure functions and a drawing of SVG text: nothing is recomputed.

/** @typedef {{ el: string, x: number, y: number, z: number }} MolAtom */

/** Atoms and bonds of a V2000 record (the first one); null for anything else (V3000, no counts line). @param {string} text @returns {{ atoms: MolAtom[], bonds: [number, number, number][] } | null} */
export function parseMol(text) {
  const L = text.split(/\r?\n/), c = L[3] || "";
  if (/V3000/.test(c)) return null;
  const na = parseInt(c.slice(0, 3), 10), nb = parseInt(c.slice(3, 6), 10);
  if (!(na > 0) || !(nb >= 0) || L.length < 4 + na + nb) return null;
  const atoms = [], bonds = /** @type {[number, number, number][]} */ ([]);
  for (let i = 0; i < na; i++) {
    const l = L[4 + i], x = parseFloat(l.slice(0, 10)), y = parseFloat(l.slice(10, 20)), z = parseFloat(l.slice(20, 30));
    if (![x, y, z].every(Number.isFinite)) return null;
    atoms.push({ el: l.slice(31, 34).trim(), x, y, z });
  }
  for (let i = 0; i < nb; i++) {
    const l = L[4 + na + i], a = parseInt(l.slice(0, 3), 10) - 1, b = parseInt(l.slice(3, 6), 10) - 1, o = parseInt(l.slice(6, 9), 10);
    if (!(a >= 0 && a < na && b >= 0 && b < na)) return null;
    bonds.push([a, b, o]);
  }
  return { atoms, bonds };
}

/** Flat coordinates on the plane of the two widest axes (power iteration on the covariance), scaled to 0..1 on the longer side; the third axis is the depth (back first). @param {MolAtom[]} atoms */
export function project(atoms) {
  const n = atoms.length, m = [0, 1, 2].map(k => atoms.reduce((s, a) => s + [a.x, a.y, a.z][k], 0) / n);
  const P = atoms.map(a => [a.x - m[0], a.y - m[1], a.z - m[2]]);
  /** @type {number[][]} */ const C = [0, 1, 2].map(i => [0, 1, 2].map(j => P.reduce((s, p) => s + p[i] * p[j], 0)));
  const axes = /** @type {number[][]} */ ([]);
  for (let k = 0; k < 3; k++) {
    let v = k === 0 ? [1, 0.37, 0.11] : k === 1 ? [0.11, 1, 0.37] : [0.37, 0.11, 1];
    for (let it = 0; it < 60; it++) {
      let w = [0, 1, 2].map(i => C[i][0] * v[0] + C[i][1] * v[1] + C[i][2] * v[2]);
      for (const u of axes) { const d = w[0] * u[0] + w[1] * u[1] + w[2] * u[2]; w = w.map((t, i) => t - d * u[i]); }
      const len = Math.hypot(w[0], w[1], w[2]);
      if (len < 1e-12) break;
      v = w.map(t => t / len);
    }
    axes.push(v);
  }
  const pts = P.map(p => axes.map(u => p[0] * u[0] + p[1] * u[1] + p[2] * u[2]));
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const p of pts) { x0 = Math.min(x0, p[0]); x1 = Math.max(x1, p[0]); y0 = Math.min(y0, p[1]); y1 = Math.max(y1, p[1]); }
  const side = Math.max(x1 - x0, y1 - y0, 1e-9);
  return pts.map(p => ({ x: (p[0] - x0) / side, y: (p[1] - y0) / side, z: p[2] }));
}

/** Colour of a value on the symmetric scale of the map: white at 0, blue to −max, orange to +max (ColorBrewer PuOr ends). @param {number} v @param {number} max */
export function mapColor(v, max) {
  const t = max > 0 ? Math.max(-1, Math.min(1, v / max)) : 0, end = t < 0 ? [33, 102, 172] : [230, 97, 1], k = Math.abs(t);
  return "rgb(" + end.map(e => Math.round(255 + (e - 255) * k)).join(",") + ")";
}

/** The SVG of the map for one column. @param {{ atoms: MolAtom[], bonds: [number, number, number][] }} mol @param {number[]} values per atom @param {(i: number, v: number) => string} tip */
export function mapSvg(mol, values, tip) {
  const W = 360, pad = 22, pts = project(mol.atoms), H = Math.round(2 * pad + pts.reduce((m, q) => Math.max(m, q.y), 0) * (W - 2 * pad));
  let max = 1e-12;
  for (const v of values) max = Math.max(max, Math.abs(v));
  const X = (/** @type {{x: number}} */ p) => (pad + p.x * (W - 2 * pad)).toFixed(1), Y = (/** @type {{y: number}} */ p) => (pad + p.y * (W - 2 * pad)).toFixed(1);
  const order = pts.map((_, i) => i).sort((a, b) => pts[a].z - pts[b].z);
  const bonds = mol.bonds.map(([a, b]) => `<line x1="${X(pts[a])}" y1="${Y(pts[a])}" x2="${X(pts[b])}" y2="${Y(pts[b])}"/>`).join("");
  const atoms = order.map(i => {
    const p = pts[i], v = values[i], neg = v < 0, col = mapColor(v, max), r = mol.atoms[i].el === "H" ? 7 : 10;
    return `<g tabindex="0" class="fk-at"><title>${tip(i, v).replace(/&/g, "&amp;").replace(/</g, "&lt;")}</title><circle cx="${X(p)}" cy="${Y(p)}" r="${r}" fill="${neg ? "#fff" : col}" stroke="${neg ? col : "#555"}" stroke-width="${neg ? 3 : 1}"/>`
      + `<text x="${X(p)}" y="${(+Y(p) + 3.5).toFixed(1)}" text-anchor="middle" font-size="${r > 8 ? 10 : 8}">${neg ? "\u2212" : mol.atoms[i].el}</text></g>`;
  }).join("");
  return { svg: `<svg class="fk-map" viewBox="0 0 ${W} ${H}" role="group"><g stroke="#888" stroke-width="2">${bonds}</g>${atoms}</svg>`, max };
}
