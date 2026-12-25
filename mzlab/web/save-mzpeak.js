// @ts-check
// «mzPeak» of the download menus (CONV.saveAs of conversione.js) and «Save as mzPeak» of the menu of an mzML in the list of the files: the archive of `mzlab-cli file mzpeak`
// (HUPO-PSI, draft 0.9). Browser: the module `valida` writes it from the mzML in OPFS (lettori-worker.js, op `mzpeak`); desktop app: the native engine (rpc `mzpeak`). Same bytes.
// Module loaded by loadScript on the first use.
import { get } from "./archivio.js";

const W = /** @type {any} */ (globalThis);

/** the mzML of `name`: the one of a maker's file, written now with lossless arrays if it is not there yet, or the file the user opened; null when it was cancelled or failed */
async function source(/** @type {string} */ name) {
  const had = CONV.compression;
  if (!CONV.has(name)) return W.MZLAB_DESKTOP ? new Blob([]) : await get("files", name) || null;
  CONV.compression = "standard";
  try {
    const mzml = CONV.held(name) || (CONV.writes(name) ? await CONV.make(name) : null);
    return mzml && (W.MZLAB_DESKTOP || await CONV.valid(mzml, name)) ? mzml : null;
  } finally { CONV.compression = had; CONV.paintSizes(); }
}

/** the archive of the mzML `mzml`, called `title` in it; the app answers with an empty Blob that carries `mzlabId` */
function write(/** @type {string} */ name, /** @type {string} */ title, /** @type {any} */ mzml, /** @type {(p: any) => void} */ tell, /** @type {AbortSignal} */ signal) {
  if (W.MZLAB_DESKTOP) return W.MZLAB_RUST.nativeToMzpeak(name, title, mzml.mzlabId, tell, signal);
  return W.LETTORI_MOD.toMzpeak(mzml, title, `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}.mzpeak`, tell, signal);
}

async function one(/** @type {string} */ name) {
  const box = document.getElementById("up"), mzml = await source(name);
  if (!mzml || !box) return false;
  await CONV.syncNames();
  const stem = CONV.nameOf(name).replace(/\.mzML$/i, ""), g = await ConvUI.card(box, [1]), ui = g.start(1, stem + ".mzpeak");
  try {
    const out = await write(name, stem + ".mzML", mzml, ui.update, g.signal);
    ui.done(); g.end();
    if (W.MZLAB_DESKTOP) return !!await W.MZLAB_SAVE_MZML(out.mzlabId, stem + ".mzpeak");
    saveBlob(out, stem + ".mzpeak", 60000);
    return true;
  } catch (e_) {
    const e = /** @type {any} */ (e_);
    if (e.cancelled) ui.done(); else ui.fail(e.json ? I18N.err(e.json).message : String(e.message || e));
    g.end(); return false;
  }
}

W.MZPEAK = {
  /** saves the files `names` one after the other (a pause between browser downloads, a dialog each in the app) */
  async save(/** @type {string[]} */ names) {
    const off = LAVORI.hold("convert");      // leaving the page before a file is saved loses it
    try {
      for (const [i, n] of names.entries()) {
        if (i && !W.MZLAB_DESKTOP) await new Promise(r => setTimeout(r, 400));
        await one(n);
      }
    } finally { off(); }
  },
};
