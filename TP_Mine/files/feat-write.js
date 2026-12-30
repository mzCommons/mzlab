// @ts-strict
// Every OPFS file of feat-worker.js is written here. The browser may count fewer bytes than asked, none, or far too many (Chromium with a full disk), so a file is good only when
// each count is possible and the size at the end is the one written. Otherwise it is removed and the page says that the browser has no space.

// `message`: the words for the Pipeline panel, whose own catalogue says the message of a key it does not hold
export const noSpace = () => Object.assign(new Error("storage full"), { key: "flow.start.no.space", params: { message: "The browser has no space left. Free space from the settings menu, then start a new run." } });

/**
 * The file `name` of `dir`, new, with what `fill` writes at its offsets; resolves with what `fill` returned.
 * @template T @param {any} dir @param {string} name @param {(write: (off: number, b: Uint8Array) => void) => T} fill @returns {Promise<T>}
 */
export async function writeNew(dir, name, fill) {
  /** @type {any} */ let h = null;
  let size = 0, full = false;   // `full` apart: an error thrown in a callback of the .wasm comes back without its key
  const write = (/** @type {number} */ off, /** @type {Uint8Array} */ b) => {
    for (let done = 0; done < b.length;) {
      let n = 0;
      try { n = h.write(b.subarray(done), { at: off + done }); } catch (e) { full = /** @type {any} */ (e).name === "QuotaExceededError"; throw e; }
      if (!Number.isInteger(n) || n <= 0 || n > b.length - done) { full = true; throw noSpace(); }
      done += n;
    }
    size = Math.max(size, off + b.length);
  };
  try {
    h = await (await dir.getFileHandle(name, { create: true })).createSyncAccessHandle();
    h.truncate(0);
    const out = fill(write);
    h.flush();
    if (h.getSize() !== size) throw noSpace();
    h.close();
    return out;
  } catch (e) {
    if (h) { h.close(); await dir.removeEntry(name).catch(() => {}); }   // no handle: the file may be one that another worker holds
    throw full || /** @type {any} */ (e)?.name === "QuotaExceededError" ? noSpace() : e;
  }
}

/** The whole file `name`: written beside and then moved, so a file of before stays until the new one is complete. @param {any} dir @param {string} name @param {Uint8Array} bytes */
export async function writeWhole(dir, name, bytes) {
  const tmp = name + ".part", put = (/** @type {string} */ n) => writeNew(dir, n, write => write(0, bytes));
  await put(tmp);
  const part = await dir.getFileHandle(tmp);
  if (typeof part.move === "function") await part.move(dir, name);      // both arguments: WebKit rejects move(name), and then nothing of mzFinder is ever kept
  else { try { await put(name); } finally { await dir.removeEntry(tmp); } }
}

const KEEP_MS = 3600e3;
/**
 * A name of its own for the output `name` of `dir`: two exports of one kind run together (two mzTab-M of a plan), and the page may still read the file of the one before.
 * Takes away the outputs of over an hour ago, which nobody reads any more.
 * @param {any} dir @param {string} name @returns {Promise<string>}
 */
export async function ownName(dir, name) {
  for await (const [n, h] of dir.entries()) {
    const old = h.kind === "file" && Date.now() - (await h.getFile().catch(() => null))?.lastModified > KEEP_MS;
    if (old) await dir.removeEntry(n).catch(() => {});      // another tab may hold it
  }
  return crypto.randomUUID() + "-" + name;
}
