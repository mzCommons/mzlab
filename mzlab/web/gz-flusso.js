// @ts-check
// A .mzML.gz, .mzXML.gz or .mea.gz picked on the site (docs/agenti/readers-open.md, «gzip»): the worker of the engine inflates it piece by piece into OPFS (`rust-carica.js` putGz /
// gunzipTo), never whole in memory. An mzML becomes a plain upload (a stand-in File named without .gz); an mzXML or a .mea becomes a sample read as it is, as the plain file does.
// Without the stream (no sync handles of OPFS, `?gz=memoria`) a .mzML.gz takes the older path, inflated in memory by the module `aperti`, with a notice. Loaded by shell.js.

const W = /** @type {any} */ (window);
const FORCE_MEMORY = /[?&]gz=memoria\b/.test(location.search);
/** sizes from which the in-memory path warns (the module holds the whole inflated file) */
const WARN_BYTES = 50 << 20;

/** the first bytes of the inflated file as text, `n` at most, read through DecompressionStream and stopped there ("" when the browser has no DecompressionStream) */
async function head(/** @type {Blob} */ f, /** @type {number} */ n) {
  if (typeof DecompressionStream !== "function") return "";
  const rd = f.stream().pipeThrough(new DecompressionStream("gzip")).getReader(), parts = [];
  let got = 0;
  try {
    while (got < n) { const { done, value } = await rd.read(); if (done) break; parts.push(value); got += value.length; }
  } catch (_) { /* a cut or broken stream: what it gave */ }
  rd.cancel().catch(() => {});
  return new TextDecoder().decode(new Uint8Array(await new Blob(parts).slice(0, n).arrayBuffer()));
}

export const GZFLUSSO = {
  isGz: (/** @type {string} */ name) => /\.(mzml|mzxml|mea)\.gz$/i.test(name),
  /** the worker of the engine can stream the gzip into OPFS: the site's engine (not the app, which reads the .gz natively) with sync handles */
  stream() {
    if (FORCE_MEMORY || W.MZLAB_DESKTOP || !W.MZLAB_BROWSER) return false;
    const C = W.CAPACITA;
    return !C || C.ha("opfsSync");
  },
  /** true when the inflated head of a .mzML.gz has MS-Numpress arrays: that file keeps the module's path (it rewrites them) */
  async numpress(/** @type {File} */ f) {
    const M = W.LETTORI_MOD;
    if (!M) return false;
    // 1 MB of the inflated head is enough unless the first spectrum with points enough ends later (then up to the 16 MB `variante` reads)
    let t = await head(f, 1 << 20);
    if (t.includes("<mzML") && !M.longSpectrum(t) && t.length >= 1 << 20) t = await head(f, 16 << 20);
    return (await M.variante(new File([t], f.name.replace(/\.gz$/i, "")))) === "aperti";
  },
  /** the File the upload sends for a .mzML.gz: named as its mzML, its bytes are the gzip; lr.js passes `gz` to the worker */
  stand(/** @type {File} */ f) {
    const s = new File([f], f.name.replace(/\.gz$/i, ""), { lastModified: f.lastModified });
    Object.defineProperty(s, "mzlabGz", { value: { name: f.name, size: f.size } });
    return s;
  },
  /** the sample `name` of a .mzXML.gz or .mea.gz: read as the file given plain (nativo.js), but the worker inflates its member into the storage in place of copying it (`gz`, rust-nativo.js `put`) */
  native(/** @type {File} */ f, /** @type {string} */ name) {
    const s = NATIVO.sample(name, NATIVO.key(f.name), [{ name: f.name.replace(/\.gz$/i, ""), blob: f, gz: true }], 0, 1, false);
    CONV.meta.delete(name);      // no sample name to ask the reader for: it cannot open the .gz
    return s;
  },
  /** the notice of the in-memory path for a big .mzML.gz (the whole inflated file must fit in the memory of the module), else "" */
  memoryNote(/** @type {File} */ f) {
    return f.size >= WARN_BYTES ? W.I18N.t("load.note.gzMemory", { name: f.name, mb: Math.round(f.size / 1048576) }) : "";
  },
};
/** @type {any} */ (window).GZFLUSSO = GZFLUSSO;
export default GZFLUSSO;
