// @ts-check
// The Libraries tab's search, loaded by the library worker when it is first asked: one MatchSet (mzlab-lib-wasm) over the libraries that are on and one `libmatch/1`
// text back (mzlab_lib::libmatch_req, also `mzlab-cli spectrum match`). It is opened for the search and freed after it. `h` holds the worker's own helpers.

/** The InChIKey skeletons of known contaminants (`contaminants/1`, built in CI, never in git): read once; a site without the file, or offline, simply flags nothing. */
let keys = /** @type {Promise<any[] | null> | null} */ (null);
const contaminants = () => keys || (keys = fetch(new URL("contaminanti/chiavi.json", import.meta.url)).then(r => (r.ok ? r.json() : null)).then(d => (d && d.format === "contaminants/1" && Array.isArray(d.entries) ? d.entries : null)).catch(() => null));

/** @param {any} m the message (peaks, prec, pol, tol, frag, top, ids, rt, chrom, mode; ei, ri, riWindow for a spectrum with no precursor) @param {any} h the worker's helpers */
export async function runMatch(m, h) {
  const { ids, wIds, pending, byId } = await h.selection(m);
  if (!wIds.length && !pending) return { text: "", libs: 0 };
  const w = await h.wasm(); if (!w) throw h.needWasm();
  const cont = m.noCont || m.ei ? null : await contaminants();      // `noCont`: the quick first answer of the spectrum header flags nothing and fetches nothing
  /** @type {Blob[]} */ const blobs = []; for (const id of wIds) blobs.push(await h.mzlibBlob(id));
  const readers = blobs.map((b, k) => (h.CARTELLA.isFolderId(wIds[k]) ? h.FOLD.dir.reader(b) : h.blobReader(b)));
  const set = w.MatchSet.open(readers, Float64Array.from(blobs, b => b.size), w.total_cache_budget(h.smallDevice()) / Math.max(1, wIds.length)), [mz, it] = h.arrays(m.peaks);
  try {
    const text = set.matchText(JSON.stringify({ ...(m.ei ? { ei: true, ri: m.ri ?? undefined, ri_window: m.riWindow ?? undefined } : { prec: m.prec }), pol: m.pol, mz: [...mz], it: [...it], tol: m.tol.v, tol_unit: h.ppmOf(m.tol) ? "ppm" : "da", frag_da: m.ei ? undefined : m.frag, top: m.top || 15, rt: typeof m.rt === "number" ? m.rt : null, chrom: m.chrom || "", mode: m.mode === "analog" ? "analog" : "exact", adduct: m.adduct || undefined, contaminants: cont || undefined, polymers: m.ei ? undefined : true, compare: Array.isArray(m.compare) ? m.compare : undefined, flags: m.fl ? true : undefined, ms1: m.fl ? m.fl.ms1 : undefined, blank: m.fl ? m.fl.blank : undefined, contaminant_entropy_min: m.contEnt, contaminant_peaks_min: m.contPeaks, names: wIds.map((/** @type {string} */ id) => byId.get(id).name) }));
    return { text, libs: ids.length, ids: wIds };    // `ids` in the order of the document's `libraries`: the page matches a library by id, not by its name
  } finally { set.free(); }
}

/** The peaks of query `n` of `searchAll`: its own pairs, or views of the two arrays of the message (libreria-tutti.js pack), copied only where a peak without m/z or intensity goes.
 * @param {any} m the message @param {number} n @param {(peaks: number[][]) => Float64Array[]} arrays the worker's helper @returns {Float64Array[]} */
export function peaksAt(m, n, arrays) {
  if (!m.off) return arrays(m.queries[n].peaks);
  const mz = m.mz.subarray(m.off[n], m.off[n + 1]), it = m.it.subarray(m.off[n], m.off[n + 1]), ok = (/** @type {unknown} */ _, /** @type {number} */ j) => it[j] > 0 && mz[j] > 0;
  return mz.every(ok) ? [mz, it] : [mz.filter(ok), it.filter(ok)];
}

/** «Identify all the MS2»: the contaminant flag and level of the best hit of each row, from the engine (`libmatch/1` `contaminant`, the same bytes as `spectrum match --contaminants`), not decided in the page.
 * Only the rows whose best InChIKey skeleton is in the set are asked, in one open set; a row stays as it is when the engine finds no such compound. Nothing is hidden or reordered. */
export async function contRows(/** @type {any} */ m, /** @type {any} */ h, /** @type {any[]} */ rows) {
  try { await contRowsRun(m, h, rows); } catch (e) { console.warn("contaminant level:", e); }    // a failure leaves the rows as they are
}
async function contRowsRun(/** @type {any} */ m, /** @type {any} */ h, /** @type {any[]} */ rows) {
  const cont = await contaminants(); if (!cont) return;
  const known = new Set(cont.map((/** @type {any} */ e) => e[0])), todo = rows.filter(r => r.ik && known.has(String(r.ik).slice(0, 14).toUpperCase()));
  if (!todo.length) return;
  const { wIds, byId } = await h.selection(m), w = await h.wasm(); if (!w || !wIds.length) return;
  /** @type {Blob[]} */ const blobs = []; for (const id of wIds) blobs.push(await h.mzlibBlob(id));
  const readers = blobs.map((b, k) => (h.CARTELLA.isFolderId(wIds[k]) ? h.FOLD.dir.reader(b) : h.blobReader(b)));
  const set = w.MatchSet.open(readers, Float64Array.from(blobs, b => b.size), w.total_cache_budget(h.smallDevice()) / Math.max(1, wIds.length));
  try {
    const at = new Map(); m.queries.forEach((/** @type {any} */ q, /** @type {number} */ i) => { if (!at.has(q.key)) at.set(q.key, i); });
    for (const r of todo) {
      const i = at.get(r.key); if (i === undefined) continue;
      const Q = m.queries[i], [mz, it] = peaksAt(m, i, h.arrays), ik = String(r.ik).slice(0, 14).toUpperCase();
      const doc = JSON.parse(set.matchText(JSON.stringify({ prec: Q.prec, pol: Q.pol, mz: [...mz], it: [...it], tol: m.tol.v, tol_unit: h.ppmOf(m.tol) ? "ppm" : "da", frag_da: m.frag, top: 15, rt: typeof Q.rt === "number" ? Q.rt : null, mode: "exact",
        contaminants: cont.filter((/** @type {any} */ e) => e[0] === ik), contaminant_entropy_min: m.contEnt, contaminant_peaks_min: m.contPeaks, names: wIds.map((/** @type {string} */ id) => byId.get(id).name) })));
      const c = (doc.compounds || []).find((/** @type {any} */ x) => String(x.inchikey14 || "").toUpperCase() === ik && x.contaminant);
      if (c) r.cont = c.contaminant;
    }
  } finally { set.free(); }
}
