// @ts-strict
// @ts-noany
"use strict";
// Spectral libraries (MSP, MGF, JSON, MassBank records) read in a Web Worker, kept in the browser's private file system (OPFS) and searched with a MS2 spectrum.
// All the work (parsing, cleaning, scores, search) is done by static/wasm-lib/ (crates/mzlab-lib-wasm: the .mzlib format of docs/agenti/libraries.md, Flash indexes, scores):
// there is no JavaScript twin. Without the engine a command answers with the error key `lib.err.needWasm` and the cause in its `params`, never with other numbers.
// The only plain JavaScript left reads the libraries stored in the old MZL1 archive format, to convert them into .mzlib (once, at the first listing).
//
// Archive of a library (OPFS, or IndexedDB where OPFS is not available): per library `id`
//   <id>.idx        header (magic, n, total peaks) + precursor m/z SORTED (Float64) + their position in the file (Uint32) + polarity (Int8) + peak offsets (Uint32, in file order)
//   <id>.peaks      the packed peaks, in file order: Float32 pairs (m/z, intensity), at most 100 per spectrum, intensity normalised to 1
//   <id>.meta.json  name, type (adduct), CE, instrument, formula, InChIKey of every spectrum (file order)
//   <id>.info.json  the summary shown in the list (name, spectra, polarities, discarded, date)

const MAGIC = 0x4d5a4c31;                       // "MZL1"
const pad8 = (/** @type {number} */ n) => (n + 7) & ~7;
function libraryCatalogTitles(/** @type {{id:string,name?:string,energies?:object,replicates?:string,repeats_left_out?:number,caution?:string}[]} */ packages, /** @type {{tipo:string,file:string}[]} */ infos, /** @type {{id?:string,tech?:string}[]} */ sources = []) {
  // Presentation only. Keep the file stem in the engine and in saved evidence.
  const titles = new Map(), ei = new Set(sources.filter(s => s.tech === "gc_ei").map(s => s.id));
  for (const p of packages) {
    if (typeof p.name === "string" && p.name.trim()) titles.set(p.id + ".mzlib", { catalogName: p.name.trim(), holds: { energies: p.energies, replicates: p.replicates, repeats_left_out: p.repeats_left_out, caution: p.caution, ei: ei.has(p.id) } });
  }
  return infos.map(i => i.tipo === "pacchetto" && titles.has(i.file) ? { ...i, ...titles.get(i.file) } : i);
}
/** Annotate only the ranked hits, with the same engine as the CLI.
 * @param {Promise<{results: LibHit[]}>} pending @param {number} ccs
 * @param {(name: string, observed: number) => number | undefined} deltaOf */
async function withCcs(pending, ccs, deltaOf) {
  const result = await pending;
  for (const hit of result.results) {
    const delta = deltaOf(hit.name, ccs);
    if (delta != null) hit.ccs_delta_pct = delta;
  }
  return result;
}
function libraryAlternatives() {
  const nameKey = (/** @type {LibHit} */ c, raw = false) => { const w = String(c.name || "").trim().split(/\s+/); if (w.length > 1 && /^(\[\d*[Mm][+\-\]].*|\d*M([+-]|([+-]\d*(FA|H[Aa]c|Ac|ACN|MeOH|DMSO|TFA|((Na|Cl|Br|Li|Si|Ca|Mg|Fe|Zn|Cs|Ag|[CHNOSPFIK])\d*)+))+\]?\d*[+*-]*))$/.test(w[w.length - 1])) w.pop(); if (raw) return w.join(" "); const n = w.join("").toLowerCase().replace(/[^\p{Alphabetic}\p{N}]+/gu, ""); return /^(unknown.*|na|null)?$/.test(n) ? "" : n; };
  // Keep in sync with livelli.js. Shorthand punctuation carries structural resolution (Rust: flow_level/identity.rs).
  function confidenceLipid(/** @type {LibHit} */ c) {
    if (!String(c.name || "").includes(":")) return "";
    const m = /^(FA|CAR|CE|NAE|LPC|LPE|LPA|LPG|LPI|LPS|MG|PC|PE|PA|PG|PI|PS|DG|BMP|TG|LCL|CL|SPB|CER|CERP|HEXCER|HEX2CER|HEX3CER|SHEXCER|SM)(?= |\()(.+)$/.exec(nameKey(c, true).toUpperCase());
    if (!m) return "";
    let tail = m[2].replace(/ /g, "");
    if (tail.startsWith("(") && tail.endsWith(")")) tail = tail.slice(1, -1);
    if (!/^(?:O-|P-|[DTM])?\d+:\d/.test(tail)) return "";
    return m[1] + " " + (tail.includes("/") ? tail : tail.split("_").sort().join("_"));
  }
  const same = (/** @type {LibHit} */ a, /** @type {LibHit} */ b) => {
    const left = confidenceLipid(a), right = confidenceLipid(b);
    if (left || right) return left === right && String(a.ik || "").toUpperCase() === String(b.ik || "").toUpperCase();
    const x = String(a.ik || "").slice(0, 14).toUpperCase(); if (x && x === String(b.ik || "").slice(0, 14).toUpperCase()) return true; const n = nameKey(a); return !!n && n === nameKey(b); };
  const lightOf = (/** @type {LibHit} */ r) => ({ name: r.name, ik: r.ik || "", smiles: r.smiles || "", ent: r.ent, entDn: r.entDn, cos: r.cos, shared: r.shared, dprec: r.dprec, lib: r.lib, nlib: r.nlib, explained: r.explained });
  // the best candidate and, in `alt`, the best one of ANOTHER structure: the lead is the «distinct» gate of the confidence levels (livelli.js)
  function withAlt(/** @type {LibHit[]} */ cands) {
    const l = cands.filter(Boolean).sort((a, b) => b.ent - a.ent); if (!l.length) return null;
    const a = l.slice(1).find(x => !same(l[0], x));
    // `alt` is all that is kept of the others: note here when any spectrum of the best compound states a structure (#10608)
    const stated = l.some(x => !!(x.ik || x.smiles) && (x === l[0] || same(l[0], x)));
    return { ...l[0], stated, alt: a ? lightOf(a) : null };
  }
  return withAlt;
}
function unpackIndex(/** @type {ArrayBuffer} */ buf) {
  const h = new Uint32Array(buf, 0, 4); if (h[0] !== MAGIC) throw Object.assign(new Error("invalid archive"), { key: "lib.err.archive" });
  const n = h[1], o1 = 16, o2 = o1 + n * 8, o3 = o2 + pad8(n * 4), o4 = o3 + pad8(n);
  return { n, totalPeaks: h[2], prec: new Float64Array(buf, o1, n), ord: new Uint32Array(buf, o2, n), pol: new Int8Array(buf, o3, n), off: new Uint32Array(buf, o4, n + 1) };
}

// ---------------------------------------------------------------- storage: OPFS, or IndexedDB where it is not there
if (typeof self !== "undefined" && typeof self.postMessage === "function" && typeof importScripts === "function") {
  // the folder of the libraries (CARTELLA) and the download of the packages (SCARICA)
  importScripts("libreria-cartella.js", "libreria-rete.js", "libreria-scarica.js", "libreria-pulizia.js", "libreria-package.js");
  const hasOpfs = () => !!(self.navigator && navigator.storage && navigator.storage.getDirectory);
  /** @type {boolean | null} */ let opfsOk = null;
  const root = () => navigator.storage.getDirectory();
  // Safari / old browsers: no synchronous handles in a worker -> IndexedDB
  /** @type {Promise<boolean> | null} */ let probing = null;
  // one probe at a time: two at once would both open probe.tmp, the second would fail and wrongly pick IndexedDB
  const probeOpfs = () => (opfsOk !== null ? Promise.resolve(opfsOk) : (probing = probing || (async () => {
    try { const h = await (await root()).getFileHandle("probe.tmp", { create: true }); const a = await h.createSyncAccessHandle(); a.close(); opfsOk = true; } catch (e) { opfsOk = false; }
    return opfsOk;
  })()));
  const idb = () => new Promise((ok, no) => { const r = indexedDB.open("mzlab-libs", 1); /* kept as is: renaming would lose users' libraries */ r.onupgradeneeded = () => r.result.createObjectStore("lib"); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
  const idbDo = async (/** @type {IDBTransactionMode} */ mode, /** @type {(s: IDBObjectStore) => IDBRequest} */ fn) => { const db = await idb(); return new Promise((ok, no) => { const t = db.transaction("lib", mode), s = t.objectStore("lib"), r = fn(s); t.oncomplete = () => { db.close(); ok(r && r.result); }; t.onerror = () => no(t.error); }); };

  const { isFull, fullError, writeSmall, importing, sweepLeftovers } = PULIZIA.make(root, probeOpfs, postMessage);
  const readFile = async (/** @type {string} */ name) => (await (await root()).getFileHandle(name)).getFile();

  async function listLibraries() {
    const out = [];
    if (await probeOpfs()) { const d = await root(); for await (const [name] of d.entries()) if (name.endsWith(".info.json")) { try { out.push(JSON.parse(await (await (await d.getFileHandle(name)).getFile()).text())); } catch (e) { /* damaged: ignored */ } } }
    else { const db = await idb(); await new Promise(ok => { const r = db.transaction("lib").objectStore("lib").openCursor(); r.onsuccess = () => { const c = r.result; if (c) { out.push(c.value.info); c.continue(); } else ok(undefined); }; r.onerror = ok; }); db.close(); }
    return out.sort((a, b) => a.date - b.date);
  }
  async function removeLibrary(/** @type {string} */ id) {
    if (await probeOpfs()) { const d = await root(); for (const s of [".idx", ".peaks", ".meta.json", ".info.json", ".mzlib", ".tmp"]) { try { await d.removeEntry(id + s); } catch (e) { /* not there */ } } }
    else await idbDo("readwrite", s => s.delete(id));
    closeLib(id);
  }
  const withAlt = libraryAlternatives();
  // A local winner can match the global winner by key and a third hit by name.
  // Compare all shortlisted hits directly with the global winner, including that third hit.
  function addHits(/** @type {LibHit[]} */ found, /** @type {any} */ r, /** @type {string} */ lib) {
    if (!r) return;
    const { rivals, alt, ...best } = r;
    found.push({ ...best, lib });
    for (const hit of rivals || (alt ? [alt] : [])) found.push({ ...hit, lib });
  }
  const rowOf = (/** @type {LibMsg} */ Q, /** @type {LibHit | null} */ best) => ({ key: Q.key, rt: Q.rt, prec: Q.prec, name: best ? best.name : "", formula: best ? best.formula : "", ik: best ? best.ik || "" : "", scope: best ? best.scope || null : null, whole: !!Q.half, dprec: best && !Q.half ? best.dprec : null, lib: best ? best.lib : "", ent: best ? best.ent : null, entDn: best ? best.entDn ?? null : null, cos: best ? best.cos : null, measured: best ? best.measured || null : null, shared: best ? best.shared : null, nlib: best ? best.nlib : null, explained: best ? best.explained : null, alt: best ? best.alt || null : null, stated: !!best?.stated,
    // record, authors and licence of the best entry: «Identify all» and the untargeted tables cite them
    accession: best ? best.accession || "" : "", authors: best ? best.authors || "" : "", license: best ? best.license || "" : "", smiles: best ? best.smiles || "" : "", ce: best ? best.ce || "" : "", inst: best ? best.inst || "" : "", type: best ? best.type || "" : "" });
  // every MS2 of a file: the best result of each (the query list comes from the page)
  // ---------------------------------------------------------------- the WebAssembly engine (.mzlib libraries)
  /** @type {any} */ let W = null; // the wasm-bindgen module: generated, not in the tree
  /** @type {Promise<void> | undefined} */ let wasmStart;
  let allowWasm = false, migrated = false, engineError = "";
  const MZLIB_ERRORS = ["lib.err.corrupt", "lib.err.version", "lib.err.tooLarge", "err.lib.tooMany", "lib.err.io", "lib.err.needWasm", "lib.err.unsupported", "lib.err.unknown", "lib.err.noSpectrum", "lib.err.noIndex", "error.memoryBudget"];
  const needWasm = () => Object.assign(new Error("the library engine is not available"), { key: "lib.err.needWasm", params: { detail: engineError || "not started" } });
  async function wasm() {
    if (!allowWasm) { engineError = "WebAssembly is not enabled on this page"; return null; }
    if (typeof WebAssembly !== "object") { engineError = "no WebAssembly"; return null; }
    // @ts-ignore wasm-bindgen generates this module at build time
    wasmStart ??= import("./wasm-lib/mzlab_lib_wasm.js")
      .then(async mod => { await mod.default(); W = mod; })
      .catch(e => { engineError = String(e && e.message || e); });
    await wasmStart; return W;
  }
  // a worker has no `maxTouchPoints`, so an iPad with the Mac user agent looks like a computer here: the page names the device in `config` (as rust-worker.js takes it from the policy)
  let pageSmall = false;
  const smallDevice = () => { const ua = (self.navigator && navigator.userAgent) || ""; return pageSmall || /iPad|iPhone|Android|Mobile/i.test(ua) || (/Macintosh/.test(ua) && (/** @type {any} */ (navigator).maxTouchPoints || 0) > 1); };
  const isW = (/** @type {{ store?: string } | null | undefined} */ info) => !!(info && info.store === "mzlib");
  // Small reads are served from one 256 KiB window per reader (a FileReaderSync round trip per few KB dominates the cost of reading a library), large ones go straight to the Blob.
  const blobReader = (/** @type {Blob} */ blob) => {
    const fr = new FileReaderSync(), WIN = 1 << 18; let wOff = 0, win = /** @type {Uint8Array | null} */ (null);
    const direct = (/** @type {number} */ off, /** @type {number} */ len) => new Uint8Array(fr.readAsArrayBuffer(blob.slice(off, off + len)));
    return (/** @type {number} */ off, /** @type {number} */ len) => {
      if (len > WIN / 2) return direct(off, len);
      if (!win || off < wOff || off + len > wOff + win.length) { wOff = off; win = direct(off, WIN); }
      return win.subarray(off - wOff, off - wOff + len);
    };
  };
  const WLIBS = new Map();                      // id -> { lib (wasm Lib), info }
  /** @param {string} id a new file under this id is read only after its open library is closed */ function closeLib(id) { const w = WLIBS.get(id); if (!w) return; try { w.lib.free(); } catch (e) { /* gone */ } WLIBS.delete(id); rebalance(); }
  function rebalance() { if (!W || !WLIBS.size) return; const per = W.total_cache_budget(smallDevice()) / WLIBS.size; for (const e of WLIBS.values()) e.lib.set_cache_budget(per); }
  async function mzlibBlob(/** @type {string} */ id) {
    if (CARTELLA.isFolderId(id)) { const v = FOLD.map.get(id); if (!v) throw Object.assign(new Error("library not found"), { key: "lib.err.notFound" }); return FOLD.dir.file(CARTELLA.blobPath(v)); }
    if (await probeOpfs()) return readFile(id + ".mzlib");
    const r = await idbDo("readonly", s => s.get(id));
    if (!r || !r.mzlib) throw Object.assign(new Error("library not found"), { key: "lib.err.notFound" });
    return r.mzlib;
  }
  async function wlib(/** @type {string} */ id) {
    const have = WLIBS.get(id); if (have) return have.lib;
    const w = await wasm(); if (!w) throw needWasm();
    const blob = await mzlibBlob(id), lib = w.Lib.open(CARTELLA.isFolderId(id) ? FOLD.dir.reader(blob) : blobReader(blob), blob.size, w.total_cache_budget(smallDevice()) / (WLIBS.size + 1));
    WLIBS.set(id, { lib }); rebalance();
    return lib;
  }
  // a file the engine reads and writes by offset: an OPFS synchronous handle, or memory (browsers without OPFS)
  /** @returns {Promise<LibSync>} */
  async function openSyncFile(/** @type {string} */ name) {
    const h = await (await (await root()).getFileHandle(name, { create: true })).createSyncAccessHandle(); try { h.truncate(0); } catch (e) { h.close(); throw e; }
    return { read: (off, len) => { const b = new Uint8Array(len); h.read(b, { at: off }); return b; }, write: (off, data) => { if (h.write(data, { at: off }) !== data.length) throw Object.assign(new Error("storage full"), { name: "QuotaExceededError" }); }, size: () => h.getSize(),
      async close(remove) { try { h.flush(); h.close(); } catch (e) { /* closed */ } if (remove) { try { await (await root()).removeEntry(name); } catch (e) { /* not there */ } } } };
  }
  /** @returns {LibMem} */
  function memFile() {
    const CH = 1 << 22, chunks = /** @type {Uint8Array<ArrayBuffer>[]} */ ([]); let size = 0;
    return { read(off, len) { const o = new Uint8Array(len); let p = 0; while (p < len) { const ci = Math.floor((off + p) / CH), co = (off + p) % CH, n = Math.min(len - p, CH - co), c = chunks[ci]; if (c) o.set(c.subarray(co, co + n), p); p += n; } return o; },
      write(off, data) { let p = 0; while (p < data.length) { const ci = Math.floor((off + p) / CH), co = (off + p) % CH, n = Math.min(data.length - p, CH - co); (chunks[ci] || (chunks[ci] = new Uint8Array(CH))).set(data.subarray(p, p + n), co); p += n; } size = Math.max(size, off + data.length); },
      size: () => size, async close() { /* memory */ }, blob() { const parts = chunks.map((c, i) => (i === chunks.length - 1 ? c.subarray(0, size - i * CH) : c)); return new Blob(parts, { type: "application/octet-stream" }); } };
  }
  async function saveMzlib(/** @type {string} */ id, /** @type {unknown} */ info, /** @type {LibSync} */ out) {
    if (opfsOk) await writeSmall(id + ".info.json", JSON.stringify(info));
    else await idbDo("readwrite", s => s.put({ info, mzlib: /** @type {LibMem} */ (out).blob() }, id));
  }
  // reads `file` (a File, or a file of the native folder) into a .mzlib: scratch space and output in OPFS, or in memory where the browser has no synchronous handles
  /** @param {any} w the wasm-bindgen module @param {File} file @param {unknown} reqId @param {{ version?: string, chrom?: string }} [meta] version and chromatography the user declares */
  async function runImport(w, file, reqId, meta = {}) {
    const head = new Uint8Array(await file.slice(0, 8192).arrayBuffer()), id = "lib" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6), opfs = await probeOpfs();
    const scratch = opfs ? await openSyncFile(id + ".tmp") : memFile(); let out;
    try { out = opfs ? await openSyncFile(id + ".mzlib") : memFile(); } catch (e) { await scratch.close(true); throw e; }
    let imp = null;
    try {
      imp = new w.Importer(file.name, head, scratch.read, scratch.write); if (imp.scanChunk && imp.finishScan && !/\.(json|jsonl|ndjson)$/i.test(file.name)) { const sr = file.stream().getReader(); for (;;) { const { done, value } = await sr.read(); if (done) break; imp.scanChunk(value); } imp.finishScan(); }
      const rd = file.stream().getReader(), sha = new CARTELLA.Sha256(); let read = 0, last = 0;
      for (;;) {
        const { done, value } = await rd.read(); if (done) break;
        read += value.length; imp.push(value); sha.update(value);
        if (Date.now() - last > 150) { last = Date.now(); postMessage({ type: "progress", reqId, read, total: file.size, n: imp.count() }); }
      }
      const digest = sha.hex();      // once: hex() closes the hash
      imp.setSource(file.name, meta.version || "", digest); if (meta.chrom) imp.setChrom(meta.chrom);      // the SHA-256 of the file as imported; a plain text file states no version, only the user can
      const r = JSON.parse(imp.finish(out.write)); imp.free(); imp = null; r.sha256 = digest;
      await scratch.close(true); await out.close(false);
      return { r, id, out, opfs };
    } catch (e) {
      try { if (imp) imp.free(); } catch (e2) { /* gone */ }
      await scratch.close(true); await out.close(true);
      throw e;
    }
  }
  const infoOfImport = (/** @type {string} */ id, /** @type {File} */ file, /** @type {LibMsg} */ r, /** @type {{ version?: string, chrom?: string }} */ meta = {}) => ({ id, version: meta.version || "", chrom: meta.chrom || "", name: file.name.replace(/\.(msp|mgf|json|jsonl|ndjson|txt)$/i, ""), file: file.name, size: file.size, n: r.n, pos: r.pos, neg: r.neg, dropped: r.dropped, noPrec: r.noPrec, noPeaks: r.noPeaks, broken: r.broken, cut: r.cut || 0, cutAt: r.cutAt, commaAmbig: r.commaAmbig || 0, commaMixed: !!r.commaMixed, commaFirst: r.commaFirst || "", countMismatch: r.countMismatch || 0, halfPeak: r.halfPeak || 0, chargeConflict: r.chargeConflict || 0, sha256: r.sha256, peaks: r.peaks, date: Date.now(), store: "mzlib", bytes: r.bytes });
  async function addLibraryWasm(/** @type {any} */ w, /** @type {File} */ file, /** @type {unknown} */ reqId, /** @type {any} */ meta) {
    const { r, id, out } = await runImport(w, file, reqId, meta), info = infoOfImport(id, file, r, meta);
    try { await saveMzlib(id, info, out); } catch (e) { if (opfsOk) { try { await (await root()).removeEntry(id + ".mzlib"); } catch (e2) { /* not there */ } } throw e; }
    return info;
  }

  // ---------------------------------------------------------------- the folder of the libraries (libreria-cartella.js)
  /** @type {{ dir: any, mode: string | null, map: Map<string, any>, infos: any[], cat: any, tried: boolean, catTried: boolean, pending?: Promise<void> }} */
  const FOLD = { dir: null, mode: null, map: new Map(), infos: [], cat: null, tried: false, catTried: false };
  // {mode: "opfs" | "fs" (handle) | "native" (base of the mzlab:// protocol)}
  async function setFolder(/** @type {LibMsg} */ m) {
    FOLD.tried = true; FOLD.map = new Map(); FOLD.infos = []; FOLD.dir = null; FOLD.mode = null;
    for (const [id, e] of [...WLIBS]) if (CARTELLA.isFolderId(id)) { try { e.lib.free(); } catch (e2) { /* gone */ } WLIBS.delete(id); }
    if (m.mode === "native") { FOLD.dir = CARTELLA.nativeDir(m.base); try { FOLD.dir.name = (await (await fetch(m.base + "lib/dir")).json()).dir; } catch (e) { /* the name is only shown */ } }
    else if (m.mode === "fs" && m.handle) FOLD.dir = CARTELLA.handleDir(m.handle, "fs");
    else if (hasOpfs() && (await probeOpfs())) FOLD.dir = CARTELLA.handleDir(await (await root()).getDirectoryHandle("librerie", { create: true }), "opfs");
    FOLD.mode = FOLD.dir && FOLD.dir.kind;
    if (m.cat) FOLD.cat = m.cat;
  }
  // the inventory of the folder (a SHA-256 only for the files that changed)
  async function foldRefresh() {
    if (!FOLD.tried) await setFolder({ mode: "opfs" });
    if (!FOLD.dir) return { voci: [] };
    // the one the user fetched last time: «update available» without a network call
    if (!FOLD.cat && !FOLD.catTried) { FOLD.catTried = true; try { const old = SCARICA.parseCatalog(await (await FOLD.dir.file(CARTELLA.META + "/catalogo.json")).text()); FOLD.cat = FOLD.cat || old; /* the site's catalog may have come during the read: the kept one never replaces it (the weekly update compared with the old one and waited a week) */ } catch (e) { /* no catalog seen yet */ } }
    const s = /** @type {{ voci: LibVoce[] }} */ (await CARTELLA.scan(FOLD.dir, FOLD.cat));
    FOLD.map = new Map(s.voci.map(v => [v.id, v]));
    FOLD.infos = s.voci.filter(v => (v.stato === "pronta" || v.stato === "aggiornamento") && v.info).map(v => ({ ...v.info, id: v.id, name: CARTELLA.stem(v.nome), file: v.nome, size: v.tipo === "pacchetto" ? v.size : (v.info.bytes || 0),
      date: v.info.date || v.mtime, store: "mzlib", cartella: true, tipo: v.tipo, stato: v.stato })).sort((a, b) => a.date - b.date || a.name.localeCompare(b.name));
    return s;
  }
  async function everyLibrary() {
    const legacy = await listLibraries();
    if (!FOLD.tried || !FOLD.map.size) { try { await foldRefresh(); } catch (e) { /* a folder that cannot be read has no libraries */ } }
    return [...legacy, ...FOLD.infos];
  }
  const foldName = () => (FOLD.dir ? FOLD.dir.name || "" : "");
  // index a file (of the folder or imported) into `.mzlab/` of the folder: the index first, the meta file last (it marks the entry as done)
  async function foldAdd(/** @type {any} */ w, /** @type {File} */ file, /** @type {unknown} */ reqId, /** @type {{ version?: string, chrom?: string }} */ meta = {}) {
    const key = file.name, M = CARTELLA.META;
    if (/\.mzlib$/i.test(key)) {
      const bad = LIBPKG.damaged;      // a package that does not read replaces nothing: the library of the same name stays as it is and the import fails
      await LIBPKG.check(w, file, blobReader(file), w.total_cache_budget(smallDevice()) / (WLIBS.size + 1));
      const id = CARTELLA.idOf(key), dir = FOLD.dir;
      return LIBPKG.hold(true, async () => {      // alone in the worker: no search holds the handle that is freed, a folder switch cannot move the write
        if (FOLD.dir !== dir) throw Object.assign(new Error("folder changed"), { key: "lib.dl.err.io", params: { detail: "folder" } });
        closeLib(id);
        await SCARICA.engine.importer({ wasm, needWasm, probeOpfs, openSyncFile, memFile, root })(dir, key, file, bad);      // a slim package imported by hand gets its index first: nothing searchable is replaced by a file that is not
        await dir.remove(M + "/" + key + ".pkg.json");   // the sidecar of the old file would mark this one damaged
        const v = (await foldRefresh()).voci.find((/** @type {LibVoce} */ x) => x.nome === key); if (!v || v.stato === "danneggiata") throw bad();
        return { id, name: CARTELLA.stem(key), n: v.info ? v.info.n : 0, dropped: 0 };
      });
    }
    const { r, id, out, opfs } = await runImport(w, file, reqId, meta);
    const blob = opfs ? await readFile(id + ".mzlib") : /** @type {LibMem} */ (out).blob();
    try {
      const info = infoOfImport(CARTELLA.idOf(key), file, r, meta), side = JSON.stringify(CARTELLA.metaOf(key, file.size, file.lastModified || 0, r.sha256, info, blob.size)); if (side.length > CARTELLA.MAX_SIDE) throw Object.assign(new Error("sidecar too large"), { key: "lib.err.tooLarge", params: { what: "sidecar" } });   // the reader would call the entry damaged: refuse before writing
      await FOLD.dir.write(M + "/" + key + ".mzlib.tmp", blob); await LIBPKG.hold(true, async () => { closeLib(info.id); await CARTELLA.pair(FOLD.dir, M + "/" + key + ".mzlib.tmp", M + "/" + key + ".mzlib", M + "/" + key + ".idx.json", side); await foldRefresh(); });   // alone in the worker, as for a package: an open library of this name would answer with the old spectra
      return info;
    } finally { if (opfs) { try { await (await root()).removeEntry(id + ".mzlib"); } catch (e) { /* not there */ } } }
  }
  // the catalog of the packages: from the site (only when the user asks) or handed over by the app; kept in the folder for the states of the next visit
  async function catalogCmd(/** @type {LibMsg} */ m) {
    if (!FOLD.dir) throw Object.assign(new Error("no folder"), { key: "lib.dl.err.noStore" });
    if (!(m.cached && FOLD.cat)) {
      let text;
      if (m.cat) text = JSON.stringify(m.cat);
      else {
        let res; try { res = await fetch("librerie/catalogo.json", { cache: "no-store" }); } catch (e_) { const e = /** @type {Lanciato} */ (e_); throw Object.assign(new Error("offline"), { key: "lib.dl.err.offline", params: { detail: String(e && e.message || e) } }); }
        if (res.status === 404) throw Object.assign(new Error("no catalog"), { key: "lib.dl.err.nocatalog" });
        if (!res.ok) throw Object.assign(new Error("http"), { key: "lib.dl.err.http", params: { status: res.status } });
        text = await res.text();
      }
      const dir = FOLD.dir; FOLD.cat = SCARICA.parseCatalog(text); FOLD.catTried = true;
      LIBPKG.hold(true, async () => { if (FOLD.dir === dir) await dir.write(CARTELLA.META + "/catalogo.json", text); }).catch(() => {});      // for the states of the next visit only: not waited for, a running search holds the writer back
    }
    const s = await foldRefresh();
    return { cat: FOLD.cat, avail: FOLD.cat.libraries.map((/** @type {LibPkg} */ p) => ({ id: p.id, stato: SCARICA.stateOf(p, s.voci) })) };
  }
  /** @type {{ abort: AbortController | null }} */
  const DL = { abort: null };
  // the packages the user ticked, one after the other; a failure of one does not stop the others (a cancel does)
  async function downloadCmd(/** @type {LibMsg} */ m, /** @type {unknown} */ reqId) {
    if (!FOLD.dir || !FOLD.cat) throw Object.assign(new Error("no catalog"), { key: "lib.dl.err.nocatalog" });
    DL.abort = new AbortController(); try { await catalogCmd({}); } catch (e) { /* no connection: the list of the window */ }      // as the app: a site published again meanwhile has other pieces than the list of an open window
    const dir = FOLD.dir; /** @type {Lanciato | null} */ let stop = null; const done = [], failed = [], base = new URL("librerie/", self.location.href).href;
    try {
      for (const id of m.ids) {
        const pkg = FOLD.cat.libraries.find((/** @type {LibPkg} */ p) => p.id === id);
        if (!pkg) { failed.push({ id, key: "lib.dl.err.catalog", params: { detail: id } }); continue; }
        try {
          await SCARICA.downloadPackage({ dir, pkg, exclusive: LIBPKG.exclusiveIn(() => FOLD.dir === dir), base, signal: /** @type {AbortController} */ (DL.abort).signal, onProgress: (/** @type {{ id: string }} */ p) => postMessage({ type: "progress", reqId, ...p }), ...await SCARICA.engine.steps({ wasm, needWasm, probeOpfs, openSyncFile, memFile, root }, pkg),
            beforeReplace: async () => closeLib(CARTELLA.idOf(id + ".mzlib")) });
          done.push(id);
        } catch (e_) { const e = /** @type {Lanciato} */ (e_);
          failed.push({ id, key: e.key || "lib.dl.err.io", params: e.params || { detail: String(e && e.message || e) } });
          if (e.key === "lib.dl.err.cancelled" || e.key === "lib.err.needWasm") { stop = e; break; }
        }
      }
    } finally { DL.abort = null; }
    if (stop && stop.key === "lib.err.needWasm") throw stop; const s = await foldRefresh();     // engine down: the page restart handler runs
    return { done, failed, avail: FOLD.cat.libraries.map((/** @type {LibPkg} */ p) => ({ id: p.id, stato: SCARICA.stateOf(p, s.voci) })) };
  }
  // a source stays in the folder (only its index goes); a package or an imported index is removed
  async function foldRemove(/** @type {string} */ id) {
    const v = FOLD.map.get(id); if (!v) return; const M = CARTELLA.META;
    if (v.tipo === "pacchetto") { await FOLD.dir.remove(v.nome); await FOLD.dir.remove(M + "/" + v.nome + ".pkg.json"); }
    else { await FOLD.dir.remove(M + "/" + v.nome + ".idx.json"); await FOLD.dir.remove(M + "/" + v.nome + ".mzlib"); }
    closeLib(id);
    await foldRefresh();
  }
  async function addLibrary(/** @type {File} */ file, /** @type {unknown} */ reqId, /** @type {{ version?: string, chrom?: string }} */ meta = {}) {
    const w = await wasm();
    if (w) { if (!FOLD.tried) await setFolder({ mode: "opfs" }); if (FOLD.dir) return foldAdd(w, file, reqId, meta);
      if (/\.mzlib$/i.test(file.name) && !(await probeOpfs())) return LIBPKG.store(w, file, blobReader(file), w.total_cache_budget(smallDevice()) / (WLIBS.size + 1), (/** @type {string} */ id, /** @type {object} */ info, /** @type {Blob} */ mzlib) => idbDo("readwrite", s => s.put({ info, mzlib }, id)));      // no folder and no synchronous OPFS: a package is validated, then kept whole in IndexedDB
      return addLibraryWasm(w, file, reqId, meta); }
    throw needWasm();
  }
  // an old MZL1 archive (top 100 peaks as Float32 pairs) becomes a .mzlib once; then the old files go. `rd` answers a view of its window: its bytes are copied, its `.buffer` is the whole window
  async function migrateOne(/** @type {any} */ w, /** @type {LibMsg} */ info) {
    const id = info.id, opfs = await probeOpfs(); let idx, meta, peaks, file = null;
    if (opfs) { idx = unpackIndex(await (await readFile(id + ".idx")).arrayBuffer()); meta = JSON.parse(await (await readFile(id + ".meta.json")).text()); file = await readFile(id + ".peaks"); peaks = file.size > 200e6 ? null : await file.arrayBuffer(); }
    else { const r = await idbDo("readonly", s => s.get(id)); idx = unpackIndex(r.idx); meta = r.meta; peaks = r.peaks; }
    const n = idx.n, precAt = new Float64Array(n); for (let k = 0; k < n; k++) precAt[idx.ord[k]] = idx.prec[k];
    const scratch = opfs ? await openSyncFile(id + ".tmp") : memFile(), out = opfs ? await openSyncFile(id + ".mzlib") : memFile(), rd = file && !peaks ? blobReader(file) : null;
    let imp = null;
    try {
      imp = w.Importer.forSpectra(scratch.read, scratch.write);
      for (let i = 0; i < n; i++) {
        const a = idx.off[i], b = idx.off[i + 1], f = new Float32Array(peaks ? peaks.slice(a * 8, b * 8) : /** @type {any} */ (rd)(a * 8, (b - a) * 8).slice().buffer), mz = new Float64Array(b - a), it = new Float64Array(b - a);
        for (let j = 0; j < b - a; j++) { mz[j] = f[2 * j]; it[j] = f[2 * j + 1]; }
        imp.addSpectrum(precAt[i], idx.pol[i], mz, it, JSON.stringify(meta[i] || []));
      }
      const r = JSON.parse(imp.finish(out.write)); imp.free(); imp = null;
      await scratch.close(true); await out.close(false);
      const ni = { ...info, n: r.n, pos: r.pos, neg: r.neg, dropped: (info.dropped || 0) + (n - r.n), peaks: r.peaks, store: "mzlib", bytes: r.bytes, fmt: /** @type {string | undefined} */ (undefined) };
      await saveMzlib(id, ni, out);
      if (opfs) { const d = await root(); for (const sfx of [".idx", ".peaks", ".meta.json"]) { try { await d.removeEntry(id + sfx); } catch (e) { /* not there */ } } }
    } catch (e) { try { if (imp) imp.free(); } catch (e2) { /* gone */ } await scratch.close(true); await out.close(true); throw e; }
  }
  async function migrateAll() {
    if (migrated) return; const w = await wasm(); if (!w) return; migrated = true;
    for (const info of await listLibraries()) if (!isW(info)) { try { await migrateOne(w, info); MIGFAIL.delete(info.id); } catch (e_) { const e = /** @type {Lanciato} */ (e_); MIGFAIL.set(info.id, { key: e && e.key || "lib.err.migrate", detail: String(e && e.message || e) }); } }
  }
  // old archives the engine could not convert: they stay listed with the reason (`legacyError`) and are not searched
  const MIGFAIL = /** @type {Map<string, { key: string, detail: string }>} */ (new Map());
  const ppmOf = (/** @type {{ unit: string }} */ t) => t.unit === "ppm";
  const arrays = (/** @type {number[][]} */ peaks) => { const p = peaks.filter(x => x[1] > 0 && x[0] > 0); return [Float64Array.from(p, x => x[0]), Float64Array.from(p, x => x[1])]; }; const windowIn = (/** @type {any} */ w) => Float64Array.from(w && w.source !== "window_center" ? [w.lo, w.hi] : []);      // [low, high] of a scan with a precursor: the engine joins the isotope peaks when it holds M+1
  async function selection(/** @type {LibMsg} */ m) {
    const infos = await everyLibrary(), byId = new Map(infos.map(i => [i.id, i])), ids = /** @type {string[]} */ (m.ids && m.ids.length ? m.ids : infos.map(i => i.id));
    // an archive that is not converted (no engine, or it failed) has no search here: it is listed with its reason
    const wIds = ids.filter(id => isW(byId.get(id))), pending = ids.length > wIds.length;
    return { ids: wIds, wIds, pending, byId };
  }
  async function runSearch(/** @type {LibMsg} */ m) {
    const { ids, wIds, pending, byId } = await selection(m);
    if (!wIds.length && !pending) return { results: /** @type {LibHit[]} */ ([]), libs: 0, query: { mz: [], it: [] } };
    const w = await wasm(); if (!w) throw needWasm();
    const [mz, it] = arrays(m.peaks), out = /** @type {LibHit[]} */ ([]); let query = /** @type {LibSpecOut | null | undefined} */ (null), weak = 0;
    for (const id of wIds) {
      // spectra with no shared peak or only scores under 0.1 (`Hit::is_weak`) are not candidates: they are counted in `weak`
      const lib = await wlib(id), r = JSON.parse(lib.identity(m.prec, m.pol, mz, it, m.tol.v, ppmOf(m.tol), m.frag, 50, 1, m.charge, windowIn(m.isolation)));
      weak += r.weak || 0;
      if (!query && r.query.mz.length) query = r.query;
      r.results.forEach((/** @type {LibHit} */ x) => { x.lib = byId.get(id).name; out.push(x); });
    }
    out.sort((a, b) => b.ent - a.ent || b.cos - a.cos);
    return { results: out.slice(0, 50), weak, libs: ids.length, query: query || { mz: [], it: [] } };
  }
  async function runAnalogs(/** @type {LibMsg} */ m) {
    const { ids, wIds, pending, byId } = await selection(m);
    if (!wIds.length && !pending) return { results: /** @type {LibHit[]} */ ([]), libs: 0, query: { mz: [], it: [] } };
    const w = await wasm(); if (!w) throw needWasm();
    const [mz, it] = arrays(m.peaks), out = /** @type {LibHit[]} */ ([]), top = m.max || 10; let query = /** @type {LibSpecOut | null | undefined} */ (null);
    for (const id of wIds) {
      const lib = await wlib(id), r = JSON.parse(lib.analogs(m.prec, m.pol, mz, it, m.frag, m.maxDelta ?? 200, top, m.charge, windowIn(m.isolation)));
      if (!query && r.query.mz.length) query = r.query;
      r.results.forEach((/** @type {LibHit} */ x) => { x.lib = byId.get(id).name; out.push(x); });
    }
    out.sort((a, b) => b.mcos - a.mcos);
    return { results: out.slice(0, top), libs: ids.length, query: query || { mz: [], it: [] } };
  }
  async function runAll(/** @type {LibMsg} */ m, /** @type {unknown} */ reqId) {
    const { wIds, pending, byId } = await selection(m);
    if (!wIds.length && !pending) return { rows: m.queries.map((/** @type {LibMsg} */ Q) => rowOf(Q, null)) };
    const w = await wasm(); if (!w) throw needWasm();
    const libs = []; for (const id of wIds) libs.push({ id, lib: await wlib(id), name: byId.get(id).name });
    const rows = [], from = /** @type {string[]} */ ([]), M = await import("./libreria-match.js"); let last = 0;
    for (let n = 0; n < m.queries.length; n++) {
      const Q = m.queries[n], [mz, it] = M.peaksAt(m, n, arrays), found = /** @type {LibHit[]} */ ([]); let top = -1; from.push("");
      for (const L of libs) {
        const r = JSON.parse(L.lib.best(Q.prec, Q.pol, mz, it, Q.half || m.tol.v, !Q.half && ppmOf(m.tol), m.frag, Q.z ?? undefined, windowIn(Q.isolation)));
        addHits(found, r, L.name); if (r && r.ent > top) { top = r.ent; from[n] = L.id; }      // the library of the best hit: the first of equals, as the sort of withAlt
      }
      rows.push(rowOf(Q, withAlt(found)));
      if (Date.now() - last > 200) { last = Date.now(); postMessage({ type: "progress", reqId, read: n + 1, total: m.queries.length }); }
    }
    return { rows, contMissed: await M.contRows(m, { selection, wasm, needWasm, mzlibBlob, blobReader, arrays, ppmOf, FOLD, CARTELLA, smallDevice }, rows, from) };
  }
  // one handler per command: (message, request id) -> the fields of the answer
  async function listCmd() {
    await migrateAll();
    let voci = /** @type {LibVoce[]} */ ([]), r = {};
    if (await wasm()) { try { voci = (await foldRefresh()).voci; } catch (e_) { const e = /** @type {Lanciato} */ (e_); r = { folderError: String(e && e.name || e) }; } }
    return { ...r, libs: [...(await listLibraries()).map(i => (MIGFAIL.has(i.id) ? { ...i, legacyError: MIGFAIL.get(i.id) } : i)), ...libraryCatalogTitles(FOLD.cat?.libraries || [], FOLD.infos, FOLD.cat?.sources)], voci, folder: { mode: FOLD.mode, name: foldName() }, opfs: await probeOpfs() };
  }
  async function indexCmd(/** @type {LibMsg} */ m, /** @type {unknown} */ reqId) {
    const w = await wasm();
    if (!w || !FOLD.dir) throw needWasm();
    return { info: await foldAdd(w, await FOLD.dir.file(m.name), reqId) };
  }
  // the isotope comparison and the charge deconvolution are in a .wasm of their own (crates/mzlab-spectrum-wasm, keys `isofit` and `specdeconv` of wasm-feat/manifest.json), fetched and checked on the first request
  const lazyMod = async (/** @type {string} */ k) => (/** @type {{ load: (k: string) => Promise<any> }} */ (await import("./rust-msngrafo.js"))).load(k);
  const isoMod = () => lazyMod("isofit");
  const COMMANDS = /** @type {Record<string, (m: LibMsg, reqId: unknown) => object | Promise<object>>} */ ({
    config: m => { allowWasm = !!m.wasm; pageSmall = !!m.small; return {}; },
    engine: async () => { const w = await wasm(); return { wasm: !!w, error: w ? "" : engineError, small: smallDevice(), cache_mb: w ? w.total_cache_budget(smallDevice()) / 1048576 : 0 }; },
    crash: async () => { const w = await wasm(); if (w) w.crash(); return {}; },
    folder: async () => { await FOLD.pending; return {}; },
    catalog: m => catalogCmd(m),
    download: (m, reqId) => downloadCmd(m, reqId),
    cancel: () => { if (DL.abort) DL.abort.abort(); return {}; }, ...SCARICA.auto.commands({ FOLD, setFolder, catalogCmd, reader: SCARICA.READER }),      // autoplan: the weekly update (LIB-UPDATE-AUTO), always on
    list: listCmd,
    add: async (m, reqId) => { try { return { info: await importing(() => addLibrary(m.file, reqId, { version: String(m.version || ""), chrom: String(m.chrom || "") })) }; } catch (e) { throw isFull(e) ? await fullError(m.file.size) : e; } },
    index: indexCmd,
    remove: m => LIBPKG.hold(true, async () => { if (CARTELLA.isFolderId(m.id)) await foldRemove(m.id); else await removeLibrary(m.id); return {}; }),
    search: m => LIBPKG.hold(false, () => m.ccs > 0 ? withCcs(runSearch(m), m.ccs, (name, ccs) => W.library_ccs_delta(name, ccs)) : runSearch(m)),
    match: async m => (await import("./libreria-match.js")).runMatch(m, { selection, wasm, needWasm, mzlibBlob, blobReader, arrays, ppmOf, FOLD, CARTELLA, smallDevice }),
    compare: async m => { const w = await wasm(); if (!w) throw needWasm(); return { text: w.spectrum_compare(m.params, m.sides) }; },   // spectrum-compare/1, no JavaScript twin
    residual: async m => { const w = await wasm(); if (!w) throw needWasm(); return { text: w.spectrum_residual(m.params, m.sides) }; },   // residual/1, no JavaScript twin
    find: async m => (await import("./libreria-find.js")).runFind(m, { selection, wasm, needWasm, wlib }), flow: m => import("./libreria-flow.js").then(f => f.run(m, { wasm, needWasm, everyLibrary, isW, mzlibBlob, wlib, sha256Of: CARTELLA.sha256Of })),   // lib-find/1 (mzlab_lib::find), no JavaScript twin
    mspedit: async m => (await import("./libreria-msp.js")).runEdit(m, { wasm, needWasm }), pick: async m => { const w = await wasm(); if (!w) throw needWasm(); return { text: w.lib_pick(m.catalog, m.counts) }; },   // msp-edit/1 (mzlab_lib::mspedit) and lib-default/1 (mzlab_lib::pick), no JavaScript twin
    isoSimulate: async m => ({ text: (await isoMod()).iso_simulate(m.request) }),
    isofit: async m => ({ text: (await isoMod()).iso_fit(m.request) }),   // iso-fit/1 (mzlab_core::isofit) of the `isofit` module, no JavaScript twin
    isofitBytes: async m => ({ bytes: (await isoMod()).iso_fit_bytes(m.request) }),   // the same request as bytes: the .xlsx workbook (mzlab_core::isofit_json::fit_bytes)
    specdeconv: async m => ({ text: (await lazyMod("specdeconv")).spec_deconv(m.request) }),   // spec-deconv/1 (mzlab_core::specdeconv) of the lazy `specdeconv` module
    export: async m => { const w = await wasm(); if (!w) throw needWasm(); return { text: w.spectrum_export(m.format, m.params, m.spectra) }; },   // spectrum-export/1, no JavaScript twin
    exportOptions: async m => { const w = await wasm(); if (!w) throw needWasm(); return { text: w.spectrum_export_options(m.analyzers) }; },   // spectrum-export-options/1
    searchAll: (m, reqId) => LIBPKG.hold(false, () => runAll(m, reqId)),
    analogs: m => LIBPKG.hold(false, () => runAnalogs(m)),
  });

  probeOpfs().then(sweepLeftovers).catch(() => { /* nothing to sweep */ });
  onmessage = async e => {
    const m = e.data, reqId = m.reqId;
    try {
      // in order, and set at once: the messages that follow wait for it
      if (m.cmd === "folder") { FOLD.tried = true; FOLD.pending = (FOLD.pending || Promise.resolve()).then(() => LIBPKG.hold(true, () => setFolder(m))); }
      else if (m.cmd !== "config" && FOLD.pending) await FOLD.pending;
      const run = Object.hasOwn(COMMANDS, m.cmd) ? COMMANDS[m.cmd] : null;
      if (!run) throw new Error("unknown command: " + m.cmd);
      const r = await run(m, reqId);
      postMessage({ type: "done", reqId, ...r });
    } catch (err_) { const err = /** @type {any} */ (err_);
      // an error of the engine itself: {"error_key", "params"}
      let j = null; if (typeof err === "string" && err.startsWith("{")) { try { j = JSON.parse(err); } catch (e2) { j = null; } }
      // a trap or a lost memory: the instance is gone, the page starts a new worker
      const fatal = !j && !!W && (err instanceof WebAssembly.RuntimeError || (err instanceof RangeError && /memory/i.test(String(err.message))));
      postMessage({ type: "error", reqId, fatal, error: j ? j.error_key : String(err && err.message || err), error_key: j ? j.error_key : err && err.key, params: j ? j.params : err && err.params });
    }
  };
}
