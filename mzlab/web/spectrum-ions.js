// @ts-strict
// What the scans of a mean spectrum say of each ion (`api/specions`, the rows of `mzlab-cli spectrum ions`): the columns the peak table adds. Every number is the engine's;
// this file only names the scans of the drawn spectrum and puts each answer beside its peak.

/** The least % of the base peak asked for: the default of the engine, or every ion when the table shows weaker ones. @param {number} thr */
const floor = thr => (thr < 0.1 ? 0 : 0.1);

/** Row numbers of the scan table as `A-B,C`. @param {number[]} ids */
function ranges(ids) {
  /** @type {[number, number][]} */ const out = [];
  for (const i of [...ids].sort((a, b) => a - b)) { const l = out.at(-1); if (l && i === l[1] + 1) l[1] = i; else out.push([i, i]); }
  return out.map(([a, b]) => (a === b ? `${a}` : `${a}-${b}`)).join(",");
}

/**
 * The ions of the spectrum a panel draws: `at[j]` is the row of the engine for the peak `j`; null when it is one scan, a difference from another file, or the scans are not known.
 * @param {any} p @param {number} thr @returns {Promise<{ d: any, thr: number, n: number, at: any[] } | null>}
 */
export async function ionsOf(p, thr) {
  const item = p._a?.data?.[0], d = item?.d;
  // a stretch of the same run typed as background goes to the engine too: its ions are then without the stream
  const back = p.bg === "w" && p.bw0 != null && p.bw1 != null ? [p.bw0, p.bw1, p.bw2, p.bw3].flatMap((v, i) => (v == null ? [] : [`&bg${i}=${v}`])).join("") : "";
  if (!d || p._a.data.length !== 1 || !(d.scans > 1) || (d.diff && !back) || p.uv) return null;
  const W = /** @type {any} */ (window).WORKFLOW, w = await W.windowScans(p, item, W.extractSpecData(p).isLr);
  if (!w || !w.on.length) return null;
  const r = await fetch(`api/specions?k=${item.f?.k ?? p.k}&level=${p.level || 1}&min_rel=${floor(thr)}${back}&scans=${ranges(w.on.map((/** @type {number} */ j) => w.t.sid[j]))}`);
  const a = r.ok ? await r.json() : null;
  if (!a || !Array.isArray(a.ions)) return null;
  // both lists are in order of m/z: each peak takes the nearest ion, no farther than the rounding of the two answers
  const tol = a.mode === "hr" ? 1.5e-3 : 0.06, ions = a.ions; let i = 0;
  const at = Array.from(d.mz, (/** @type {number} */ m) => {
    while (i + 1 < ions.length && Math.abs(ions[i + 1].mz - m) <= Math.abs(ions[i].mz - m)) i++;
    return ions[i] && Math.abs(ions[i].mz - m) <= tol ? ions[i] : null;
  });
  return { d, thr: floor(thr), n: a.scans, at };
}

/** The header and the cells to add to the rows of the peaks `ix`. @param {{ n: number, at: any[] }} q @param {number[]} ix */
export function columns(q, ix) {
  const num = (/** @type {number | null} */ v, /** @type {number} */ nd) => (v == null ? "" : I18N.num(v, nd));
  return {
    head: [I18N.t("tabp.c.scans", { n: q.n }), I18N.t("tabp.c.rsd"), I18N.t("tabp.c.z"), I18N.t("tabp.c.iso")],
    body: ix.map(j => { const r = q.at[j]; return r ? [String(r.scans), num(r.rsd, 1), num(r.charge, 0), r.isotope == null ? "" : r.isotope ? "M+" + r.isotope : "M"] : ["", "", "", ""]; }),
  };
}
export { floor };
