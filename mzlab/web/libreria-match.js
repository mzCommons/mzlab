// @ts-check
// The Libraries tab's search, loaded by the library worker when it is first asked: one MatchSet (mzlab-lib-wasm) over the libraries that are on and one `libmatch/1`
// text back (mzlab_lib::libmatch_req, also `mzlab-cli spectrum match`). It is opened for the search and freed after it. `h` holds the worker's own helpers.

const MAX_LIBS = 16;      // `libset::MAX_LIBS`: what one set holds
/** The libraries `ids` opened as one set; the caller frees it. */
async function openSet(/** @type {any} */ h, /** @type {any} */ w, /** @type {string[]} */ ids) {
  /** @type {Blob[]} */ const blobs = []; for (const id of ids) blobs.push(await h.mzlibBlob(id));
  const readers = blobs.map((b, k) => (h.CARTELLA.isFolderId(ids[k]) ? h.FOLD.dir.reader(b) : h.blobReader(b)));
  return w.MatchSet.open(readers, Float64Array.from(blobs, b => b.size), w.total_cache_budget(h.smallDevice()) / Math.max(1, ids.length));
}

/** The InChIKey skeletons of known contaminants (`contaminants/1`, built in CI, never in git): read once; a site without the file, or offline, simply flags nothing. */
let keys = /** @type {Promise<any[] | null> | null} */ (null);
const contaminants = () => keys || (keys = fetch(new URL("contaminanti/chiavi.json", import.meta.url)).then(r => (r.ok ? r.json() : null)).then(d => (d && d.format === "contaminants/1" && Array.isArray(d.entries) ? d.entries : null)).catch(() => null));

/** The isolation window of the scan, as `spectrum match` takes it. In a DIA scan without a chosen MS1 peak the precursor can be anywhere in it, so the engine searches all of it;
 * with a precursor the engine joins the isotope peaks of the fragments when the window holds M+1 (docs/agenti/library-isotopes.md). */
const windowOf = (/** @type {any} */ m) => { const w = m.ei ? null : m.isolation; return w ? { acquisition: w.acquisition, window_lo: w.lo, window_hi: w.hi, ms1_mz: w.source === "ms1_peak" ? m.prec : undefined } : {}; };

// Only a caller with an explicit link can supply survey evidence. Never derive it from flags.ms1.
function surveyOf(/** @type {any} */ m) {
  if (m.coisolation === undefined) return {};
  return { source_id: m.source_id, scan_id: m.scan_id, coisolation: m.coisolation };
}

/** @param {any} m the message (peaks, prec, pol, tol, frag, top, ids, rt, chrom, mode, isolation, charge; ei, ri, riWindow, alkanes for a spectrum with no precursor) @param {any} h the worker's helpers */
export async function runMatch(m, h) {
  const { ids, wIds, pending, byId } = await h.selection(m);
  if (!wIds.length && !pending) return { text: "", libs: 0 };
  const w = await h.wasm(); if (!w) throw h.needWasm();
  const cont = m.noCont || m.ei ? null : await contaminants();      // `noCont`: the quick first answer of the spectrum header flags nothing and fetches nothing
  const [mz, it] = h.arrays(m.peaks), one = async (/** @type {string[]} */ part) => {
    const set = await openSet(h, w, part);
    try { return set.matchText(JSON.stringify({ ...(m.ei ? { ei: true, ri: m.ri ?? undefined, ri_window: m.riWindow ?? undefined, alkanes: m.alkanes } : { prec: m.prec }), ...windowOf(m), ...surveyOf(m), charge: m.charge || undefined, pol: m.pol, mz: [...mz], it: [...it], tol: m.tol.v, tol_unit: h.ppmOf(m.tol) ? "ppm" : "da", frag_da: m.ei ? undefined : m.frag, top: m.top || 15, rt: typeof m.rt === "number" ? m.rt : null, chrom: m.chrom || "", mode: m.mode === "analog" ? "analog" : "exact", adduct: m.adduct || undefined, contaminants: cont || undefined, polymers: m.ei ? undefined : true, compare: Array.isArray(m.compare) ? m.compare : undefined, flags: m.fl ? true : undefined, ms1: m.fl ? m.fl.ms1 : undefined, blank: m.fl ? m.fl.blank : undefined, contaminant_entropy_min: m.contEnt, contaminant_peaks_min: m.contPeaks, names: part.map((/** @type {string} */ id) => byId.get(id).name) })); } finally { set.free(); }
  };
  // the quick answer keeps one hit: over the limit of a set the libraries are asked in groups and the best first compound stays
  if (m.noCont && wIds.length > MAX_LIBS) {
    let text = "", first = /** @type {any} */ (null);
    for (let i = 0; i < wIds.length; i += MAX_LIBS) {
      const doc = await one(wIds.slice(i, i + MAX_LIBS)), c = JSON.parse(doc).compounds[0];
      if (!text || (c && (!first || ahead(c, first)))) { text = doc; first = c || first; }
    }
    return { text, libs: ids.length };
  }
  return { text: await one(wIds), libs: ids.length, ids: wIds };    // `ids` in the order of the document's `libraries`: the page matches a library by id, not by its name
}
/** Whether compound `a` ranks before `b`, as the engine orders them (matchres/group.rs): a measured spectrum before a computed one, then the higher score. */
const ahead = (/** @type {any} */ a, /** @type {any} */ b) => {
  const rank = (/** @type {any} */ c) => Number(c.badge === "in_silico");
  return (rank(a) - rank(b) || b.spectra[0].entropy - a.spectra[0].entropy) < 0;
};

/** The peaks of query `n` of `searchAll`: its own pairs, or views of the two arrays of the message (libreria-tutti.js pack), copied only where a peak without m/z or intensity goes.
 * @param {any} m the message @param {number} n @param {(peaks: number[][]) => Float64Array[]} arrays the worker's helper @returns {Float64Array[]} */
export function peaksAt(m, n, arrays) {
  if (!m.off) return arrays(m.queries[n].peaks);
  const mz = m.mz.subarray(m.off[n], m.off[n + 1]), it = m.it.subarray(m.off[n], m.off[n + 1]), ok = (/** @type {unknown} */ _, /** @type {number} */ j) => it[j] > 0 && mz[j] > 0;
  return mz.every(ok) ? [mz, it] : [mz.filter(ok), it.filter(ok)];
}

/** «Identify all the MS2»: the contaminant flag and level of the best hit of each row, from the engine (`libmatch/1` `contaminant`, the same bytes as `spectrum match --contaminants`), not decided in the page.
 * Only the rows whose best InChIKey skeleton is in the set are asked, each in the library of its best hit (`libs[k]`: the library id of row k), one library open at a time: the number of libraries has no limit.
 * A row stays as it is when the engine finds no such compound. Nothing is hidden or reordered. @returns {Promise<number>} the rows whose flag could not be read: the page says it */
export async function contRows(/** @type {any} */ m, /** @type {any} */ h, /** @type {any[]} */ rows, /** @type {string[]} */ libs) {
  const cont = await contaminants(); if (!cont) return 0;
  const known = new Set(cont.map((/** @type {any} */ e) => e[0])), keyOf = (/** @type {any} */ r) => String(r.ik || "").slice(0, 14).toUpperCase();
  const todo = /** @type {Map<string, number[]>} */ (new Map()); let missed = 0;
  rows.forEach((r, n) => { if (known.has(keyOf(r))) { const l = todo.get(libs[n]); if (l) l.push(n); else todo.set(libs[n], [n]); } });
  if (!todo.size) return 0;
  const w = await h.wasm();
  for (const [id, list] of todo) {
    let set = /** @type {any} */ (null), done = 0;
    try {
      set = await openSet(h, w, [id]);
      for (const n of list) {
        const Q = m.queries[n], [mz, it] = peaksAt(m, n, h.arrays), ik = keyOf(rows[n]);
        const doc = JSON.parse(set.matchText(JSON.stringify({ prec: Q.prec, pol: Q.pol, ...(Q.half ? {} : windowOf(Q)), charge: Q.z || undefined, mz: [...mz], it: [...it], tol: Q.half || m.tol.v, tol_unit: !Q.half && h.ppmOf(m.tol) ? "ppm" : "da", frag_da: m.frag, top: 15, rt: typeof Q.rt === "number" ? Q.rt : null, mode: "exact",
          contaminants: cont.filter((/** @type {any} */ e) => e[0] === ik), contaminant_entropy_min: m.contEnt, contaminant_peaks_min: m.contPeaks })));
        const c = (doc.compounds || []).find((/** @type {any} */ x) => String(x.inchikey14 || "").toUpperCase() === ik && x.contaminant);
        if (c) rows[n].cont = c.contaminant;
        done++;
      }
    } catch (e) { missed += list.length - done; console.warn("contaminant level:", e); }    // these rows stay as they are, counted
    finally { if (set) set.free(); }
  }
  return missed;
}
