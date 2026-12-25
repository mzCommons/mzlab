// @ts-check
// @ts-strict
// The worker that opens a .zip dropped on the site (zip-open.js is the client): the .wasm of the key `zip` (crates/mzlab-pack-wasm, `mzlab_core::zipread`) reads the archive through
// FileReaderSync and writes every mass-spectrometry file it holds into OPFS (mzlab/conv/gz~<tag>~<n>.zip) through sync handles, one 1 MiB block at a time, so neither the
// archive nor a file is ever held whole. Message {id, blob, name, tag, max} is answered {id, doc, files: [[name, File]]} (doc = unzip-run/1) or {id, error: {error_key, params}}.
import { load } from "./rust-msngrafo.js";

/** a sync handle can only be opened with `await` and the module calls back synchronously: every file is opened before the call (the module is first run as a dry run to list them) */
const MAX_OPEN = 1024;

/** @param {string} detail */
const refuse = detail => JSON.stringify({ error_key: "err.run.input", params: { detail } });

/** @param {any} ah @param {Uint8Array} b @param {number} at */
function writeAll(ah, b, at) {
  for (let done = 0; done < b.length;) {
    const n = ah.write(b.subarray(done), { at: at + done });
    if (!Number.isInteger(n) || n <= 0 || n > b.length - done) throw new Error("storage full");
    done += n;
  }
}

/** @param {{ id: number, blob: Blob, name: string, tag: string, max: number }} m */
async function run(m) {
  /** @type {Map<string, { name: string, tmp: string, ah: any, at: number, keep: boolean }>} */ const slots = new Map();
  /** @type {any} */ let dir = null;
  const post = (/** @type {any} */ x) => /** @type {any} */ (self).postMessage({ id: m.id, ...x });
  try {
    const mod = await load("zip");
    const fr = new FileReaderSync();
    const read = (/** @type {number} */ o, /** @type {number} */ n) => new Uint8Array(fr.readAsArrayBuffer(m.blob.slice(o, o + n)));
    const none = { exists: () => false, begin: () => {}, write: () => {}, end: () => {} };
    const plan = JSON.parse(mod.unzip(m.blob.size, m.name, read, none, m.max, true, true));
    if (plan.files.length > MAX_OPEN) throw refuse(`${plan.files.length} files: at most ${MAX_OPEN} in one archive, unzip it with another tool`);
    dir = await (await (await navigator.storage.getDirectory()).getDirectoryHandle("mzlab", { create: true })).getDirectoryHandle("conv", { create: true });
    let k = 0;
    for (const f of plan.files) {
      const tmp = `gz~${m.tag}~${k++}.zip`, ah = await (await dir.getFileHandle(tmp, { create: true })).createSyncAccessHandle();
      ah.truncate(0);
      slots.set(f.path, { name: f.name, tmp, ah, at: 0, keep: false });
    }
    /** @type {any} */ let cur = null;
    const sink = {
      exists: () => false,
      begin: (/** @type {string} */ p) => { cur = slots.get(p); },
      write: (/** @type {Uint8Array} */ b) => { writeAll(cur.ah, b, cur.at); cur.at += b.length; },
      end: (/** @type {boolean} */ keep) => { if (cur) cur.keep = keep; cur = null; },
    };
    const doc = mod.unzip(m.blob.size, m.name, read, sink, m.max, true, false);
    const files = [];
    for (const s of slots.values()) {
      s.ah.flush();
      if (s.ah.getSize() !== s.at) throw new Error("storage full");
      s.ah.close();
      files.push([s.name, await (await dir.getFileHandle(s.tmp)).getFile()]);
    }
    slots.clear();
    post({ doc, files });
  } catch (e) {
    for (const s of slots.values()) { try { s.ah.close(); } catch (_) { /* closed */ } await dir?.removeEntry(s.tmp).catch(() => {}); }
    let err = { error_key: "err.run.input", params: { detail: String(/** @type {any} */ (e)?.message ?? e) } };
    try { const j = JSON.parse(String(e)); if (j && j.error_key) err = j; } catch (_) { /* a plain error */ }
    post({ error: err });
  }
}

self.onmessage = ev => { run(ev.data); };
