// @ts-strict
// @ts-noany
// Archive of the browser version: the files the student opened and their .mzidx indexes live in OPFS (the origin private file system),
// outside the memory of the page. The Rust engine's worker (rust-worker.js) and the index builders use this module, so they are the only places that hold
// OPFS handles; each is opened for one write and closed at once. Reading goes through File objects (getFile).
// Folders: files/ (the mzML), idx/ ("<name of the mzML>.mzidx"). No OPFS (an old Safari, a private window that refuses it): available() is false and the
// page says that the browser is too old (browser.js).
import { infoDi, nuovo } from "./manifesto.js";
const ROOT = "mzlab";
const STEP = 8 << 20;        // bytes written at a time (a Blob is read slice by slice, never whole)
/** @type {Promise<FileSystemDirectoryHandle> | null} */ let rootP = null;
// a function told of every change of the folders ("put" | "del", kind, name, size): the manifest of the files (migra.js) follows through it
/** @typedef {(ev: string, kind: string, name: string, size: number) => unknown} Told */
/** @type {Told | null} */ let onChange = null;
export const watch = (/** @type {Told} */ f) => { onChange = f; };
const told = (/** @type {string} */ ev, /** @type {string} */ kind, /** @type {string} */ name, /** @type {number} */ size) => {
  if (onChange) { try { Promise.resolve(onChange(ev, kind, name, size)).catch(() => {}); } catch (_) { /* optional */ } }
  try { channel().postMessage({ t: "file", ev, kind, name, size }); } catch (_) { /* optional */ }
};

// the other tabs hear of every change (BroadcastChannel "mzlab": { t: "file", ev, kind, name, size }); `listen(f)` is called for the ones that come from elsewhere
/** @type {BroadcastChannel | null} */ let bc = null;
const channel = () => bc || (bc = new BroadcastChannel("mzlab"));
export const listen = (/** @type {(m: unknown) => void} */ f) => { try { channel().addEventListener("message", e => f(e.data)); } catch (_) { /* no BroadcastChannel */ } };

// one tab at a time writes a file (Web Locks "mzlab-file:<kind>/<name>"): a lock held for more than WAIT_MS is not waited for silently, it is an error with a key
const WAIT_MS = 2000;
// thrown as a string: the worker answers it as an error of the engine (a key, not a fault)
const fail = (/** @type {string} */ key, /** @type {Record<string, unknown>} */ params) => JSON.stringify({ error_key: key, params });
/** @template T @param {string} kind @param {string} name @param {() => T | Promise<T>} fn */
export async function locked(kind, name, fn) {
  const L = self.navigator && navigator.locks;
  if (!L) return fn();
  const key = "mzlab-file:" + kind + "/" + name;
  // AbortSignal.timeout where it exists (its abort reason is a TimeoutError); a controller and a timer elsewhere (an AbortError)
  const ctl = typeof AbortSignal.timeout === "function" ? null : new AbortController(), timer = ctl ? setTimeout(() => ctl.abort(), WAIT_MS) : 0, signal = ctl ? ctl.signal : AbortSignal.timeout(WAIT_MS);
  try {
    return await L.request(key, { mode: "exclusive", signal }, async () => { clearTimeout(timer); return fn(); });
  } catch (e_) { const e = /** @type {Lanciato} */ (e_);
    if (e && (e.name === "TimeoutError" || e.name === "AbortError")) throw fail("error.fileInUse", { file: name });
    throw e;
  } finally { clearTimeout(timer); }
}

// A long job on one file (an index of a big file takes minutes) is serialised across tabs: a second tab waits its turn, with no time limit, instead of opening the
// same OPFS handle (a NoModificationAllowedError) or deleting the partial file of the first. The key is not the one of `locked`: the job writes through `put`/`promote`, which take that one.
export async function exclusive(/** @type {string} */ kind, /** @type {string} */ name, /** @type {() => Promise<any>} */ fn) {
  const L = self.navigator && navigator.locks;
  if (!L) return fn();
  return L.request("mzlab-job:" + kind + "/" + name, { mode: "exclusive" }, () => fn());
}

// Without persist() a browser may delete the samples and the work by itself. Only a window can ask (a worker has no persist()), so the page calls this; one question
// per visit, unless `again` (a batch that needs more room, quota-lotto.js). Firefox asks the person: the promise stays open until the answer, so no loading waits for it
let asking = /** @type {Promise<boolean> | null} */ (null), pending = false;
export function persistOnce(again = false) {
  if (asking && (pending || !again)) return asking;
  pending = true;
  return asking = (async () => {
    const s = navigator.storage;
    try { return !!(s && s.persist) && (await s.persisted() || await s.persist()); } catch (_) { return false; } finally { pending = false; }
  })();
}
// before a big write the room is checked (sources + their index take about 1.8 times the size)
export const BIG = 50 << 20, ROOM = 1.8;
// room promised to the files being loaded (file + index), not yet written: several files loaded together do not count the same free space twice
const held = new Map();
export const release = (/** @type {string} */ key) => { held.delete(key); };
export async function ensureRoom(/** @type {number} */ bytes, key = "") {
  if (bytes < BIG) return;
  const e = await estimate();
  if (!e.quota) return;                                      // unknown: not refused
  let promised = 0; for (const [k, v] of held) if (k !== key) promised += v;
  const need = bytes * ROOM, free = e.quota - e.usage - promised;
  if (need > free) throw fail("error.quota", { serve_mb: Math.ceil(need / 1048576), libero_mb: Math.max(0, Math.floor(free / 1048576)) });
  if (key) held.set(key, need);
}

export const available = () => {
  try { return !!(self.navigator && navigator.storage && /** @type {any} */ (navigator.storage).getDirectory && typeof FileSystemFileHandle !== "undefined" && /** @type {any} */ (FileSystemFileHandle.prototype).createSyncAccessHandle); }
  catch (_) { return false; }
};

const root = () => rootP || (rootP = navigator.storage.getDirectory().then(d => d.getDirectoryHandle(ROOT, { create: true })).catch(e => { rootP = null; throw e; }));
// the handle of a folder is asked for once (every lookup is a trip through the browser process, and a file of a big load takes about twenty); one that fails is asked for again
/** @type {Map<string, Promise<FileSystemDirectoryHandle>>} */ const dirs = new Map();
export const dir = (/** @type {string} */ kind) => {
  let p = dirs.get(kind);
  if (!p) { p = root().then(r => r.getDirectoryHandle(kind, { create: true })).catch(e => { dirs.delete(kind); throw e; }); dirs.set(kind, p); }
  return p;
};
// A reset in another tab removes the folders: the handles kept here are then dead, and every use of them fails (NotFoundError; WebKit: UnknownError, «unknown transient reason»).
// `use` gets one more try with the folder asked for again; a full disk or a file in use is no reason for it.
/** @template T @param {string} kind @param {(d: FileSystemDirectoryHandle) => Promise<T>} use @returns {Promise<T>} */
const inDir = async (kind, use) => {
  const d = await dir(kind);
  try { return await use(d); }
  catch (e_) {
    const e = /** @type {Lanciato} */ (e_);
    if (e && (e.name === "QuotaExceededError" || e.name === "NoModificationAllowedError")) throw e;
    rootP = null; dirs.clear();
    return use(await dir(kind));
  }
};

// Writes all of `data` at `at` into a sync handle. A full disk (or the quota of the origin) does not always throw: write() can return fewer bytes than asked, and a file silently
// cut short is unreadable later ("this file cannot be read"). A short write or a QuotaExceededError is the error.quota of the page, with the room needed and left.
// bytes really written (less than data.length: the disk or the quota is full; Chromium at its quota can also give back a count far above the bytes asked)
export function writeFull(/** @type {FileSystemSyncAccessHandle} */ ah, /** @type {Uint8Array} */ data, /** @type {number} */ at) {
  let done = 0;
  try { while (done < data.length) { const n = ah.write(data.subarray(done), { at: at + done }); if (!(n > 0 && n <= data.length - done)) break; done += n; } }
  catch (e_) { const e = /** @type {Lanciato} */ (e_); if (!(e && e.name === "QuotaExceededError")) throw e; }
  // a private window (ephemeral storage) can report a full write and keep nothing past its real limit (about 1 GiB of the origin, whatever `estimate().quota` says):
  // the last bytes are read back, and a mismatch counts as a short write
  if (done === data.length && done > 0) {
    const k = Math.min(done, 8), back = new Uint8Array(k);
    if (ah.read(back, { at: at + done - k }) < k || back.some((v, i) => v !== data[done - k + i])) return done - 1;
  }
  return done;
}
// the error of a refused write (as a string, like the other errors of the engine): `needed` bytes the whole file takes, `written` of them already kept. error.quota gives the
// room there was for it (what is free now and what it had written, which goes with it); when the browser says it has room for the rest, its estimate is what is wrong (a full disk, a private window that keeps about 1 GiB), and
// error.quotaWrite says where the write stopped, of how much, and the room the browser claims (the offset alone read as the size of the file)
export async function quotaError(/** @type {number} */ needed, written = 0) {
  const e = await estimate(), free = e && e.quota ? Math.max(0, e.quota - e.usage) : 0, mb = (/** @type {number} */ b) => Math.floor(b / 1048576), serve_mb = Math.ceil(needed / 1048576);
  if (free >= needed - written) return fail("error.quotaWrite", { serve_mb, scritti_mb: mb(written), libero_mb: mb(free) });
  return fail("error.quota", { serve_mb, libero_mb: mb(free + written) });
}
// a browser refusal for lack of room outside the writes above (a file could not even be created or emptied) as that same error; null for anything else. `source` = bytes of the file
// being loaded: a large one is read in place when its copy does not fit, so what it needs at least is its index
export async function quotaOf(/** @type {any} */ e, source = 0) {
  if (!e || typeof e !== "object" || e.name !== "QuotaExceededError") return null;
  return quotaError(Math.max(1048576, source * (source < BIG ? ROOM : ROOM - 1)));
}
// `total` = the size of the whole file when known (else the end of this piece)
export async function writeAll(/** @type {FileSystemSyncAccessHandle} */ ah, /** @type {Uint8Array} */ data, /** @type {number} */ at, total = 0) {
  const n = writeFull(ah, data, at);
  if (n < data.length) throw await quotaError(Math.max(total, at + data.length), at + n);
}

const drop = async (/** @type {FileSystemDirectoryHandle} */ d, /** @type {string} */ n) => { try { await d.removeEntry(n); } catch (_) { /* not there */ } };
const isThere = (/** @type {FileSystemDirectoryHandle} */ d, /** @type {string} */ n) => d.getFileHandle(n).then(() => true, e => !(e && e.name === "NotFoundError"));
/** `fn` on the file `to`, asked again while a reader holds it, about 10 s at most: another tab with the same file open reads its index through a handle (the leases below) that it closes when idle.
 * Then it is an error with a key; the browser's own error would count as a fault of the engine and lose the files read beside it. @template T @param {string} to @param {() => Promise<T>} fn @returns {Promise<T>} */
async function whenFree(to, fn) {
  for (let i = 0; ; i++) {
    try { return await fn(); }
    catch (e_) { const e = /** @type {Lanciato} */ (e_); if (!(e && e.name === "NoModificationAllowedError")) throw e; if (i >= 15) throw fail("error.fileInUse", { file: to }); }
    await new Promise(ok => setTimeout(ok, 50 << Math.min(i, 4)));
  }
}
async function copyFile(/** @type {FileSystemDirectoryHandle} */ d, /** @type {string} */ from, /** @type {string} */ to) {
  const f = await (await d.getFileHandle(from)).getFile(), th = await d.getFileHandle(to, { create: true }), ah = await whenFree(to, () => /** @type {any} */ (th).createSyncAccessHandle());
  try { ah.truncate(0); for (let off = 0; off < f.size; off += STEP) await writeAll(ah, new Uint8Array(await f.slice(off, off + STEP).arrayBuffer()), off, f.size); ah.flush(); if (ah.getSize() !== f.size) throw await quotaError(f.size, ah.getSize()); }
  finally { ah.close(); }
}
// The whole file `from` of `d` takes the name `to`; if that fails the file `to` of before is still there (`from` too: the caller removes it). move(directory, name) replaces in one
// step in every engine that has it (WebKit rejects move(name) with "Not enough arguments"); without it, or when it fails, a copy, with the old file kept beside until the copy is whole.
export async function replaceFile(/** @type {FileSystemDirectoryHandle} */ d, /** @type {string} */ from, /** @type {string} */ to) {
  const fh = await d.getFileHandle(from);
  if (typeof fh.move === "function") { try { await whenFree(to, () => fh.move(d, to)); return; } catch (e) { if (typeof e === "string") throw e; /* held for too long; any other failure: copied below */ } }
  const old = await isThere(d, to), keep = to + ".old.part";
  if (old) { try { await copyFile(d, to, keep); } catch (e) { await drop(d, keep); throw e; } }
  try { await copyFile(d, from, to); }
  catch (e) {
    if (!old) await drop(d, to); else if (await copyFile(d, keep, to).then(() => true, () => false)) await drop(d, keep);
    throw e;
  }
  await drop(d, keep); await drop(d, from);
}
// Writes kind/name with fill(handle) -> the size it must have, under the lock of the name. A file already there is not touched until the new one is whole: that one grows beside it
// (`.new.part`, which the cleaning removes if a closed tab leaves it) and then takes its place. What a failed write leaves is removed.
// `copy`: the user still has the file these bytes come from, so nobody waits for the disk (a flush of 1.5 GB takes about a second on a fast disk, far more on a slow one): the system writes it in its own time.
/** @param {(ah: FileSystemSyncAccessHandle) => Promise<number>} fill @param {boolean} [copy] */
const staged = (/** @type {string} */ kind, /** @type {string} */ name, fill, copy = false) => locked(kind, name, async () => {
  await dropLease(kind, name);
  const { d, old, at, ah } = await inDir(kind, async d => {
    const old = await isThere(d, name), at = old ? name + ".new.part" : name;
    return { d, old, at, ah: await (await d.getFileHandle(at, { create: true })).createSyncAccessHandle() };
  });
  try {
    if (ah.getSize() > 0) ah.truncate(0);      // never on an empty file: ext4 then writes the whole file to the disk at close(), as a flush does
    const size = await fill(ah);
    if (!copy) ah.flush();
    // the browser took the writes but the file is shorter (quota reached)
    if (ah.getSize() < size) throw await quotaError(size, ah.getSize());
    ah.close();
    if (old) { await dropLease(kind, name); await replaceFile(d, at, name); }
  } catch (e) {
    try { ah.close(); } catch (_) { /* already closed */ }
    await drop(d, at);
    throw e;
  }
  const f = await (await d.getFileHandle(name)).getFile();
  told("put", kind, name, f.size);
  return f;
});

// write `size` bytes produced by chunk(offset, length) -> Uint8Array into kind/name (replacing it)
/** @typedef {(offset: number, length: number) => Uint8Array | Promise<Uint8Array>} Chunker */
/** @typedef {(piece: Uint8Array, offset: number) => unknown} AfterPiece */
/** @param {AfterPiece} [after] @param {boolean} [copy] */
const write = (/** @type {string} */ kind, /** @type {string} */ name, /** @type {number} */ size, /** @type {Chunker} */ chunk, after, copy) => staged(kind, name, async ah => {
  // block N+1 is read while block N is written and hashed (`after` still sees the pieces in file order); a failed read is surfaced when its turn comes
  const read = (/** @type {number} */ off) => { const p = Promise.resolve(chunk(off, Math.min(STEP, size - off))); p.catch(() => {}); return p; };
  let next = size > 0 ? read(0) : null;
  for (let off = 0; off < size; off += STEP) {
    const b = await /** @type {Promise<Uint8Array>} */ (next);
    next = off + STEP < size ? read(off + STEP) : null;
    await writeAll(ah, b, off, size); if (after) await after(b, off);
  }
  return size;
}, copy);

// `size` bytes produced by chunk(offset, length) -> Promise<Uint8Array> -> File in OPFS (the desktop copies the index built by the native side)
// `after(piece, offset)`, when given, is awaited once the piece is written (the page takes the fingerprints of the file there: impronta.js); the piece is its to keep; `copy` as in `staged`
/** @type {(kind: string, name: string, size: number, chunk: Chunker, after?: AfterPiece, copy?: boolean) => Promise<File>} */
export const putChunks = (kind, name, size, chunk, after, copy) => write(kind, name, size, chunk, after, copy);

// the ranges of a partial copy: whole numbers, ascending, not overlapping and inside the file
/** @type {(ranges: number[][], size: number) => boolean} */
export const rangesOk = (ranges, size) => { let at = 0; for (const r of ranges) { if (!Array.isArray(r) || r.length !== 2) return false; const [a, b] = r; if (!Number.isSafeInteger(a) || !Number.isSafeInteger(b) || a < at || b < a || b > size) return false; at = b; } return true; };
// the file kind/name of `size` bytes of which only `ranges` ([start, end) pairs, ascending) are written, read with chunk(offset, length): the rest is zeros (the range copy of a
// .wiff.scan of which one sample is wanted, readers::ranges); the partial file is removed if something fails
/** @type {(kind: string, name: string, size: number, ranges: number[][], chunk: Chunker) => Promise<File>} */
export const putSparse = async (kind, name, size, ranges, chunk) => {
  if (!rangesOk(ranges, size)) throw fail("error.copyRanges", { file: name });
  return staged(kind, name, async ah => {
    // the whole size is taken first: with no room the copy fails here, before any range is written (ranges written and then dropped took, for a moment, the room of the indexes being built beside)
    try { ah.truncate(size); } catch (_) { /* the size below says it */ }
    if (ah.getSize() < size) throw await quotaError(size, ah.getSize());
    for (const [a, b] of ranges) for (let off = a; off < b; off += STEP) { const n = Math.min(STEP, b - off); await writeAll(ah, await chunk(off, n), off, size); }
    return size;
  });
};

// pieces of a size known only at the end (the mzML a .mzML.gz inflates to, rust-carica.js putGz): `next()` gives the next piece, null at the end; the partial file is removed if something fails
export const putStream = (/** @type {string} */ kind, /** @type {string} */ name, /** @type {() => Promise<Uint8Array | null>} */ next) => staged(kind, name, async ah => {
  let at = 0;
  for (let p = await next(); p; p = await next()) { if (p.length) { await writeAll(ah, p, at); at += p.length; } }
  return at;
});
// removes kind/name unless a tab is writing it now (its Web Lock is held): the leftovers of a write that a closed tab or a crash stopped
export async function removeIfFree(/** @type {string} */ kind, /** @type {string} */ name) {
  const L = self.navigator && navigator.locks;
  if (!L) return remove(kind, name);
  await L.request("mzlab-file:" + kind + "/" + name, { ifAvailable: true }, async l => { if (l) await remove(kind, name); });
}

// a Blob, an ArrayBuffer or a Uint8Array -> File in OPFS
export async function put(/** @type {string} */ kind, /** @type {string} */ name, /** @type {Blob | ArrayBuffer | Uint8Array} */ data) {
  if (data instanceof Blob) return write(kind, name, data.size, async (/** @type {number} */ o, /** @type {number} */ n) => new Uint8Array(await data.slice(o, o + n).arrayBuffer()));
  const u8 = data instanceof Uint8Array ? data : new Uint8Array(data);
  return write(kind, name, u8.length, async (/** @type {number} */ o, /** @type {number} */ n) => u8.subarray(o, o + n));
}

// a file written under a temporary name (by a worker of the pool) takes its final name; a half-written file never has it
export const promote = (/** @type {string} */ kind, /** @type {string} */ from, /** @type {string} */ to) => locked(kind, to, async () => {
  await dropLease(kind, from); await dropLease(kind, to);
  const d = await inDir(kind, async d => { await d.getFileHandle(from); return d; });
  // a file of a newer program (another tab, a later version of the page) is never replaced by an older one
  if (kind === "idx" || kind === "feat") {
    const old = await d.getFileHandle(to).then(h => h.getFile(), () => null), info = old && await infoDi(kind, old).catch(() => null);
    if (nuovo(kind, info)) { await drop(d, from); throw fail("error.newerFormat", { file: to, version: /** @type {import("./manifesto.js").Info} */ (info).versione_formato }); }
  }
  await replaceFile(d, from, to);
  const f = await (await d.getFileHandle(to)).getFile();
  told("put", kind, to, f.size);
  return f;
});

// ---- read leases: the worker of the engine reads an index in use through a SyncAccessHandle (direct, no copy through the browser process, which a File read has).
// The handle is shared with other readers (exclusive in a browser that ignores the mode), and no one writes the file while it is open, so it is closed after LEASE_IDLE ms without reads and whenever the worker has no request in flight (parkAll; another tab can write the file), before this worker writes, moves or removes the file,
// and reopened by wake() at the next request. Without a handle (taken, or not supported) leaseRead() answers -1 and the caller reads the File as before.
/** @typedef {{ kind: string, name: string, ah: FileSystemSyncAccessHandle | null, fh: FileSystemFileHandle | null, dh: FileSystemDirectoryHandle | null, timer: number, last: number, open: Promise<void> | null, dead: boolean }} Lease */
const LEASE_IDLE = 2000, leases = /** @type {Map<string, Lease>} */ (new Map());   // a lease keeps the FileSystemFileHandle (`fh`) of its file between two openings
const lkey = (/** @type {string} */ kind, /** @type {string} */ name) => kind + "/" + name;
// a lease only reads: a source file of a maker (files/) is shared with the builders, an index (idx/) with the workers of Flow, which would otherwise wait for a map that is still drawing and give up
const MODE = /** @type {Record<string, { mode: "read-only" } | undefined>} */ ({ files: { mode: "read-only" }, idx: { mode: "read-only" } }), sah = (/** @type {FileSystemFileHandle} */ fh, /** @type {string} */ kind) => /** @type {any} */ (fh).createSyncAccessHandle(MODE[kind]);
function park(/** @type {Lease} */ l) { clearTimeout(l.timer); l.timer = 0; if (l.ah) { try { l.ah.close(); } catch (_) { /* already closed */ } l.ah = null; } }
function arm(/** @type {Lease} */ l) { l.timer = setTimeout(() => { const rest = l.last + LEASE_IDLE - performance.now(); if (rest > 0) { arm(l); } else park(l); }, LEASE_IDLE); }
async function openLease(/** @type {Lease} */ l) {
  if (l.ah || l.open) return l.open;
  l.open = (async () => {
    try {
      // the handle of the file (and of its directory) is kept between two openings: a request that wakes the lease does not walk the tree again; any failure looks the file up afresh
      let ah;
      try { ah = await sah(l.fh || (l.fh = await (await (l.dh || (l.dh = await dir(l.kind)))).getFileHandle(l.name)), l.kind); }
      catch (e_) { const e = /** @type {Lanciato} */ (e_);
        if (!l.fh || (e && e.name === "NoModificationAllowedError")) { l.fh = l.dh = null; throw e; }
        l.fh = l.dh = null; ah = await inDir(l.kind, async d => sah(l.fh = await (l.dh = d).getFileHandle(l.name), l.kind));
      }
      // dropped while it was opening: never keep a handle nobody owns
      if (l.dead) { try { ah.close(); } catch (_) { /* already closed */ } return; }
      l.ah = ah; l.last = performance.now(); arm(l);
    } catch (_) { l.ah = null; }
    finally { l.open = null; }
  })();
  return l.open;
}
// the file is about to be written, moved or removed by this worker: the handle is closed first (an opening in flight is waited for)
export async function dropLease(/** @type {string} */ kind, /** @type {string} */ name) { const k = lkey(kind, name), l = leases.get(k); if (!l) return; leases.delete(k); l.dead = true; await l.open; park(l); }
export async function lease(/** @type {string} */ kind, /** @type {string} */ name) {
  if (!available()) return false;
  const k = lkey(kind, name);
  if (!leases.has(k)) leases.set(k, { kind, name, ah: null, fh: null, dh: null, timer: 0, last: 0, open: null, dead: false });
  const l = /** @type {Lease} */ (leases.get(k)); await openLease(l); return !!l.ah;
}
// bumped by every wake(): a parkAll() that was waiting on an opening when a request woke the leases must not close the handles that request is about to read
let wakeGen = 0;
export async function parkAll() { const g = wakeGen; for (const l of leases.values()) { await l.open; if (g !== wakeGen) return; park(l); } }
// `only`: files of idx/ the request will read, `files`: those of files/ (undefined = every lease); parkAll closes whatever is open, so a lease the request opens itself (lease()) is released too
export async function wake(/** @type {string[] | undefined} */ only, /** @type {string[]} */ files = []) {
  wakeGen++;
  const want = only && new Set([...only.map(n => lkey("idx", n)), ...files.map(n => lkey("files", n))]);
  await Promise.all([...leases.entries()].filter(([k]) => !want || want.has(k)).map(([, l]) => (l.ah ? (l.last = performance.now(), 0) : openLease(l))));
}
/** bytes read into `buf` at `at` (the number read), or -1 when there is no handle */
export function leaseRead(/** @type {string} */ kind, /** @type {string} */ name, /** @type {Uint8Array} */ buf, /** @type {number} */ at) {
  const l = leases.get(lkey(kind, name));
  if (!l || !l.ah) return -1;
  try { l.last = performance.now(); return l.ah.read(buf, { at }); } catch (_) { return -1; }
}

export async function get(/** @type {string} */ kind, /** @type {string} */ name) {
  try { return await inDir(kind, async d => (await d.getFileHandle(name)).getFile()); } catch (_) { return null; }
}

// the file of files/ an entry of idx/ belongs to: its index, centroid index and key (rust-flow-centroid.js), and the parts of an index still being written
export const idxOwner = (/** @type {string} */ name) => name.replace(/((\.cen)?\.(mzidx(\.sp)?(\.part)?|key)|\.sul)$/, "");
/** the files of a folder; `want(name)` chooses them before their size and date are asked (one trip per file: with 200 files open, the whole folder costs hundreds) */
export async function list(/** @type {string} */ kind, /** @type {((name: string) => boolean) | undefined} */ want = undefined) {
  const out = [], entries = await inDir(kind, async d => { const all = []; for await (const [name, h] of d.entries()) if (h.kind === "file" && !(want && !want(name))) all.push({ name, h }); return all; });
  for (const { name, h } of entries) {
    try { const f = await /** @type {FileSystemFileHandle} */ (h).getFile(); out.push({ name, size: f.size, lastModified: f.lastModified }); } catch (_) { /* vanished meanwhile */ }
  }
  return out;
}

export async function remove(/** @type {string} */ kind, /** @type {string} */ name) {
  await dropLease(kind, name);
  try { await inDir(kind, d => d.removeEntry(name)); told("del", kind, name, 0); return true; } catch (_) { return false; }
}

// removes kind/name that the worker of a builder stopped by «Cancel» may still hold for a moment (its handles close after terminate): tried again while it is there, about 5 s at most
export async function removeHeld(/** @type {string} */ kind, /** @type {string} */ name) {
  for (let i = 0; i < 10; i++) {
    if (await remove(kind, name) || !(await get(kind, name))) return;
    await new Promise(r => setTimeout(r, 50 << Math.min(i, 4)));
  }
}

export async function clear(/** @type {string} */ kind) {
  for (const e of await list(kind)) await remove(kind, e.name);
}

export async function estimate() {
  try { const e = await navigator.storage.estimate(); return { usage: e.usage || 0, quota: e.quota || 0 }; } catch (_) { return { usage: 0, quota: 0 }; }
}
