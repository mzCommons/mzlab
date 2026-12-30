// @ts-check
// Loading helpers of the engine's worker (rust-worker.js), apart so that node can test them: the copy of a plain upload to OPFS (cancellable, its room released on any failure),
// the streaming gunzip of a .mzML.gz into OPFS (`putGz`) and the gate that lets lrOpen skip re-parsing an index that did not change, and the open of a stored index that keeps it on a memory refusal.
import { steadyReader } from "./steady-source.js";

// a .mzML.gz is read in pieces of GZ_STEP and inflated GZ_SLICE at a time (repetitive XML inflates up to ~1000 times: one push makes at most ~64 MB); the mzML is never whole
// in memory. gzCap: a mzML packs 2 to 20 times; past 200 times (4 GiB for a small file) the .gz is broken or made to fill the disk, and the inflate stops (err.file.gzHuge)
export const GZ_STEP = 1 << 20, GZ_SLICE = 64 << 10, GIB4 = 2 ** 32, gzCap = (/** @type {number} */ size) => Math.max(GIB4, size * 200);
/** A stopped download has no ISIZE. Start with one input chunk and
 * reserve space from measured output as the stream advances.
 * @param {Blob} gz */
export function gzRoom(gz) {
  return Math.min(gz.size, GZ_STEP);
}

/** what the inflate of a .gz left when its tab closed: `files/*.gz.part` nobody writes, and the mzXML that a page of an earlier version inflated into conv/
 * (gz~<page>~…; that page holds the lock mzlab-gzses:<page> while it lives)
 * @param {any} ARCH */
export async function gzClean(ARCH) {
  for (const e of await ARCH.list("files")) if (/\.gz\.part$/.test(e.name)) await ARCH.removeIfFree("files", e.name);
  for (const e of await ARCH.list("conv")) {
    const sid = (/^gz~([a-z0-9]+)~/.exec(e.name) || [])[1];
    if (sid) await navigator.locks.request("mzlab-gzses:" + sid, { ifAvailable: true }, async l => { if (l) await ARCH.remove("conv", e.name); });
  }
}

/** the file the user chose, for the messages: a .gz has another name than its sample */
const sourceName = (/** @type {{ blob: any, name: string }} */ m) => m.blob.name || m.name;

/** the copy of a plain uploaded file: `copyPrints` (SHA-256 and probe taken in the same pass), `putPlain` (one retry after `free`, room released when it fails); `putGz` and
 * `gunzipTo` inflate a gzip upload with `gunzip(cap)` (the engine's `Gunzip`); `una` (spike, una-passata.js) hands the pieces of an mzML to a builder that runs with the copy
 * @param {{ ARCH: any, impronte: { start: (size: number, noSha1?: boolean) => any }, prints: Map<string, any>, cancelled: () => string, isCancelled: (name: string) => boolean, post: (m: any) => void, free: () => Promise<unknown>, now?: () => number, gunzip?: (cap: number) => any, una?: { start: (m: any) => Promise<any> } }} h */
export function createPlainPut({ ARCH, impronte, prints, cancelled, isCancelled, post, free, now = () => performance.now(), gunzip, una }) {
  async function copyPrints(/** @type {{ blob: Blob, name: string, id: any }} */ m) {
    const blob = m.blob, pass = /\.mzml$/i.test(m.name) ? impronte.start(blob.size, true) : null, one = una ? await una.start(m) : null, read = steadyReader(blob, sourceName(m));
    let tp = 0;      // the page shows the copy (bytes done / total, at most 10 times a second)
    const put = ARCH.putChunks("files", m.name, blob.size, async (/** @type {number} */ o, /** @type {number} */ n) => {
      if (isCancelled(m.name)) throw cancelled();      // «Cancel» of the page: the copy stops at the next piece
      const t = now();
      if (t - tp > 100) { tp = t; post({ op: "progress", id: m.id, frac: blob.size ? Math.min(1, o / blob.size) : 0, phase: "load", done: o, total: blob.size }); }
      return read(o, n);
    }, pass ? (/** @type {Uint8Array} */ b, /** @type {number} */ off) => { if (one) one.add(b, off); return pass.add(b); } : undefined);      // the ring copies the piece before the hash worker takes it
    let f;
    try { f = await put; } catch (e) { if (pass) pass.end().catch(() => null); if (one) one.abort(); throw e; }
    const o = pass && await pass.end().catch(() => null);
    if (o) prints.set(m.name, { size: blob.size, sha256: o[0], probe: o[2] });
    if (one) await one.end(o).catch(() => one.abort());      // the scan table of the copy, then the builder gets the rest
    return f;
  }
  async function putPlain(/** @type {{ blob: Blob, name: string, id: any }} */ m) {
    prints.delete(m.name);
    try {
      try { return await copyPrints(m); }
      catch (e_) { const e = /** @type {any} */ (e_); if (!/quota/i.test(String(e && (e.name || e.message)))) throw e; await free(); return await copyPrints(m); }
    } catch (e) { ARCH.release(m.name); throw e; }      // the room promised to this file is not kept for a copy that failed or was cancelled
  }
  // the gzip File `m.blob` inflated piece by piece through the engine's `Gunzip` (mzlab_core::gunzip, the inflate of the app) into kind/name of OPFS; removed on cancel or error
  async function inflate(/** @type {{ blob: Blob, name: string, id: any }} */ m, /** @type {string} */ kind, /** @type {string} */ name, /** @type {((frac: number) => void) | undefined} */ tell = undefined) {
    if (!gunzip) throw JSON.stringify({ error_key: "err.file.gzStream", params: {} });
    const gz = m.blob, g = gunzip(gzCap(gz.size));
    // Check before writing, at the large-file threshold and once per 32 MiB.
    // Already written bytes count towards usage. Reserve the next block and
    // index overhead without charging the stored part a second time.
    let checkAt = ARCH.BIG;
    const reserve = async (/** @type {Uint8Array} */ block) => {
      const total = g.written();
      if (total >= checkAt) {
        const pending = block.length + total * (ARCH.ROOM - 1);
        await ARCH.ensureRoom(Math.max(ARCH.BIG, Math.ceil(pending / ARCH.ROOM)), m.name);
        checkAt = total + (32 << 20);
      }
      return block;
    };
    const read = steadyReader(gz, sourceName(m));
    let o = 0, tp = 0, end = false, piece = new Uint8Array(0), at = 0;
    try {
      return await ARCH.putStream(kind, name, async () => {
        if (end) return null;
        if (at < piece.length) { const s = piece.subarray(at, at + GZ_SLICE); at += s.length; return reserve(g.push(s)); }
        if (isCancelled(m.name)) throw cancelled();      // «Cancel» of the page: the inflate stops at the next piece
        if (o >= gz.size) { end = true; const last = g.finish(); if (!g.whole() && !g.written()) throw JSON.stringify({ error_key: "err.file.zlib", params: { detail: "truncated" } }); return reserve(last); }
        const n = Math.min(GZ_STEP, gz.size - o);
        piece = await read(o, n); at = 0; o += n;
        const t = now();      // the bar follows the bytes of the .gz read
        if (t - tp > 100) { tp = t; const frac = Math.min(1, o / gz.size); if (tell) tell(frac); else post({ op: "progress", id: m.id, frac, phase: "load", done: o, total: gz.size }); }
        return new Uint8Array(0);
      });
    } catch (e) { await ARCH.remove(kind, name); throw e; }
    finally { if (g.free) g.free(); }
  }
  // a .mzML.gz (`m.name` is the mzML it becomes): into files/<name>.gz.part, then renamed to the name of the mzML, so the plain path indexes and reads it from OPFS. The part file goes
  // on cancel, on error and, left by a closed tab, at the next start (lr_boot); the mzML goes with its sample (lr_remove), as a plain upload's copy.
  async function putGz(/** @type {{ blob: Blob, name: string, id: any }} */ m) {
    prints.delete(m.name);
    try { await inflate(m, "files", m.name + ".gz.part"); return await ARCH.promote("files", m.name + ".gz.part", m.name); }
    catch (e) { ARCH.release(m.name); throw e; }
  }
  // a .mzXML.gz, a member of the sample `m.name` (rust-nativo.js `put`): inflated into its store `dest` of files/ in place of the copy. The room of its index is held once its size is known
  async function gunzipTo(/** @type {{ blob: Blob, name: string, id: any }} */ m, /** @type {string} */ dest, /** @type {(frac: number) => void} */ tell) {
    await ARCH.ensureRoom(gzRoom(m.blob), m.name);
    const f = await inflate(m, "files", dest, tell);
    await ARCH.ensureRoom(f.size * (ARCH.ROOM - 1) / ARCH.ROOM, m.name);
    return /** @type {File} */ (f);
  }
  return { copyPrints, putPlain, putGz, gunzipTo };
}

/** the gate of the page's copies (lr_put): at most `k` run together, the others wait in the order of the list (`rank`, the row's place; equal or none: as they came), so
 * the first file of a drop gets the disk and reaches its builder first; `k` 0 = no gate (every copy at once). `onWait()` tells the page the file is queued;
 * `drop(name, err)` (lr_cancel) rejects a queued copy before it starts */
export function createCopyGate() {
  let run = 0;
  /** @type {{ name: string, k: number, rank: number, go: () => void, no: (e: any) => void }[]} */ const wait = [];
  const next = () => { while (wait.length && (wait[0].k <= 0 || run < wait[0].k)) { const w = /** @type {any} */ (wait.shift()); run++; w.go(); } };
  return {
    async through(/** @type {string} */ name, /** @type {number} */ k, /** @type {number} */ rank, /** @type {() => void} */ onWait, /** @type {() => Promise<any>} */ task) {
      const r = rank >= 0 ? rank : Infinity;
      if (k > 0 && (run >= k || wait.length)) {      // `go` counts it in `run`
        onWait();
        await new Promise((go, no) => { const at = wait.findIndex(w => w.rank > r); wait.splice(at < 0 ? wait.length : at, 0, { name, k, rank: r, go: () => go(undefined), no }); });
      }
      else run++;
      try { return await task(); } finally { run--; next(); }
    },
    drop(/** @type {string} */ name, /** @type {any} */ err) { for (let i = wait.length - 1; i >= 0; i--) if (wait[i].name === name) wait.splice(i, 1)[0].no(err); },
    get running() { return run; },
    get queued() { return wait.length; },
  };
}

/** which slots hold the index they are asked to open: `same(slot, ix)` is true when the index (size and lastModified) is the one `mark`ed and the slot was not dropped since */
export function createOpenGate() {
  /** @type {Map<number, string>} */ const seen = new Map();
  const stamp = (/** @type {{ size: number, lastModified?: number }} */ ix) => ix.size + ":" + (ix.lastModified || 0);
  return {
    same: (/** @type {number} */ slot, /** @type {{ size: number, lastModified?: number }} */ ix) => seen.get(slot) === stamp(ix),
    mark: (/** @type {number} */ slot, /** @type {{ size: number, lastModified?: number }} */ ix) => { seen.set(slot, stamp(ix)); },
    drop: (/** @type {number} */ slot) => { seen.delete(slot); },
    clear: () => { seen.clear(); },
  };
}

/** «reset»: closes the slots of the session before (`old`) and the indexes of the list, but not those of the files `keep` names, which the new session shares: parsing the scan table again takes seconds for a file of a million spectra.
 * @param {any} engine @param {Iterable<number>} old @param {Map<string, number>} lrSlot @param {{ drop: (slot: number) => void }} gate @param {string[]} [keep] */
export function newSession(engine, old, lrSlot, gate, keep = []) {
  for (const slot of new Set(old)) engine.close(slot);
  for (const [name, slot] of lrSlot) if (!keep.includes(name)) { engine.close(slot); gate.drop(slot); }
}

/** a memory refusal of the engine (routes_open.rs): the index is good, there is no room for it beside the files open */
export const noMemory = (/** @type {unknown} */ e) => typeof e === "string" && e.includes('"error.memoryBudget"');

/** opens a stored index with `open()`: a memory refusal passes on and the index stays (neither rebuilt nor removed), any other failure gives `failed(e)` */
export async function openStored(/** @type {() => Promise<any>} */ open, /** @type {(e: unknown) => any} */ failed) {
  try { return await open(); } catch (e) { if (noMemory(e)) throw e; return failed(e); }
}

/** whether `blob` is the file the index open in `slot` was built from (its size and its first and last 64 KB, `Index::built_from`) @param {any} engine @param {number} slot @param {Blob} blob */
function sameSource(engine, slot, blob) {
  const fr = new FileReaderSync();
  return engine.index_built_from(slot, blob.size, (/** @type {number} */ o, /** @type {number} */ n) => new Uint8Array(fr.readAsArrayBuffer(blob.slice(o, o + n))));
}
/** at boot: whether the copy `f` kept for `name` is shorter than, or other than, what its index was built from: its row says so (lr.js). Not a sample of a maker's file (`st`), whose copy is a stub,
 * nor a file read in place @param {{ engine: any, sul: { has: (n: string) => boolean } }} h @param {number} slot @param {string} name @param {Blob} f @param {any} st */
export function storedCut({ engine, sul }, slot, name, f, st) { return !st && !sul.has(name) && !sameSource(engine, slot, f); }
/** `blob` given for a cut copy: when it is the file the index was built from, only the copy is written again (index, role and work stay)
 * @param {{ ARCH: any, engine: any, lrFile: Map<string, File>, lrOpen: (n: string) => Promise<boolean> }} h @param {number} slot @param {string} name @param {Blob} blob */
export async function restoreCopy({ ARCH, engine, lrFile, lrOpen }, slot, name, blob) {
  if (!await lrOpen(name) || !sameSource(engine, slot, blob)) return { info: JSON.stringify({ same: false }) };
  const f = await ARCH.put("files", name, blob); lrFile.set(name, f);
  return { info: JSON.stringify({ same: true }), files: [[name, f]] };
}
