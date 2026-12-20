// @ts-strict
// @ts-noany
"use strict";
// Binary packages (.mzlib) of the library worker (libreria-worker.js): the check every package passes before it replaces or adds a library, and the store where the browser has
// neither a folder nor synchronous OPFS (IndexedDB). Needs CARTELLA (libreria-cartella.js) in the same worker. Format and states: docs/agenti/libraries.md.
const LIBPKG = {
  damaged: (/** @type {string} */ what = "header") => Object.assign(new Error("damaged package"), { key: "lib.err.corrupt", params: { what } }),
  // the engine opens the package (header, directory, sections) and checks every block against its CRC; nothing is written here. Gives the 36-byte header.
  async check(/** @type {any} */ w, /** @type {File} */ file, /** @type {(off: number, len: number) => Uint8Array} */ reader, /** @type {number} */ budget) {
    const head = await CARTELLA.readHead(file); if (!head) throw LIBPKG.damaged();
    let lib; try { lib = w.Lib.open(reader, file.size, budget); } catch (e) { throw LIBPKG.damaged(); }
    try { lib.verify(); } catch (e) { throw LIBPKG.damaged("crc"); } finally { try { lib.free(); } catch (e) { /* gone */ } }
    return head;
  },
  // checked first, then `put(id, info, blob)` stores the whole package: the text importer would not know the format
  async store(/** @type {any} */ w, /** @type {File} */ file, /** @type {(off: number, len: number) => Uint8Array} */ reader, /** @type {number} */ budget, /** @type {(id: string, info: object, blob: Blob) => Promise<unknown>} */ put) {
    const head = await LIBPKG.check(w, file, reader, budget), id = "lib" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);
    const info = { id, version: "", chrom: "", name: CARTELLA.stem(file.name), file: file.name, size: file.size, n: head.n, dropped: 0, peaks: head.peaks, sha256: await CARTELLA.sha256Of(file), date: Date.now(), store: "mzlib", bytes: file.size };
    await put(id, info, file.slice(0, file.size, "application/octet-stream")); return info;
  },
  // readers/writer gate of the worker: a search holds the open library handles, a replace or a remove frees them. Searches run together; a writer waits for them and goes first.
  gate: { readers: 0, writing: false, wantW: 0, wake: /** @type {(() => void)[]} */ ([]) },
  async hold(/** @type {boolean} */ writer, /** @type {() => Promise<any>} */ fn) {
    const g = LIBPKG.gate; if (writer) g.wantW++;
    try { while (g.writing || (writer ? g.readers : g.wantW)) await new Promise(r => g.wake.push(() => r(undefined))); } finally { if (writer) g.wantW--; }
    if (writer) g.writing = true; else g.readers++;
    try { return await fn(); } finally { if (writer) g.writing = false; else g.readers--; const q = g.wake; g.wake = []; q.forEach(f => f()); }
  },
  // `hold(true)` for a swap that must stay in one folder: fails when `same()` is false once the worker is alone (a folder switch went first)
  exclusiveIn: (/** @type {() => boolean} */ same) => (/** @type {() => Promise<any>} */ fn) => LIBPKG.hold(true, async () => {
    if (!same()) throw Object.assign(new Error("folder changed"), { key: "lib.dl.err.io", params: { detail: "folder" } });
    return fn();
  }),
};
if (typeof module !== "undefined") module.exports = LIBPKG;
