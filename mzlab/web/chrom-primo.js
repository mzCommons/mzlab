// @ts-strict
// Order of the first requests to the engine after «Carica dati»: it answers one at a time, so the first chromatogram is asked for before what only completes the graphs
// (the series list of an instrument log waits for `ready`), and a provisional TIC is replaced by ONE real request however many redraws ask meanwhile. Used by getChrom (explore.js) and registro-serie.js.
const CHROM1 = (() => {
  /** @type {() => void} */ let open = () => {};
  const ready = new Promise(r => { open = () => r(undefined); });
  /** @type {Map<string, Promise<any>>} */ const asked = new Map();
  return {
    // no chromatogram within 3 s of a wait: the others go
    get ready() { setTimeout(open, 3000); return ready; },
    /** a chromatogram request was sent: the others follow. @template T @param {Promise<T>} r @returns {Promise<T>} */
    sent(r) { open(); return r; },
    /** `make()` sends the real request that replaces a provisional TIC, once per key until it ends */
    once(/** @type {string} */ key, /** @type {() => Promise<any>} */ make) { if (!asked.has(key)) asked.set(key, make().finally(() => asked.delete(key))); open(); },
    /** the real chromatograms still on their way have come (or failed); null when no provisional TIC is on screen */
    late: () => asked.size ? Promise.allSettled(asked.values()) : null,
    clear() { asked.clear(); },
  };
})();

/** the base peak chromatogram with the m/z of the base peak of every point (`withmz=1`); the parameters of getChrom (the kind is always bpc), so the two are interchangeable */
const getBpcMz = (/** @type {string | number} */ k, /** @type {string} */ _kind, /** @type {number} */ lv, /** @type {number | string | undefined} */ mz0, /** @type {number | string | undefined} */ mz1, /** @type {unknown} */ prec, /** @type {string | undefined} */ filt, /** @type {number | null | undefined} */ ptol) =>
  CHROM1.sent(memo(`c${k}|bpc|${lv}|${mz0 ?? ""}|${mz1 ?? ""}|${prec ?? ""}|${filt ?? ""}|${ptol ?? ""}|m`, () => J(`api/chrom?k=${k}&kind=bpc&level=${lv}` + (mz0 != null ? `&mz0=${mz0}` : "") + (mz1 != null ? `&mz1=${mz1}` : "") + (prec ? `&prec=${prec}` + (ptol ? `&ptol=${ptol}` : "") : "") + FT(filt) + "&withmz=1")));
