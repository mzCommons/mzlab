// @ts-strict
// How each function of a Waters file is read (lock mass or MS2) and the user's correction of it, in the worker of the engine (rust-worker.js, ops "lr_functions" and
// "lr_functions_set"): the .wasm `filemethod` of wasm-feat/manifest.json (crates/mzlab-filemethod-wasm) is fetched on the first request and changes the rows of the .mzidx in
// OPFS, whose peaks stay where they are. Same bytes as the app and `mzlab-cli --function` (`mzlab_core::functions`, docs/agenti/functions.md).

import { load } from "./rust-msngrafo.js";

const NOTE = '"run":{"functions":{';

/** @param {{ ARCH: any, readerFor: (b: Blob) => (offset: number, length: number) => Uint8Array, closeOf: (name: string) => void, tilesDrop: (name: string, keep: null) => Promise<void>, fail: (key: string, params?: Record<string, any>) => never, setMeasured: (name: string, off: boolean) => Promise<boolean> }} h */
export function createFunctions({ ARCH, readerFor, closeOf, tilesDrop, fail, setMeasured }) {
  /** Writes `set` in the index file `ix` of the file `name`. No request runs between the opening of the handle and its end: a reader finds the old index or the new one. */
  async function write(/** @type {any} */ m, /** @type {string} */ ix, /** @type {string} */ name, /** @type {string} */ set) {
    await ARCH.dropLease("idx", ix);
    let ah;
    try { ah = await (await (await ARCH.dir("idx")).getFileHandle(ix)).createSyncAccessHandle(); } catch (_) { return fail("error.fileInUse", { file: name }); }
    try {
      closeOf(name);
      const read = (/** @type {number} */ at, /** @type {number} */ n) => { const b = new Uint8Array(n); return b.subarray(0, ah.read(b, { at })); };
      const put = (/** @type {number} */ at, /** @type {Uint8Array} */ b) => { if (ARCH.writeFull(ah, b, at) < b.length) throw new Error("short write"); };
      ah.truncate(m.functions_apply(ah.getSize(), read, put, name, set)); ah.flush();
    } finally { ah.close(); }
  }
  /** The `functions/1` text of the index of `name`. */
  const list = async (/** @type {string} */ name) => {
    const [m, ix] = await Promise.all([load("filemethod"), ARCH.get("idx", name + ".mzidx")]);
    return ix ? m.functions_list(ix.size, readerFor(ix)) : fail("err.engine.index", { name });
  };
  return {
    list,
    /** `set` (`2=ms2`, "": the automatic reading) in the index of `name` and in its index as centroids; answers the new `functions/1`. */
    set: (/** @type {string} */ name, /** @type {string} */ set) => ARCH.exclusive("idx", name, async () => {
      const m = await load("filemethod");
      for (const ix of [name + ".mzidx", name + ".cen.mzidx"]) if (await ARCH.get("idx", ix)) await write(m, ix, name, set);
      await tilesDrop(name, null);
      return list(name);
    }),
    /** The m/z of a sample of a maker's file as measured (`off`), or with the lock mass correction of its reader: they change in every peak, so its indexes go. */
    measured: (/** @type {string} */ name, /** @type {boolean} */ off) => ARCH.exclusive("idx", name, async () => {
      if (!await setMeasured(name, off)) fail("err.session.fileNotFound", { name });
      closeOf(name);
      for (const ix of [name + ".mzidx", name + ".cen.mzidx"]) { await ARCH.dropLease("idx", ix); await ARCH.remove("idx", ix); }
      await tilesDrop(name, null);
    }),
    /** The correction of the index of `name` in its index as centroids, just built. */
    carry: async (/** @type {string} */ name) => {
      const ix = await ARCH.get("idx", name + ".mzidx"); if (!ix) return;
      const v = new DataView(await ix.slice(16, 32).arrayBuffer()), at = Number(v.getBigUint64(0, true)), text = await ix.slice(at, at + Number(v.getBigUint64(8, true))).text();
      if (!text.includes(NOTE)) return;
      const set = JSON.parse(await list(name)).functions.filter((/** @type {any} */ f) => f.by_user).map((/** @type {any} */ f) => `${f.function}=${f.read}`).join(",");
      await write(await load("filemethod"), name + ".cen.mzidx", name, set);
    },
  };
}
