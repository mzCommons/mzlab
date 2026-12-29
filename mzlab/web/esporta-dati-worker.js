// @ts-strict
// Worker of «Export all my data» and «Import my data» (esporta-dati.js, importa-dati.js): packs files into one stored ZIP (op "zip") or reads one back (op "unzip")
// with the Rust writer/reader of mzlab-pack-wasm (key "zip"), and writes the saved libraries into OPFS (op "opfs"; sync access handles work in every browser, only in a worker).
// Separate from the worker of the engine so it works with or without open files. The lazy pack module is loaded only for zip/unzip: the app has no
// site .wasm, sends those to the native side (esporta-dati.js appZip) and uses this worker only for "opfs".
/** @type {Promise<any> | null} */
let engine = null;
const wasm = () => engine || (engine = import("./rust-msngrafo.js").then(m => m.load("zip")));

/** One whole file; a short write is a full disk. @param {any} dir @param {string} name @param {Uint8Array} bytes */
async function writeWhole(dir, name, bytes) {
  const h = await (await dir.getFileHandle(name, { create: true })).createSyncAccessHandle();
  try {
    h.truncate(0);
    for (let at = 0; at < bytes.length;) {
      const n = h.write(bytes.subarray(at), { at });
      // A quota error can be returned as an unsigned count larger than the buffer.
      if (!Number.isInteger(n) || n <= 0 || n > bytes.length - at) throw new Error("storage full");
      at += n;
    }
    h.flush();
    if (h.getSize() !== bytes.length) throw new Error("incomplete file");
  } finally { h.close(); }
}

/** Writes `files` ({ path, bytes }, paths relative to the OPFS root) one by one; returns the paths that could not be written (no room, or open elsewhere). Each file is written whole
 * under a temporary name (`.tmp`: the folder of the libraries skips it) and only then takes the place of an older one, which a full disk therefore never costs. @param {{ path: string, bytes: Uint8Array<ArrayBuffer> }[]} files */
async function writeOpfs(files) {
  const root = await navigator.storage.getDirectory(), failed = /** @type {string[]} */ ([]);
  for (const f of files) {
    try {
      const parts = f.path.split("/"), name = /** @type {string} */ (parts.pop());
      let dir = root; for (const p of parts) dir = await dir.getDirectoryHandle(p, { create: true });
      const tmp = name + "." + crypto.randomUUID() + ".tmp";
      let keep = false;
      try {
        await writeWhole(dir, tmp, f.bytes);
        const fh = /** @type {any} */ (await dir.getFileHandle(tmp));
        if (typeof fh.move === "function") await fh.move(dir, name);
        else {
          // A writable stream stages changes until close. Leave the complete temporary copy if publication fails.
          keep = true;
          if (typeof fh.createWritable !== "function") throw new Error("cannot replace safely");
          const stream = await (await dir.getFileHandle(name, { create: true })).createWritable();
          try { await stream.write(f.bytes); await stream.close(); }
          catch (e) { await stream.abort().catch(() => {}); throw e; }
          keep = false;
        }
      } finally { if (!keep) await dir.removeEntry(tmp).catch(() => {}); }
    } catch (_) { failed.push(f.path); }
  }
  return failed;
}

onmessage = async ev => {
  const m = ev.data;
  try {
    if (m.op === "unzip") {
      const out = (await wasm()).unzip_packed(new Uint8Array(m.zip));
      postMessage({ id: m.id, packed: out.buffer }, [out.buffer]);
    } else if (m.op === "opfs") {
      postMessage({ id: m.id, failed: await writeOpfs(m.files) });
    } else {
      const out = (await wasm()).zip_packed(new Uint8Array(m.packed));
      postMessage({ id: m.id, zip: out.buffer }, [out.buffer]);
    }
  } catch (e) {
    postMessage({ id: m.id, error: String(e) });
  }
};
