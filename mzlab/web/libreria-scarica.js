// @ts-check
// @ts-strict
// @ts-noany
"use strict";
// Download of the public library packages into the folder (docs/agenti/libraries.md), for the web page (the worker loads this file with importScripts; node loads it in
// tests/test_libreria_scarica.py). The desktop app does the same in Rust (crates/mzlab-desktop/src/download.rs): same catalog, same pieces, same checks.
// The catalog `static/librerie/catalogo.json` and its pieces `static/librerie/<id>/NNN.bin` come from the site itself (CSP unchanged) and are only requested on a click.
// Pieces of 4 MiB are checked one by one with their SHA-256, kept in `.mzlab/` while the package is incomplete (resume = the first piece that is missing or wrong),
// assembled into `.mzlab/<id>.new`, checked as a whole and swapped for the old `<id>.mzlib` in one step: the old package stays until the new one is verified.
// A slim package (`index: "rebuild"` in the catalog: no Flash index in the download, about a third of the bytes) gets its index from the engine between the check and
// the swap (`complete`, given by the worker); the result must be the file the catalog names in `full` (size and SHA-256), which is also what the sidecar records.


// The step of a slim package between the whole-file check and the swap: the engine adds the Flash index; what it gives must be the file the catalog names in `full`
// (the rebuild is deterministic, so this also catches a wrong rebuild). Returns the SHA-256 the sidecar records: the one of the file as installed.
async function SCARICA_INDICE(/** @type {LibDir} */ dir, /** @type {LibPkg} */ pkg, /** @type {string} */ newRel, /** @type {() => Promise<void>} */ drop,
  /** @type {((dir: LibDir, rel: string, pkg: LibPkg) => Promise<void>) | undefined} */ complete, /** @type {((p: any) => void) | undefined} */ onProgress, /** @type {AbortSignal | undefined} */ signal) {
  if (pkg.index !== "rebuild" || !pkg.full) return pkg.sha256;
  const fail = (/** @type {string} */ key, /** @type {object} */ params) => Object.assign(new Error(key), { key, params });
  if (!complete) { await drop(); throw fail("lib.err.needWasm", {}); }
  const n = pkg.pieces.length;
  if (onProgress) onProgress({ id: pkg.id, piece: n, pieces: n, bytes: pkg.size, total: pkg.size, phase: "index" });
  try { await complete(dir, newRel, pkg); } catch (e) { await drop(); throw e; }
  if (signal && signal.aborted) { await dir.remove(newRel); throw fail("lib.dl.err.cancelled", {}); }   // the verified pieces stay for a retry
  const cf = await dir.file(newRel);
  if (cf.size !== pkg.full.size || (await CARTELLA.sha256Of(cf)) !== pkg.full.sha256) { await drop(); throw fail("lib.dl.err.hash", { what: pkg.id + " index" }); }
  return pkg.full.sha256;
}

// The engine side of a slim package (the Flash index of the download is added by the worker's wasm; `mzlab_lib::build::complete_index`, same Rust function as in the app).
// `make` takes what the worker owns: the engine, its error, the OPFS probe, the two kinds of working file and `root`.
const SCARICA_ENGINE = {
  // A package imported by hand: completed in a working file of the folder (a file that has its index stays as it is), then it takes the place of the library of the same name (only then).
  importer(/** @type {any} */ c) {
    const complete = this.make(c);
    return async function readyFile(/** @type {LibDir} */ dir, /** @type {string} */ key, /** @type {File} */ file, /** @type {(what: string) => Error} */ bad) {
      const tmp = `${CARTELLA.META}/${key}.import.tmp`;
      await dir.write(tmp, file);
      try { await complete(dir, tmp, null, true); await dir.replace(tmp, key); }
      catch (e_) { await dir.remove(tmp); throw /** @type {{ key?: string }} */ (e_).key ? e_ : bad("index"); }
    };
  },
  make(/** @type {{ wasm: () => Promise<any>, needWasm: () => Error, probeOpfs: () => Promise<boolean>, openSyncFile: (name: string) => Promise<LibSync>, memFile: () => LibMem, root: () => Promise<FileSystemDirectoryHandle> }} */ c) {
    // The slim file is copied into a working file (OPFS, or memory), the engine appends the sections and the head, and the folder gets the complete file back in place of the slim one.
    // `lenient`: a file that already has its index is accepted as it is (a package imported by hand); a download must have been slim.
    return async function completePackage(/** @type {LibDir} */ dir, /** @type {string} */ rel, /** @type {LibPkg | null} */ pkg, lenient = false) {
      const w = await c.wasm(); if (!w) throw c.needWasm();
      const blob = await dir.file(rel), CH = 1 << 22, opfs = await c.probeOpfs(), id = "lib" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
      const main = opfs ? await c.openSyncFile(id + ".idx") : c.memFile(); let scratch;
      try { scratch = opfs ? await c.openSyncFile(id + ".tmp") : c.memFile(); } catch (e) { await main.close(true); throw e; }
      let file = null;
      try {
        for (let off = 0; off < blob.size; off += CH) main.write(off, new Uint8Array(await blob.slice(off, Math.min(off + CH, blob.size)).arrayBuffer()));
        const r = JSON.parse(w.complete_index(blob.size, main.read, main.write, scratch.read, scratch.write));
        if (!r.added && !lenient) throw Object.assign(new Error("not slim"), { key: "lib.err.corrupt", params: { what: pkg ? pkg.id : rel } });
        await scratch.close(true); scratch = null;
        if (opfs) { await main.close(false); file = await (await (await c.root()).getFileHandle(id + ".idx")).getFile(); } else file = /** @type {LibMem} */ (main).blob();
        await dir.write(rel, file);
      } finally {
        if (scratch) await scratch.close(true);
        if (opfs) { await main.close(true); } else await main.close(false);
      }
    };
  },
};

// a cancel during the long hash or the index: the verified pieces stay (the next try resumes), only the assembled file goes
async function cancelledAfter(/** @type {LibDir} */ dir, /** @type {string} */ newRel, /** @type {AbortSignal | undefined} */ signal) {
  if (signal && signal.aborted) { await dir.remove(newRel); throw Object.assign(new Error("lib.dl.err.cancelled"), { key: "lib.dl.err.cancelled", params: {} }); }
}

// The weekly update of the installed packages (LIB-UPDATE-AUTO, #5928; the app does the same in crates/mzlab-desktop/src/download/auto.rs). `plan` only decides: the download is
// `downloadPackage`, so the checks are those of a click and the old file stays until the new one is verified. State: `.mzlab/autoupdate.json` = {v, on, checked (ms)}; none = on, never checked.
// No catalog request when the switch is off, when the last check is under a week old or when no package of the site is installed; a server that answers (even an error) uses up the week, a missing connection does not.
const SCARICA_AUTO = (() => {
  const WEEK = 7 * 24 * 3600 * 1000, META = ".mzlab", STATE = META + "/autoupdate.json";
  const leftover = (/** @type {string} */ n) => /\.\d{3}\.piece$|\.new$|\.part$|\.import\.tmp$/.test(n);
  const json = async (/** @type {LibDir} */ dir, /** @type {string} */ rel) => { try { const f = await dir.file(rel); if (f.size > 4096) return null; const j = JSON.parse(await f.text()); return j && typeof j === "object" && !Array.isArray(j) ? j : null; } catch (e) { return null; } };
  async function readState(/** @type {LibDir} */ dir) { const j = await json(dir, STATE); return { on: !j || j.on !== false, checked: j && Number.isFinite(j.checked) ? j.checked : 0 }; }
  const writeState = (/** @type {LibDir} */ dir, /** @type {{ on: boolean, checked: number }} */ s) => dir.write(STATE, JSON.stringify({ v: 1, on: s.on, checked: s.checked }));
  // the leftovers of an interrupted download that are older than a week (a resume comes within days or never)
  async function sweep(/** @type {LibDir} */ dir, /** @type {number} */ now) {
    const old = (await dir.list(META)).filter(f => leftover(f.name) && now - f.mtime > WEEK);
    for (const f of old) await dir.remove(`${META}/${f.name}`);
    return old.length;
  }
  // [id, sha256 of the installed file] of every package of the site in the folder
  async function installed(/** @type {LibDir} */ dir) {
    const out = [];
    for (const f of await dir.list(META)) if (f.name.endsWith(".mzlib.pkg.json")) { const j = await json(dir, `${META}/${f.name}`); if (j && typeof j.id === "string") out.push([j.id, String(j.sha256 || "")]); }
    return out;
  }
  // the installed packages whose file differs from the catalog (`full` is the complete file of a slim package) and that this page can read
  function changed(/** @type {string[][]} */ have, /** @type {LibCatalog} */ cat, /** @type {number} */ reader) {
    const ids = new Set();
    for (const [id, sha] of have) { const p = cat.libraries.find(x => x.id === id); if (p && (p.full ? p.full.sha256 : p.sha256) !== sha && (p.reader_min || 1) <= reader) ids.add(id); }
    return [...ids].sort();
  }
  async function plan(/** @type {LibDir} */ dir, /** @type {() => Promise<LibCatalog>} */ fetchCatalog, /** @type {number} */ now, /** @type {number} */ reader) {
    const st = await readState(dir), out = { on: st.on, skipped: "", ids: /** @type {string[]} */ ([]), removed: await sweep(dir, now) }, have = await installed(dir);
    out.skipped = !st.on ? "off" : st.checked <= now && now - st.checked < WEEK ? "recent" : !have.length ? "none" : "";
    if (out.skipped) return out;
    /** @type {LibCatalog | null} */ let cat = null;
    try { cat = await fetchCatalog(); } catch (e_) { if (/** @type {{ key?: string }} */ (e_).key === "lib.dl.err.offline") { out.skipped = "offline"; return out; } out.skipped = "error"; }
    try { await writeState(dir, { on: true, checked: now }); } catch (e) { /* the next visit asks again */ }
    if (cat) out.ids = changed(have, cat, reader);
    return out;
  }
  // the switch of the window; the time of the last check stays
  async function setOn(/** @type {LibDir} */ dir, /** @type {boolean} */ on) { const s = await readState(dir); await writeState(dir, { on, checked: s.checked }); return { on }; }
  // the two commands of the worker: `autoplan` (only decides; `cached`: the page has just read the catalog) and `autoset` (the switch)
  const commands = (/** @type {{ FOLD: any, setFolder: (m: { mode: string }) => Promise<void>, catalogCmd: (m: { cached: boolean }) => Promise<{ cat: LibCatalog }>, reader: number }} */ c) => ({
    async autoplan(/** @type {{ cached?: boolean }} */ m) {
      if (!c.FOLD.tried) await c.setFolder({ mode: "opfs" });
      if (!c.FOLD.dir) return { on: true, skipped: "none", ids: [], removed: 0 };
      return plan(c.FOLD.dir, async () => (await c.catalogCmd({ cached: !!m.cached })).cat, Date.now(), c.reader);
    },
    async autoset(/** @type {{ on?: boolean }} */ m) { return c.FOLD.dir ? setOn(c.FOLD.dir, !!m.on) : { on: !!m.on }; },
  });
  return { WEEK, plan, setOn, sweep, changed, readState, commands };
})();

const SCARICA = (() => {
  // the highest .mzlib version this page reads (mzlab_lib::format::VERSION)
  const READER = 3;
  const TRIES = 2;
  const err = /** @type {(key: string, params?: Record<string, unknown>) => LibErr} */ ((key, params) => Object.assign(new Error(key), { key, params: params || {} }));
  const hex = (/** @type {ArrayBuffer | Uint8Array} */ u8) => [...new Uint8Array(u8)].map(x => x.toString(16).padStart(2, "0")).join("");
  const sha256 = async (/** @type {Uint8Array<ArrayBuffer>} */ u8) => hex(await crypto.subtle.digest("SHA-256", u8));
  const META = ".mzlab";
  const pieceRel = (/** @type {string} */ id, /** @type {number} */ i) => `${META}/${id}.${String(i).padStart(3, "0")}.piece`;

  // the catalog (`libraries/2`: the packages plus `sources`, the sources with their mode site|external|link): the same checks as the Rust side (`parse_catalog`): format, plain ids, pieces that belong to their package, sizes that add up
  function parseCatalog(/** @type {string} */ text) {
    /** @type {LibCatalog} */ let c; try { c = JSON.parse(text); } catch (e) { throw err("lib.dl.err.catalog", { detail: "json" }); }
    if (!c || c.format !== "libraries/2" || !Array.isArray(c.libraries)) throw err("lib.dl.err.catalog", { detail: String(c && c.format) });
    const plain = (/** @type {unknown} */ id) => typeof id === "string" && /^[A-Za-z0-9_-]+$/.test(id);
    for (const p of c.libraries) {
      if (!plain(p.id) || !Array.isArray(p.pieces) || !p.sha256 || !p.version) throw err("lib.dl.err.catalog", { detail: String(p.id) });
      for (const pc of p.pieces) if (!String(pc.file).startsWith(p.id + "/") || pc.file.includes("..") || pc.file.includes("\\") || !pc.sha256) throw err("lib.dl.err.catalog", { detail: String(pc.file) });
      if (p.pieces.reduce((s, x) => s + x.size, 0) !== p.size) throw err("lib.dl.err.catalog", { detail: "size of " + p.id });
      if (p.index != null && (p.index !== "rebuild" || !p.full || !(p.full.size > 0) || !/^[0-9a-f]{64}$/.test(String(p.full.sha256)))) throw err("lib.dl.err.catalog", { detail: "index of " + p.id });
    }
    for (const e of c.external || []) if (!plain(e.id) || !/^https:\/\//.test(e.url || "")) throw err("lib.dl.err.catalog", { detail: String(e.id) });
    c.external = c.external || []; c.sources = c.sources || [];
    return c;
  }

  // One piece: fetched, checked (size and SHA-256), fetched once more if it is wrong. An aborted request is a cancel, a refused connection is «offline».
  async function fetchPiece(/** @type {LibFetch} */ fetchFn, /** @type {string} */ url, /** @type {LibPiece} */ pc, /** @type {AbortSignal | undefined} */ signal) {
    for (let t = 1; ; t++) {
      let res;
      try { res = await fetchFn(url, { cache: "no-store", signal }); }
      catch (e_) { const e = /** @type {Lanciato} */ (e_); if (signal && signal.aborted) throw err("lib.dl.err.cancelled"); throw err("lib.dl.err.offline", { detail: String(e && e.message || e) }); }
      if (!res.ok) throw err("lib.dl.err.http", { status: res.status });
      let b; try { b = new Uint8Array(await res.arrayBuffer()); } catch (e_) { const e = /** @type {Lanciato} */ (e_); if (signal && signal.aborted) throw err("lib.dl.err.cancelled"); throw err("lib.dl.err.offline", { detail: String(e && e.message || e) }); }
      if (b.length === pc.size && (await sha256(b)) === pc.sha256) return b;
      if (t >= TRIES) throw err("lib.dl.err.hash", { what: pc.file });
    }
  }

  // Downloads and installs one package of the catalog into `dir` (a directory of libreria-cartella.js). `base` = the address the catalog was read from (folder of `catalogo.json`).
  // `onProgress({id, piece, pieces, bytes, total})`, `beforeReplace()` lets the caller let go of the old file (an open library), `fetchFn` is `fetch` (tests replace it),
  // `complete(dir, rel, pkg)` rewrites the slim file `rel` as the complete one (the engine in the worker; without it a slim package cannot be installed).
  async function downloadPackage(/** @type {{ dir: LibDir, pkg: LibPkg, base: string, signal?: AbortSignal, onProgress?: (p: { id: string, piece: number, pieces: number, bytes: number, total: number }) => void, beforeReplace?: () => unknown, exclusive?: <T>(fn: () => Promise<T>) => Promise<T>, fetchFn?: LibFetch, complete?: (dir: LibDir, rel: string, pkg: LibPkg) => Promise<void> }} */ { dir, pkg, base, signal, onProgress, beforeReplace, exclusive, fetchFn, complete }) {
    fetchFn = fetchFn || ((u, o) => fetch(u, o));
    if ((pkg.reader_min || 1) > READER) throw err("lib.dl.err.version", { id: pkg.id });
    const have = new Map((await dir.list(META)).map(f => [f.name, f.size])), n = pkg.pieces.length;
    let done = 0;
    for (let i = 0; i < n; i++) {
      if (signal && signal.aborted) throw err("lib.dl.err.cancelled");
      const pc = pkg.pieces[i], rel = pieceRel(pkg.id, i);
      let ok = false;
      if (have.get(rel.slice(META.length + 1)) === pc.size) { try { ok = (await sha256(new Uint8Array(await (await dir.file(rel)).slice(0, pc.size).arrayBuffer()))) === pc.sha256; } catch (e) { ok = false; } }
      if (!ok) await dir.write(rel, await fetchPiece(fetchFn, base + pc.file, pc, signal));
      done += pc.size;
      if (onProgress) onProgress({ id: pkg.id, piece: i + 1, pieces: n, bytes: done, total: pkg.size });
    }
    if (signal && signal.aborted) throw err("lib.dl.err.cancelled");
    const newRel = `${META}/${pkg.id}.new`, drop = async () => { await dir.remove(newRel); for (let i = 0; i < n; i++) await dir.remove(pieceRel(pkg.id, i)); };
    const files = []; for (let i = 0; i < n; i++) files.push(/** @type {File} */ (await dir.file(pieceRel(pkg.id, i))));
    await dir.write(newRel, new Blob(files)); const nf = await dir.file(newRel);
    if (nf.size !== pkg.size || (await CARTELLA.sha256Of(nf)) !== pkg.sha256) { await drop(); throw err("lib.dl.err.hash", { what: pkg.id }); }
    await cancelledAfter(dir, newRel, signal);
    const head = await CARTELLA.readHead(nf); if (!head) { await drop(); throw err("lib.dl.err.hash", { what: pkg.id }); }
    if (head.minReader > READER) { await dir.remove(newRel); throw err("lib.dl.err.version", { id: pkg.id }); }
    const installed = await SCARICA_INDICE(dir, pkg, newRel, drop, complete, onProgress, signal);
    await (exclusive || (fn => fn()))(async () => {      // the swap alone in the worker: no search holds the freed handle, the folder cannot change
      await cancelledAfter(dir, newRel, signal); if (beforeReplace) await beforeReplace();      // a cancel here leaves the installed library as it is
      const final = pkg.id + ".mzlib"; await dir.replace(newRel, final);
      const f = await dir.file(final), pos = pkg.polarity === 1 ? pkg.spectra : 0, neg = pkg.polarity === -1 ? pkg.spectra : 0;
      await dir.write(`${META}/${final}.pkg.json`, JSON.stringify({ id: pkg.id, version: pkg.version, sha256: installed, size: f.size, mtime: f.lastModified,
        info: { n: pkg.spectra || head.n, pos, neg, dropped: 0, peaks: pkg.peaks || head.peaks, date: f.lastModified } }));
    });
    for (let i = 0; i < n; i++) await dir.remove(pieceRel(pkg.id, i));
  }
  // a catalog entry as the window shows it: «installed», «update», «local» (a file of that name put there by hand, no install record), «damaged» or «new»
  function stateOf(/** @type {LibPkg} */ pkg, /** @type {LibVoce[] | undefined} */ voci) {
    const v = (voci || []).find(x => x.tipo === "pacchetto" && x.nome === pkg.id + ".mzlib");
    if (!v) return "new";
    return v.stato === "pronta" && !v.versione ? "local" : v.stato === "aggiornamento" || (v.versione && v.versione !== pkg.version) ? "update" : v.stato === "danneggiata" ? "damaged" : "installed";
  }
  return { READER, parseCatalog, fetchPiece, downloadPackage, stateOf, pieceRel, engine: SCARICA_ENGINE, auto: SCARICA_AUTO };
})();
if (typeof module !== "undefined") module.exports = SCARICA;
