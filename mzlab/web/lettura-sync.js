// @ts-check
// @ts-strict
// Reads a source file of the index builder (a plain mzML, a member of a maker's set) straight from its copy in OPFS with a read-only SyncAccessHandle, in blocks of any size:
// no File object, no copy through the browser process. Without a handle (not supported, the file is taken, the size is not the Blob's) every read goes through
// the FileReaderSync of the Blob, as before; after close() or a failing read it does the same. A Blob read from the start may be the user's own File (no copy): `steady()` says whether it is still what it was. `into` reads into a view given (a .wasm memory) instead of a buffer of its own. Used by idx-worker.js and rust-nativo.js (workers: handles exist only there).

/** @typedef {{ read: (offset: number, length: number) => Uint8Array, into: (offset: number, view: Uint8Array) => number, close: () => void, hand: boolean, steady: () => boolean }} Fonte */
import { watched } from "./steady-source.js";

/**
 * @param {string} kind folder of the copy under `mzlab/` ("files")
 * @param {string} name name of the copy
 * @param {Blob} blob the same file as a Blob: the fallback, and the size the handle must have
 * @returns {Promise<Fonte>}
 */
export async function openSource(kind, name, blob) {
  const fr = new FileReaderSync();
  // the builder asks many small reads: through the Blob each one is a trip to the browser process, so a read-ahead serves them (+17 % -> +2 % on 1 GB);
  // it starts at 64 KiB after a jump (a .raw member moves between its index and its scans) and doubles up to 16 MiB while the reads go on in order
  const RA = 16 << 20, RA0 = 1 << 16; let ra = /** @type {Uint8Array} */ (new Uint8Array(0)), raAt = -1, step = RA0;
  /** @type {(o: number, n: number) => Uint8Array} */ let raw = (o, n) => new Uint8Array(fr.readAsArrayBuffer(blob.slice(o, o + n)));
  const viaBlob = (/** @type {number} */ o, /** @type {number} */ n) => {
    if (n >= RA) return raw(o, n);
    if (raAt < 0 || o < raAt || o + n > raAt + ra.length) {
      step = raAt >= 0 && o >= raAt && o <= raAt + ra.length + step ? Math.min(RA, step * 2) : RA0;
      raAt = o; ra = raw(o, Math.min(blob.size - o, Math.max(n, step)));
    }
    return ra.subarray(o - raAt, o - raAt + n);
  };
  /** @type {any} */ let ah = null;
  try {
    const d = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab")).getDirectoryHandle(kind);
    const fh = /** @type {any} */ (await d.getFileHandle(name));
    // read-only handles share the file with the other readers; a browser that ignores the mode gives an exclusive one, which is closed with the build
    ah = await fh.createSyncAccessHandle({ mode: "read-only" });
    if (ah.getSize() !== blob.size) { ah.close(); ah = null; }
  } catch (_) { ah = null; }
  // `into` fills a view the caller gives (a view of a .wasm memory: filled at once, never kept) and answers the bytes put
  const intoBlob = (/** @type {number} */ o, /** @type {Uint8Array} */ v) => { const b = viaBlob(o, v.length); v.set(b); return b.length; };
  if (!ah) {
    const w = watched(blob.size, raw);
    raw = w.read;
    return { read: viaBlob, into: intoBlob, close() {}, hand: false, steady: w.steady };
  }
  let h = ah;   // null once closed: a reader kept after the call that opened it (a session of the engine) goes on through the Blob
  let buf = new Uint8Array(0);   // grown to the length asked
  const close = () => { const x = h; h = null; try { if (x) x.close(); } catch (_) { /* already closed */ } };
  return {
    hand: true, steady: () => true,
    read(o, n) {
      if (!h) return viaBlob(o, n);
      if (buf.length < n) buf = new Uint8Array(n);
      const out = buf.subarray(0, n);
      try { if (h.read(out, { at: o }) === n) return out; } catch (_) { close(); }      // a closed or failing handle: the Blob answers from now on
      return viaBlob(o, n);
    },
    into(o, v) {
      if (h) { try { if (h.read(v, { at: o }) === v.length) return v.length; } catch (_) { close(); } }
      return intoBlob(o, v);
    },
    close,
  };
}

/**
 * A source over the read lease of a file of OPFS (archivio.js `leaseRead`), for a reader that outlives one request (a slot of the engine): the lease is parked
 * between requests and woken by the next one, so no handle is held while idle. A read the lease cannot answer (parked, taken, short) goes through the Blob.
 * @param {{ leaseRead: (kind: string, name: string, buf: Uint8Array, at: number) => number }} arch the archive (archivio.js)
 * @param {string} kind folder of the copy under `mzlab/`
 * @param {string} name name of the copy
 * @param {Blob} blob the same file as a Blob: the fallback
 * @returns {Fonte}
 */
export function leaseSource(arch, kind, name, blob) {
  const fr = new FileReaderSync(); let buf = new Uint8Array(0);
  const viaBlob = (/** @type {number} */ o, /** @type {number} */ n) => new Uint8Array(fr.readAsArrayBuffer(blob.slice(o, o + n)));
  return {
    hand: true, steady: () => true,
    read(o, n) {
      if (buf.length < n) buf = new Uint8Array(n);
      const out = buf.subarray(0, n);
      return arch.leaseRead(kind, name, out, o) === n ? out : viaBlob(o, n);
    },
    into(o, v) { if (arch.leaseRead(kind, name, v, o) === v.length) return v.length; const b = viaBlob(o, v.length); v.set(b); return b.length; },
    close() {},
  };
}
