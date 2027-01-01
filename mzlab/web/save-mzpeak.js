// @ts-check
// «mzPeak» and «MGF (MS/MS)» of the download menus (CONV.saveAs of conversione.js) and «Save as …» of the menu of an mzML in the list of the files: the files of
// `mzlab-cli file mzpeak` (HUPO-PSI, draft 0.9), `file mgf` and `file mzml` (the mzML written again). Browser: the module `valida` writes them from the mzML in OPFS (lettori-worker.js, op `mzpeak`);
// desktop app: the native engine (rpc `mzpeak`). Same bytes.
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

/** the file of the mzML `mzml` in the format `fmt` ("mzpeak", "mgf" or "mzml"), called `title` in it; the app answers with an empty Blob that carries `mzlabId` */
function write(/** @type {string} */ fmt, /** @type {string} */ name, /** @type {string} */ title, /** @type {any} */ mzml, /** @type {(p: any) => void} */ tell, /** @type {AbortSignal} */ signal) {
  if (W.MZLAB_DESKTOP) return W.MZLAB_RUST.nativeToMzpeak(name, title, mzml.mzlabId, tell, signal, fmt);
  return W.LETTORI_MOD.toMzpeak(mzml, title, `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}.${fmt}`, tell, signal, fmt);
}

/** a message on the file `file`: in the box of the loading or, when a graph covers it, as a toast */
function tell(/** @type {HTMLElement} */ box, /** @type {string} */ text) {
  if (!box.checkVisibility?.() && W.toast) { W.toast(text, 12000); return; }
  const d = document.createElement("div"); d.className = "fail"; d.setAttribute("role", "status"); d.textContent = text; box.appendChild(d);
}

async function one(/** @type {string} */ name, /** @type {string} */ fmt) {
  const box = document.getElementById("up"), mzml = await source(name);
  if (!mzml || !box) return false;
  await CONV.syncNames();
  const stem = CONV.nameOf(name).replace(/\.mzML$/i, ""), g = await ConvUI.card(box, [1]);
  // an mzML written again has a name of its own: the save dialog of the app must not offer to replace the original
  const file = fmt === "mzml" ? `${stem}-reindexed.mzML` : `${stem}.${fmt}`, ui = g.start(1, file);
  try {
    const out = await write(fmt, name, stem + ".mzML", mzml, ui.update, g.signal);
    ui.done(); g.end();
    let saved = true;
    if (!W.MZLAB_DESKTOP) saveBlob(out, file, 60000);
    else try { saved = !!await W.MZLAB_SAVE_MZML(out.mzlabId, file); } catch (e) { await loadScript("m:conversione-carta.js"); W.CONVSAVEFAILED(e, file); return false; }
    if (saved && out.mzlabLost) tell(box, I18N.t("files.mzml.lost", { name: file, n: out.mzlabLost }));
    return saved;
  } catch (e_) {
    const e = /** @type {any} */ (e_);
    ui.done(); g.end();
    if (!e.cancelled) tell(box, `${file}: ${e.json ? I18N.err(e.json).message : String(e.message || e)}`);
    return false;
  }
}

W.MZPEAK = {
  /** saves the files `names` in the format `fmt` one after the other (a pause between browser downloads, a dialog each in the app) */
  async save(/** @type {string[]} */ names, fmt = "mzpeak") {
    const off = LAVORI.hold("convert");      // leaving the page before a file is saved loses it
    try {
      for (const [i, n] of names.entries()) {
        if (i && !W.MZLAB_DESKTOP) await new Promise(r => setTimeout(r, 400));
        await one(n, fmt);
      }
    } finally { off(); }
  },
};
