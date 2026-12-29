// @ts-check
// Open ends of a chain (a polymer, a repeat unit): a dashed bond that ends on a bare C or on "*". The end is not an atom of the molecule, so it has no label on the canvas
// and in the pictures, it is "*" in a SMILES or a molfile, and the engine gets "*" too (no formula of a closed molecule). The drawing and its .ket never change.
const DASHED = 8;                                         // Ketcher's "any" bond, drawn as a dashed line
const PLAIN = ["charge", "isotope", "radical", "alias", "rglabel", "mapping", "aam", "attachmentPoints"];

/** @param {any} a an atom of Ketcher's struct or of a .ket */
const bare = a => (a.label === "C" || a.label === "*") && PLAIN.every(k => !a[k]) && !(a.explicitValence >= 0);
/** The end atoms: one dashed bond, to an atom that has other bonds. @param {[any, any][]} atoms id and atom @param {[number, number, number][]} bonds begin, end, type @returns {Set<any>} ids */
function endsOf(atoms, bonds) {
  const degree = new Map(), out = new Set(), all = new Map(atoms);
  if (!bonds.some(b => b[2] === DASHED)) return out;
  for (const [a, b] of bonds) for (const i of [a, b]) degree.set(i, (degree.get(i) || 0) + 1);
  for (const [a, b, type] of bonds) if (type === DASHED) for (const [end, next] of [[a, b], [b, a]]) if (degree.get(end) === 1 && degree.get(next) > 1 && bare(all.get(end))) out.add(end);
  return out;
}
/** The ids of the open ends of Ketcher's struct. @param {any} st */
export const openEnds = st => endsOf([...st.atoms], [...st.bonds.values()].map(b => [b.begin, b.end, b.type]));

/** Ketcher gives no H to an atom with a dashed bond. Beside an open end that bond is one bond of the chain: the H are counted with it, on the canvas and for the formula.
 * @param {any} st @param {number} id @param {(end: number) => boolean} isEnd */
function countHydrogens(st, id, isEnd) {
  const dashed = (st.atoms.get(id)?.neighbors || []).map((/** @type {number} */ h) => st.halfBonds.get(h)).filter((/** @type {any} */ h) => h && isEnd(h.end)).map((/** @type {any} */ h) => st.bonds.get(h.bid)).filter((/** @type {any} */ b) => b?.type === DASHED);
  if (!dashed.length) return;
  for (const b of dashed) b.type = 1;
  try { st.calcImplicitHydrogen(id); } finally { for (const b of dashed) b.type = DASHED; }
}

/** The atoms of a repeat unit: a piece with exactly two ends (open ends, or "*" on a single bond), without the ends. Otherwise null. @param {any} st @param {number[]} ids @returns {number[] | null} */
export function repeatUnit(st, ids) {
  const open = openEnds(st), ends = new Set(ids.filter(i => { const a = st.atoms.get(i), one = a.neighbors?.length === 1 && st.halfBonds.get(a.neighbors[0]); return open.has(i) || (one && a.label === "*" && st.bonds.get(one.bid)?.type === 1); }));
  const unit = ids.filter(i => !ends.has(i));
  if (ends.size !== 2 || !unit.length || unit.some(i => st.atoms.get(i).attachmentPoints)) return null;
  for (const i of unit) countHydrogens(st, i, end => open.has(end));
  return unit;
}

/** Hides the label of the open ends on the canvas (Ketcher then draws the dashed bond to its full length) and gives the atom beside them its H. @param {any} ketcher */
export function hideEndLabels(ketcher) {
  const render = ketcher?.editor?.render && Object.getPrototypeOf(ketcher.editor.render);      // the class: a change of the options makes a new render
  if (!render?.update || render.mzlabEnds) return;
  const update = render.update;
  render.mzlabEnds = true;
  render.update = function (/** @type {any[]} */ ...args) {
    const first = this.ctab.atoms.values().next().value, proto = first && Object.getPrototypeOf(first);
    if (proto && !proto.mzlabEnds) {
      const show = proto.show;
      proto.mzlabEnds = true;
      proto.show = function (/** @type {any} */ ctab, /** @type {number} */ id, /** @type {any} */ options) {
        const st = ctab.molecule, isEnd = (/** @type {number} */ i) => {
          const a = st.atoms.get(i), half = a?.neighbors?.length === 1 && st.halfBonds.get(a.neighbors[0]);
          return !!half && st.bonds.get(half.bid)?.type === DASHED && bare(a) && st.atoms.get(half.end)?.neighbors.length > 1;
        };
        if (!isEnd(id)) { countHydrogens(st, id, isEnd); return show.call(this, ctab, id, options); }
        const label = this.a.label, o = ctab.render.options, shown = o.showHydrogenLabels;
        this.a.label = "C"; o.showHydrogenLabels = "off";         // Ketcher leaves out only the label of a carbon, and of the last one of a chain only with this option
        try { return show.call(this, ctab, id, options); } finally { this.a.label = label; o.showHydrogenLabels = shown; }
      };
    }
    return update.apply(this, args);
  };
}

/** The parsed .ket, or null for any other text. @param {any} text */
function parse(text) {
  if (typeof text !== "string" || !/^\s*\{/.test(text)) return null;
  try { return JSON.parse(text); } catch (_) { return null; }
}
const molecules = (/** @type {any} */ ket) => Object.values(ket).filter(m => m?.type === "molecule" && Array.isArray(m.atoms) && Array.isArray(m.bonds));
const ketEnds = (/** @type {any} */ m) => endsOf([...m.atoms.entries()], m.bonds.map((/** @type {any} */ b) => [b.atoms[0], b.atoms[1], b.type]));

/** The drawing for a conversion: "*" at every open end. @param {string} text a .ket; anything else comes back as it is @returns {string} */
export function starEnds(text) {
  const ket = parse(text); if (!ket) return text;
  let changed = false;
  for (const m of molecules(ket)) for (const i of ketEnds(m)) if (m.atoms[i].label !== "*") { m.atoms[i].label = "*"; changed = true; }
  return changed ? JSON.stringify(ket) : text;
}

/**
 * The drawing for a picture. With a dashed bond Indigo takes the molecule for a query and writes every carbon as "[#6]": the bond is sent as a wavy single bond, and `finish` draws the
 * dashes in its place in the SVG. A picture that is not an SVG gets Indigo's own dotted bond.
 * @param {string} text @param {boolean} svg @returns {{ ket: string, finish: (svg: string) => string }}
 */
export function pictureEnds(text, svg) {
  const same = { ket: text, finish: (/** @type {string} */ s) => s }, ket = parse(text); if (!ket) return same;
  let changed = false;
  const lines = /** @type {[number, number][]} */ ([]);                  // direction of each dashed bond, y down, in the order Indigo draws them
  for (const m of molecules(ket)) {
    const ends = ketEnds(m);
    for (const b of m.bonds) if (b.type === DASHED) {
      if (!svg) { b.type = 10; continue; }
      if (ends.has(b.atoms[1])) b.atoms.reverse();
      const [p, q] = b.atoms.map((/** @type {number} */ i) => m.atoms[i].location), dx = q[0] - p[0], dy = p[1] - q[1], n = Math.hypot(dx, dy) || 1;
      b.type = 1; b.stereo = 4; lines.push([dx / n, dy / n]);
    }
    for (const i of ends) m.atoms[i].label = " ";
    for (const a of m.atoms) if (a.label === "*") { a.label = "* "; changed = true; }           // a labelled "*" makes a query too; with a space it is a name, drawn the same
  }
  return changed || lines.length || !svg ? { ket: JSON.stringify(ket), finish: s => dashes(s, lines) } : same;
}

/** Replaces each wavy bond of `lines` with a dashed line. @param {string} svg @param {[number, number][]} lines */
function dashes(svg, lines) {
  const left = [...lines];
  return svg.replace(/<path fill="none"[^>]*\sd="(M [-\d.eE\s]+(?:L [-\d.eE\s]+){4,})"[^>]*>/g, (path, d) => {
    const v = d.match(/-?\d[\d.eE-]*/g).map(Number), n = v.length, x = (v[n - 2] + v[n - 4]) / 2 - v[0], y = (v[n - 1] + v[n - 3]) / 2 - v[1];   // the zigzag swings around the bond: its axis goes through the middle of the last two points
    const k = left.findIndex(([a, b]) => a * x + b * y > 0.97 * Math.hypot(x, y)); if (k < 0) return path;                                       // a wavy bond of the drawing itself
    const [[a, b]] = left.splice(k, 1), length = a * (v[n - 2] - v[0]) + b * (v[n - 1] - v[1]);
    return path.replace(d, `M ${v[0]} ${v[1]} L ${v[0] + a * length} ${v[1] + b * length}`).replace('stroke-linecap="butt"', 'stroke-linecap="round" stroke-dasharray="0.15 0.2"');   // the dashes of the canvas
  });
}
