// @ts-strict
// @ts-noany
"use strict";
// Storage hygiene of the library worker (libreria-worker.js): small files written whole or not at all, the full-storage answer, and the sweep of the files an interrupted import left in the OPFS root
// (docs/agenti/libraries.md). `make` takes the worker's own `root`, `probeOpfs` and `postMessage`.
const PULIZIA = {
  make(/** @type {() => Promise<FileSystemDirectoryHandle>} */ root, /** @type {() => Promise<boolean>} */ probeOpfs, /** @type {(m: any) => void} */ postMessage) {
  // the last form: the engine's `lib.err.io` when the write it asked for found no room (JsIo of mzlab-lib-wasm)
  const isFull = (/** @type {any} */ e) => !!e && (e.name === "QuotaExceededError" || /storage full|QuotaExceeded|"detail":\s*"quota"/i.test(String(e && e.message || e)));
  // the full-storage answer is the page's `error.quota` (room needed and left), never a raw exception; when the browser claims
  // enough room (nearly full disk, or a fixed estimate) it is `error.quotaWrite`, as in archivio.js: "1 MB needed, 10240 MB left" explains nothing
  async function fullError(/** @type {number} */ need) {
    let free = 0; try { const s = await navigator.storage.estimate(); free = Math.max(0, (s.quota || 0) - (s.usage || 0)); } catch (e) { /* unknown: reported as 0 */ }
    const serve_mb = Math.ceil(need / 1048576), libero_mb = Math.floor(free / 1048576), claims = free >= need;
    return Object.assign(new Error("storage full"), { key: claims ? "error.quotaWrite" : "error.quota", params: claims ? { serve_mb, scritti_mb: 0, libero_mb } : { serve_mb, libero_mb } });
  }
  // the new bytes go to `<name>.new` first (handle closed in `finally`, a short write is storage full, the partial file removed); the old file is replaced only when they are all there
  const writeSmall = async (/** @type {string} */ name, /** @type {string | ArrayBuffer} */ data) => {
    const d = await root(), side = name + ".new", u = typeof data === "string" ? new TextEncoder().encode(data) : new Uint8Array(data);
    const put = async (/** @type {string} */ n) => { const a = await (await d.getFileHandle(n, { create: true })).createSyncAccessHandle(); try { a.truncate(0); if (a.write(u, { at: 0 }) !== u.length) throw Object.assign(new Error("storage full"), { name: "QuotaExceededError" }); a.flush(); } finally { a.close(); } };
    try {
      await put(side);
      const f = await d.getFileHandle(side);
      // @ts-ignore move() is not in every lib.dom yet
      if (f.move) await f.move(d, name); else { await put(name); await d.removeEntry(side); }
    } catch (e) { try { await d.removeEntry(side); } catch (e2) { /* not there */ } throw e; }
  };
  // Files of an import that never finished (reload, closed tab, restarted worker): `lib*` with a library suffix and no readable `<id>.info.json`. Imports hold the lock shared, the sweep takes it exclusive and
  // only if free, so another tab's import is never swept; a file a live handle holds is left alone (NoModificationAllowedError).
  const LOCK = "mzlab-lib-import", LIBFILE = /^(lib[a-z0-9]+)(\.tmp|\.mzlib|\.peaks|\.idx|\.meta\.json|\.info\.json\.new)$/;
  const importing = /** @type {<T>(fn: () => Promise<T>) => Promise<T>} */ (fn => (navigator.locks ? navigator.locks.request(LOCK, { mode: "shared" }, fn) : fn()));
  // the lock of a worker that just died is released a moment later: a few tries, then the next worker start sweeps
  async function sweepLeftovers() {
    if (!navigator.locks || !(await probeOpfs())) return;
    for (let t = 0; t < 12; t++) { if (t) await new Promise(ok => setTimeout(ok, 500)); if (await sweepOnce()) return; }
  }
  async function sweepOnce() {
    return navigator.locks.request(LOCK, { mode: "exclusive", ifAvailable: true }, async lock => {
      if (!lock) return false;
      const d = await root(), files = /** @type {Map<string, FileSystemFileHandle>} */ (new Map());
      for await (const [n, h] of d.entries()) if (h.kind === "file") files.set(n, /** @type {FileSystemFileHandle} */ (h));
      const readable = async (/** @type {string} */ id) => { const h = files.get(id + ".info.json"); if (!h) return false; try { JSON.parse(await (await h.getFile()).text()); return true; } catch (e) { return false; } };
      let todo = [...files.keys()].filter(n => LIBFILE.test(n)); const keep = new Map(), gone = [];
      for (const n of todo) { const m = /** @type {RegExpExecArray} */ (LIBFILE.exec(n)); if (m[2] !== ".info.json.new" && !keep.has(m[1])) keep.set(m[1], await readable(m[1])); }
      todo = todo.filter(n => { const m = /** @type {RegExpExecArray} */ (LIBFILE.exec(n)); return m[2] === ".info.json.new" || !keep.get(m[1]); });
      // a worker killed a moment ago may still hold its handles: two more tries
      for (let pass = 0; pass < 3 && todo.length; pass++) {
        if (pass) await new Promise(ok => setTimeout(ok, 400));
        const left = [];
        for (const n of todo) { let bytes = 0; try { bytes = (await /** @type {FileSystemFileHandle} */ (files.get(n)).getFile()).size; } catch (e) { /* size unknown */ } try { await d.removeEntry(n); gone.push({ name: n, bytes }); } catch (e_) { if (/** @type {any} */ (e_).name !== "NotFoundError") left.push(n); } }
        todo = left;
      }
      if (gone.length) postMessage({ type: "swept", reqId: 0, files: gone });
      return true;
    });
  }

    return { isFull, fullError, writeSmall, importing, sweepLeftovers };
  },
};
if (typeof module !== "undefined") module.exports = PULIZIA;
