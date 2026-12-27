// @ts-check
"use strict";
// Library files dropped anywhere in the window (lazy, loaded by drop-unico.js at the first page-wide drop): they go to the spectral libraries, the rest to the data list.
window.DROPLIB = (() => {
  /** a library file is known by its content, not only by its name: MSP «Name:» with «Num Peaks:», MGF «BEGIN IONS», a JSON with a «peaks» list (the formats of the library reader) */
  const isLibrary = async (/** @type {File} */ f) => {
    // a .mzlib is a library by its name: the writer checks its header before it replaces a stored library (MZLIB-SAFE-ADD)
    if (/\.mzlib$/i.test(f.name)) return true;
    if (/\.(msp|msl|jsonl|ndjson)$/i.test(f.name)) return true;
    // an MGF is the peak lists of a run when its spectra have a time and no compound (peak-text.md)
    if (/\.mgf$/i.test(f.name)) { const t = await f.slice(0, 65536).text(); return !/^RTINSECONDS=/im.test(t) || /^(NAME|SMILES|INCHI|INCHIKEY|COMPOUND_?NAME|SPECTRUMID)=\s*[^\s]/im.test(t); }
    if (!/\.(json|txt)$/i.test(f.name)) return false;
    const t = (await f.slice(0, 4096).text()).replace(/^\uFEFF/, "");
    if (/"schema"\s*:\s*"msn-graph\//.test(t)) return false;     // a saved fragmentation graph has «peaks» too: it opens through its own reader
    return /^\s*BEGIN IONS/im.test(t) || (/^\s*name\s*:/im.test(t) && /^\s*num[ _-]?peaks\s*:/im.test(t)) || (/^\s*[[{]/.test(t) && /"(peaks|peaks_?json|spectrum)"/i.test(t));
  };
  const split = async (/** @type {File[]} */ files) => {
    /** @type {File[]} */ const libs = [], rest = [];
    for (const f of files) ((await isLibrary(f).catch(() => false)) ? libs : rest).push(f);
    return { libs, rest };
  };
  const add = async (/** @type {File[]} */ libs) => {
    window.toast(I18N.t("drop.lib.loading"));
    try {
      // the Libraries window may not exist yet: the request to keep the storage is made here (it is optional, a refusal changes nothing).
      // Not awaited: Firefox asks the person, and the promise stays open until the answer
      import("./archivio.js").then(m => m.persistOnce()).catch(() => {});
      const r = await window.LIB.addFiles(libs);
      if (r.ok.length) window.toast(I18N.t("drop.lib.loaded"));
    } catch (e) { window.toast(String(/** @type {Error} */ (e).message || e)); }
  };
  return { split, add, isLibrary };
})();
