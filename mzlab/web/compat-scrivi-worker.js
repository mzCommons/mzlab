// @ts-check
// Writer of compat.js (the createWritable fallback for WebKit before Safari 26): writes one Blob to a file of the private storage (OPFS) with a
// synchronous handle, which WebKit gives only in a worker. Message {id, path: [dir, …, name], blob} -> {id, ok} or {id, ok: false, name, message}.
// As with the real createWritable, a file already there stays as it is until the new one is whole: that one grows beside it (`.new.part`) and then takes its place.
import { replaceFile } from "./archivio.js";

self.onmessage = async (/** @type {MessageEvent} */ e) => {
  const { id, path, blob } = e.data;
  try {
    let d = await navigator.storage.getDirectory();
    for (const s of path.slice(0, -1)) d = await d.getDirectoryHandle(s);
    const name = path[path.length - 1], old = await d.getFileHandle(name).then(() => true, err => !(err && err.name === "NotFoundError")), at = old ? name + ".new.part" : name;
    let ours = false;                                    // a file that another writer holds is not opened, and not removed
    try {
      const a = await /** @type {any} */ (await d.getFileHandle(at, { create: true })).createSyncAccessHandle();
      ours = true;
      try {
        a.truncate(0);
        const CH = 8 << 20;
        for (let o = 0; o < blob.size; o += CH) {
          const chunk = new Uint8Array(await blob.slice(o, o + CH).arrayBuffer());
          if (a.write(chunk, { at: o }) !== chunk.length) throw new DOMException("storage full", "QuotaExceededError");
        }
        a.flush();
        if (a.getSize() !== blob.size) throw new DOMException("storage full", "QuotaExceededError");
      } finally { a.close(); }
      if (old) await replaceFile(d, at, name);
    } catch (err) {
      if (ours) await d.removeEntry(at).catch(() => {});
      if (/error\.quota/.test(String(err))) throw new DOMException("storage full", "QuotaExceededError");     // archivio.js gives its errors as text
      throw err;
    }
    postMessage({ id, ok: true });
  } catch (err_) {
    const err = /** @type {any} */ (err_);
    postMessage({ id, ok: false, name: (err && err.name) || "UnknownError", message: String((err && err.message) || err) });
  }
};
