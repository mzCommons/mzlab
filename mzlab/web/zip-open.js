// @ts-check
// A .zip dropped on the site (docs/agenti/zip-open.md): the worker zip-worker.js unpacks the mass-spectrometry files it holds into OPFS (the .wasm `zip`, `mzlab_core::zipread`, the same
// code as `mzlab-cli file unzip`), and each one goes on as if it had been dropped itself (a file of a .d or .raw folder with the folder it came from). Whatever the archive cannot give
// is one error of the batch notice (rep.errs). The desktop app inflates the archive natively (`State::pick_zip`) and hands over a stand-in carrying `mzlabZipError` when it failed.
// The temporary files are named gz~<page>~..., so a page that closed leaves nothing a later start does not remove (rust-carica.js gzClean). Loaded by shell.js.

const W = /** @type {any} */ (window);
const SID = Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
let locked = false;
const hold = () => {
  if (locked || !navigator.locks) return;
  locked = true;
  navigator.locks.request("mzlab-gzses:" + SID, () => new Promise(() => {})).catch(() => { locked = false; });
};
let n = 0;
/** @type {string[]} */ const temps = [];

/** the room the browser still gives this site, the limit of what an archive may unpack to */
async function room() {
  try { const e = await navigator.storage.estimate(); return Math.max(0, Math.floor(0.9 * ((e.quota || 0) - (e.usage || 0)))) || Number.MAX_SAFE_INTEGER; } catch (_) { return Number.MAX_SAFE_INTEGER; }
}

/** one archive: its files, or the error (an `{error_key, params}`) @param {File} zip */
function open(zip) {
  return new Promise(async (ok, no) => {
    const w = new Worker(new URL("zip-worker.js", import.meta.url), { type: "module" });
    w.onmessage = e => { w.terminate(); e.data.error ? no(e.data.error) : ok(e.data); };
    w.onerror = e => { w.terminate(); no({ error_key: "err.run.input", params: { detail: e.message || "the zip worker failed" } }); };
    w.postMessage({ id: 1, blob: zip, name: zip.name, tag: `${SID}~${++n}`, max: await room() });
  });
}

/** the first entry of a copy of the saved work (esporta-dati.js) is its manifest: told from any other .zip by its first bytes @param {File} f */
async function isCopy(f) {
  const b = new Uint8Array(await f.slice(0, 64).arrayBuffer());
  return b[0] === 0x50 && b[1] === 0x4B && b[2] === 3 && b[3] === 4 && new TextDecoder().decode(b.subarray(30, 44)) === "manifesto.json";
}

/** the batch with every .zip replaced by the files it holds; a zip that fails is in `rep.errs` @param {File[]} files @param {{ errs: Record<string, string[]> }} rep */
async function expand(files, rep) {
  hold();
  const out = [];
  const fail = (/** @type {File} */ f, /** @type {any} */ j) => { const m = j.message || W.I18N.err(j).message; (rep.errs[m] = rep.errs[m] || []).push(f.name); };
  // a stand-in of what could not be read goes into the notice of the batch
  const told = (/** @type {File} */ f) => {
    const j = /** @type {any} */ (f).mzlabZipError;
    if (!j) return false;
    try { fail(f, JSON.parse(j)); } catch (_) { fail(f, { error_key: "err.zip.bad", params: { detail: "unknown" } }); }
    return true;
  };
  for (const f of files) {
    if (told(f)) continue;
    if (!/\.zip$/i.test(f.name)) { out.push(f); continue; }
    try {
      // a copy of the user's saved work, not samples: importa-dati.js asks and restores it
      if (await isCopy(f)) { await (await import("./importa-dati.js")).open(f); continue; }
      const r = await open(f);
      for (const [name, file] of r.files) {
        const slash = name.lastIndexOf("/"), base = name.slice(slash + 1), dir = slash < 0 ? "" : name.slice(0, slash + 1);
        const g = new File([file], base, { lastModified: f.lastModified });
        out.push(CartCarica.setDir(g, dir));
        temps.push(file.name);
      }
    } catch (e) { fail(f, e); }
  }
  // a .D or Waters .raw folder of the archive, or a Bruker flex sample, is one sample, as when the folder itself is dropped
  const wr = WatersRaw.group(out), ag = AgilentD.group(wr.rest);
  return [...ag.rest, ...[...await AgilentD.toMzml(ag.runs), ...await WatersRaw.toMzml(wr.runs)].filter(f => !told(f))];
}

/** the temporary files of the archives, once nothing is loading any more */
async function sweep() {
  const names = temps.splice(0);
  if (!names.length) return;
  try {
    const dir = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle("conv");
    // a file still held by a worker that was just closed waits for the next sweep
    for (const t of names) await dir.removeEntry(t).catch(e => { if (e?.name !== "NotFoundError") temps.push(t); });
  } catch (_) { /* gone, or a later start removes them */ }
}

/** the name of the next temporary files of this page, for a download that ends like an archive (public-link.js); `adopt` leaves them to the next sweep */
const tag = () => { hold(); return `${SID}~${++n}`; };
const adopt = (/** @type {string[]} */ names) => { temps.push(...names); };

export const ZIPOPEN = { expand, sweep, tag, adopt };
/** @type {any} */ (window).ZIPOPEN = ZIPOPEN;
export default ZIPOPEN;
