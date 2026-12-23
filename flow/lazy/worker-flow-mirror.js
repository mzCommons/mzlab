// @ts-check
// The library spectra behind the names of a Flow result, off the UI thread: the libraries of the run are read once into memory and one spectrum is matched per message (`MatchSet.matchText`, a `libmatch/1`).
//   { libraries: [{ name, bytes }] }    first message: the libraries of the run, text (.msp, .mgf) or .mzlib
//   { id, request }                     answers { id, text } or { id, error }
/** The module of the libraries, the one of the Libraries window. */
const lib = import(new URL("../../wasm-lib/mzlab_lib_wasm.js", self.location.href).href).then(async mod => { await mod.default(); return mod; });

/** What a set may keep of its libraries in memory, bytes. */
const CACHE = 32 * 1024 * 1024;
/** What the importer reads at once, bytes. */
const PIECE = 1024 * 1024;

/** A file in memory that grows as it is written. @param {Uint8Array} [bytes] what it holds already */
function memory(bytes) {
  let buf = bytes || new Uint8Array(1 << 16), size = bytes ? bytes.length : 0;
  return {
    read: (/** @type {number} */ off, /** @type {number} */ len) => buf.slice(off, Math.min(off + len, size)),
    write(/** @type {number} */ off, /** @type {Uint8Array} */ data) {
      if (off + data.length > buf.length) {
        const more = new Uint8Array(Math.max(off + data.length, buf.length * 2));
        more.set(buf.subarray(0, size));
        buf = more;
      }
      buf.set(data, off);
      size = Math.max(size, off + data.length);
    },
    size: () => size,
  };
}
/** A library as an `.mzlib` in memory; a text one is imported. @param {any} mod @param {{ name: string, bytes: Uint8Array }} library */
function imported(mod, { name, bytes }) {
  if (/\.mzlib$/i.test(name)) return memory(bytes);
  const scratch = memory(), out = memory(), importer = new mod.Importer(name, bytes.subarray(0, 8192), scratch.read, scratch.write);
  for (let at = 0; at < bytes.length; at += PIECE) importer.push(bytes.subarray(at, at + PIECE));
  importer.finish(out.write);
  importer.free();
  return out;
}

/** @type {Promise<any>} */ let set;
self.onmessage = async ({ data }) => {
  if (data.libraries) {
    set = lib.then(mod => {
      const files = data.libraries.map((/** @type {any} */ l) => imported(mod, l));
      return mod.MatchSet.open(files.map((/** @type {any} */ f) => f.read), Float64Array.from(files, f => f.size()), CACHE);
    });
    set.catch(() => {});                                 // said by the first match
    return;
  }
  try { self.postMessage({ id: data.id, text: (await set).matchText(data.request) }); }
  catch (e) { self.postMessage({ id: data.id, error: String(/** @type {any} */ (e)?.message ?? e) }); }
};
