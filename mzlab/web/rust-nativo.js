// @ts-strict
// Files of a maker (Thermo .raw, SCIEX .wiff + .wiff.scan, Agilent .D folder) read as they are, in the engine's worker (rust-worker.js): no mzML is written. The members of a dataset
// are kept in OPFS `files/` under flat names; a sample is a «file» of the program called `x.mzML` whose bytes are a small JSON (the stub: which members, which sample), so the list of the
// files, the index (`idx/x.mzML.mzidx`) and the removal work as for any mzML. The engine reads the members through their offsets (crates/mzlab-wasm/src/natives.rs).
import { putChunks, putSparse, ensureRoom, release, ROOM, BIG } from "./archivio.js";
import { createPrefetch } from "./rust-prefetch.js";
import { openSource, leaseSource } from "./lettura-sync.js";
import { steadyReader, watched, gone, lostOf } from "./steady-source.js";
import { rawSink } from "./rust-opfs.js";
import { W } from "./nativo-fasi.js";
import { createEsterno, famigliaEsterna } from "./lettore-esterno.js";
import { loadModulo, trapGuard } from "./carica-modulo.js";
import { createTicNativo } from "./tic-nativo.js";
import { createIndexAhead } from "./rust-index-ahead.js";

export const MAGIC = "mzlab/nat1";
const START = `{"mzlab":"${MAGIC}"`;                     // how every stub begins (JSON.stringify keeps the order of the keys)
export const PREFIX = "nat~";                              // the members of a dataset in files/: nat~<key>~<path with ~ for />
const TICK = 200;                                         // ms between two progress messages
const PHASES = { 1: "sha", 4: "open", 2: "scans", 3: "chrom" };        // the phase numbers of build_mzidx_native -> the phases of W (nativo-fasi.js), in the order they run
const SHOWN = { sha: "read", open: "open", scans: "scans", chrom: "chrom" };  // the name of the phase the page shows

/** @typedef {{ name: string, store: string, size: number, mtime?: number, sha256?: string, sha1?: string, probe?: string, gz?: { name: string, size: number, mtime: number } }} StubMember (`gz`: the .gz the user gave, inflated into the store; `mtime`: lastModified of the file given; the fingerprints taken during the copy; a stub without them gets them from the engine as before) */
/** @typedef {{ mzlab: string, ds: string, c: number, id: number, centroid: boolean, members: StubMember[], size: number, dim?: number | null, sul?: boolean, lean?: string, measured?: boolean, mod?: string, rt?: ArrayLike<number> }} Stub (`lean`: the error of the index that did not fit with the profile scans, the sample is read without them; `measured`: the m/z without the lock mass correction of the reader; `mod`: the readers module the engine reads the dataset through, a SCIEX variant) */

/** the stub in a File of the archive, or null when it is an ordinary file (an mzML, a member) */
export async function readStub(/** @type {Blob} */ f) {
  if (!f || f.size < 20) return null;
  // its head tells it from an mzML, not its size: a run folder of hundreds of members makes a stub of more than 64 KB
  try { if (await f.slice(0, START.length).text() !== START) return null; const j = JSON.parse(await f.text()); return j && j.mzlab === MAGIC ? /** @type {Stub} */ (j) : null; } catch (_) { return null; }
}

/** the file or folder the user opened: the first member, or the folder its name starts with («Example.D/AcqData/...»); the sample is listed under an mzML name */
export const sourceOf = (/** @type {Stub} */ st) => String(st.members[0]?.gz?.name || st.members[0]?.name || "").split("/")[0];

/** `[sha256, sha1, probe]` of each member, flat, when the stub has them all (taken during the copy); undefined otherwise */
export function prints(/** @type {StubMember[]} */ members) {
  return members.length && members.every(m => m.sha256 && m.sha1 && m.probe) ? members.flatMap(m => [m.sha256, m.sha1, m.probe]) : undefined;
}

/** `read(member, offset, length)` over some Files, as natives.rs wants it (with `into` over handles); `seen(i, end)` is told how far each member was read */
export function reader(/** @type {Blob[]} */ files, /** @type {((i: number, end: number) => void) | undefined} */ seen, /** @type {import("./lettura-sync.js").Fonte[] | undefined} */ fonti = undefined) {
  const fr = new FileReaderSync(), rd = fonti ? fonti.map(f => f.read) : files.map(f => (/** @type {number} */ o, /** @type {number} */ n) => new Uint8Array(fr.readAsArrayBuffer(f.slice(o, o + n))));
  const read = (/** @type {number} */ i, /** @type {number} */ o, /** @type {number} */ n) => { const b = rd[i](o, n); if (seen) seen(i, o + b.length); return b; };
  // over handles, `read.into(i, offset, view)`: the engine (natives/member.rs) and the readers modules (reading.rs) give a view of their memory, the handle reads into it
  if (fonti) read.into = (/** @type {number} */ i, /** @type {number} */ o, /** @type {Uint8Array} */ v) => { const k = fonti[i].into(o, v); if (seen) seen(i, o + k); return k; };
  return read;
}

/** runs `fn(read)` with the members of `st` read through read-only handles of their OPFS copies, closed when it ends (a reader kept longer goes on through the Blobs) @template T @param {Stub} st @param {Blob[]} files @param {(read: ReturnType<typeof reader>) => T} fn @returns {Promise<T>} */
async function viaHandles(st, files, fn) {
  const fonti = await Promise.all(files.map((f, i) => openSource("files", st.members[i].store, f)));
  try { return fn(Object.assign(reader(files, undefined, fonti), { lean: st.lean, measured: st.measured })); } finally { fonti.forEach(f => f.close()); }
}

/** runs in the index builder (idx-worker.js): builds the .mzidx of the sample with `build_mzidx_native` of the .wasm (given, so this module has no import of it); `write(offset, bytes)` writes it (`bytes`, and those of `spill.put` and `writeCen`, are views of the engine's memory valid during the call only: written at once, never kept, no call to the engine meanwhile); `progress({frac, phase, done, total})` is told the overall fraction 0..1 and, in the phases that read the scans, how many of the sample's scans are done; `cap`: the budget of the instance in MB (an index that would not fit ends in error.memoryBudget before a scan is decoded; 0 the default) */
// the fingerprints a builder waits for once its first pass is done (`lateJob`): Int32 [state (0 waiting, 1 there, 2 none), length], then their JSON
const LATE_BYTES = 64 << 10, LATE_WAIT_MS = 600000;
/** the shared buffer of `lateJob` gets the fingerprints (null: none, the builder reads the members itself) */
function fillLate(/** @type {SharedArrayBuffer} */ sab, /** @type {string[] | null} */ o) {
  const i = new Int32Array(sab, 0, 2), b = o && new TextEncoder().encode(JSON.stringify(o));
  if (b && b.length <= LATE_BYTES - 8) { new Uint8Array(sab, 8).set(b); i[1] = b.length; Atomics.store(i, 0, 1); } else Atomics.store(i, 0, 2);
  Atomics.notify(i, 0);
}
/** in the builder: waits for the fingerprints of `fillLate` (the build is synchronous: no message can reach it); null when there are none */
function waitLate(/** @type {SharedArrayBuffer} */ sab) {
  const i = new Int32Array(sab, 0, 2);
  Atomics.wait(i, 0, 0, LATE_WAIT_MS);
  return Atomics.load(i, 0) === 1 ? JSON.parse(new TextDecoder().decode(new Uint8Array(sab, 8, i[1]).slice())) : null;
}

export async function buildNative(/** @type {Function} */ build_mzidx_native, /** @type {{ prepara: (names: string[], known?: StubMember[], mod?: string) => Promise<void>, decoded: Function }} */ ext, /** @type {{ st: Stub, files: Blob[], late?: SharedArrayBuffer }} */ j, /** @type {string} */ name, /** @type {(o: number, d: Uint8Array) => void} */ write, /** @type {(p: { frac: number, phase: string, done: number, total: number }) => void} */ progress, /** @type {number} */ budget, /** @type {{ put: (o: number, d: Uint8Array) => void, get: (o: number, n: number) => Uint8Array, share: () => number } | null} */ spill = null, /** @type {((o: number, d: Uint8Array) => void) | undefined} */ writeCen = undefined, /** @type {number} */ cap = 0, /** @type {Promise<any> | undefined} */ helpers = undefined, /** @type {number} */ room = 0) {
  // fingerprints that come later (`late`) are not needed by the table: a word in place of the SHA-1, or the module would read the whole member to take it
  await ext.prepara(j.st.members.map(x => x.name), j.late ? j.st.members.map(x => ({ ...x, sha1: x.sha1 || "late" })) : j.st.members, j.st.mod);
  const sizes = j.files.map(f => f.size), all = sizes.reduce((a, b) => a + b, 0) || 1, high = sizes.map(() => 0);
  const given = prints(j.st.members) || (j.late ? () => waitLate(/** @type {SharedArrayBuffer} */ (j.late)) : undefined), w = given ? { ...W, sha: 0, scans: W.scans + W.sha } : W;          // the fingerprints of the copy, now or once the first pass is done: no phase to read the members again
  const order = ["sha", "open", "scans", "chrom"];
  let phase = given ? "open" : "sha", last = 0, done = 0, total = 0, from = 0, spilled = false;
  const base = () => { let b = w.copy; for (const k of order) { if (k === phase) break; b += w[k]; } return b; };
  // how far the phase has got: the index counts the scans of the sample (step of the engine; the bytes of a .wiff.scan are those of every sample); the chromatograms and the index count
  // the peaks read back from the scratch file when the scans did not fit in the budget, else the scans decoded again, else the bytes of the members read
  const within = () => phase === "chrom" && spill && spilled ? spill.share()
    : phase === "scans" && total || phase === "chrom" && total && done > from ? Math.min(1, (done - from) / total) : Math.min(1, high.reduce((a, b) => a + b, 0) / all);
  const put = spill ? (/** @type {number} */ o, /** @type {Uint8Array} */ d) => { spilled = true; spill.put(o, d); } : undefined;
  const get = spill ? (/** @type {number} */ o, /** @type {number} */ n) => { tell(false); return spill.get(o, n); } : undefined;
  const tell = (/** @type {boolean} */ force) => {
    const t = performance.now(); if (!force && t - last < TICK) return; last = t;
    progress({ frac: Math.min(0.999, base() + w[phase] * within()), phase: SHOWN[phase], done: phase === "scans" ? done - from : 0, total: phase === "scans" ? total : 0 });
  };
  // the members are read from their copies in OPFS through read-only handles (a Blob where there is none), closed when the build ends
  const fonti = await Promise.all(j.files.map((f, i) => openSource("files", j.st.members[i].store, f)));
  const rd = reader(j.files, (i, end) => { if (end > high[i]) high[i] = end; tell(false); }, fonti);
  if (j.st.lean || j.st.measured) Object.assign(rd, { lean: j.st.lean, measured: j.st.measured });
  // the helpers of a big file (idxpool.js) order the rounds of the index; a single `.raw`, a Waters folder or a timsTOF TDF run has its scans decoded ahead too, once the builder has its handles
  const help = await helpers, runs = help?.workers.length && !writeCen ? await (await import("./idx-scansioni.js")).forBuild(help.workers, j) : null;
  if (runs) ext.decoded(runs);
  try {
    // Phase zero supplies a snapshot of the already open reader. Hold it until
    // scans begin: the page clears old previews on every "open" event.
    /** @type {{rt: Float64Array, tic: Float64Array, y: Float64Array} | undefined} */
    let trace;
    let sent = false;
    const enter = (/** @type {number} */ p, /** @type {Float64Array} */ rt, /** @type {Float64Array} */ tic) => {
      if (p === 0) { if (!j.st.rt && rt && tic) trace = { rt, tic, y: tic }; return; }
      phase = PHASES[p] || phase; high.fill(0); from = done;
      if (phase === "chrom") runs?.stop();      // the helpers go on to the rounds
      if (p === 2 && trace && !sent) {
        postMessage({ op: "progress", frac: base(), phase: SHOWN[phase], done: 0, total, early_tic: trace });
        sent = true;
      } else tell(true);
    };
    const stats = build_mzidx_native(j.st.members.map(x => x.name), Float64Array.from(sizes), rd, j.st.c, name, j.st.centroid, write, budget,
      enter, given, put, get, writeCen,
      (/** @type {number} */ d, /** @type {number} */ n, /** @type {number} */ rt, /** @type {Uint8Array} */ packet) => {
        done = d; total = n;
        if (phase === "scans" && sent && trace && packet?.byteLength && packet.buffer instanceof ArrayBuffer && Number.isFinite(rt)) {
          // wasm-bindgen copies this one packet into a dedicated JS array.
          const buf = packet.buffer, early_tic = { ...trace, apex: { rt, buf } };
          trace = undefined;
          postMessage({ op: "progress", frac: Math.min(0.999, base() + w[phase] * within()), phase: SHOWN[phase], done: done - from, total, early_tic }, { transfer: [buf] });
        } else tell(false);
      }, cap, help?.rounds, room / 1048576);
    lostOf(fonti, j.st.members.map(x => x.name)); return stats;
  } catch (e) { lostOf(fonti, j.st.members.map(x => x.name)); throw e; } finally { runs?.stop(); fonti.forEach(f => f.close()); }
}
/** the SRM traces of a sample (`srm::impacchetta` bytes; mzFinder integrates the MRM files from them, no mzML is written): `native_srm` gives the bytes once to its sink @param {Stub} st @param {(st: Stub) => Promise<Blob[]>} memberFiles @param {Function} native_srm @param {{ prepara: (names: string[], known?: StubMember[], mod?: string) => Promise<void> }} ext */
async function srmDi(st, memberFiles, native_srm, ext) {
  const files = await memberFiles(st);
  await ext.prepara(st.members.map(x => x.name), st.members, st.mod);
  /** @type {Uint8Array | null} */ let out = null;
  await viaHandles(st, files, rd => native_srm(st.members.map(x => x.name), Float64Array.from(files.map(f => f.size)), rd, st.c, st.centroid, (/** @type {Uint8Array} */ b) => { out = b; }));
  return out;
}

/** runs `fn(read)` over the dropped Files themselves: a member that changed or went away meanwhile is told by name, never as a fault of the engine @template T @param {{ name: string, blob: Blob }[]} members @param {(read: (i: number, o: number, n: number) => Uint8Array) => T} fn @returns {T} */
function dropped(members, fn) {
  const fr = new FileReaderSync(), w = members.map(x => watched(x.blob.size, (o, n) => new Uint8Array(fr.readAsArrayBuffer(x.blob.slice(o, o + n))), false));
  const lost = () => { const i = w.findIndex(x => x.lost()); if (i >= 0) throw gone(members[i].name); };
  let r; try { r = fn((i, o, n) => w[i].read(o, n)); } catch (e) { lost(); throw e; }
  lost(); return r;
}

/** the samples of the dataset a page describes: JSON `{format, samples: [{id, name, scans}]}` @param {Function} native_samples @param {{ prepara: (names: string[], known?: StubMember[], mod?: string) => Promise<void>, direct: (names: string[], fn: string) => Function | null }} ext @param {{ name: string, blob: Blob }[]} members */
async function samplesDi(native_samples, ext, members, listing) {
  await ext.prepara(members.map(x => x.name));
  const names = members.map(x => x.name);
  return dropped(members, rd => (ext.direct(names, "native_samples") || native_samples)(names, Float64Array.from(members.map(x => x.blob.size)), rd, !!listing));      // a SCIEX pair: the listing of the `sciex` module
}

/** `parentms2/1` of a reference MS2 recorded in a vendor file (the Flow parent card): `parent_ms2_native` of the engine over the dropped Files, a `.raw` through `thermo`
 * @param {Function} parent_ms2_native @param {{ prepara: (names: string[], known?: StubMember[], mod?: string) => Promise<void> }} ext @param {{ members: { name: string, blob: Blob }[], sample?: number, file: string, scan: number, sha?: string }} m */
async function parentMs2Di(parent_ms2_native, ext, m) {
  await ext.prepara(m.members.map(x => x.name));
  return dropped(m.members, rd => parent_ms2_native(m.members.map(x => x.name), Float64Array.from(m.members.map(x => x.blob.size)), rd, m.sample ?? undefined, m.file, m.scan, m.sha || undefined));
}

/** the byte ranges of the members that the samples `text` (`1,3,5`) of a dataset need: JSON `sample-select/1` with `--ranges` of the engine's `sample_ranges` (container and index read, the data file never) @param {Function} sample_ranges @param {{ prepara: (names: string[], known?: StubMember[], mod?: string) => Promise<void>, direct: (names: string[], fn: string) => Function | null }} ext @param {{ name: string, blob: Blob }[]} members @param {string} text */
async function planDi(sample_ranges, ext, members, text) {
  await ext.prepara(members.map(x => x.name));
  const names = members.map(x => x.name);
  return dropped(members, rd => (ext.direct(names, "sample_ranges") || sample_ranges)(names, Float64Array.from(members.map(x => x.blob.size)), rd, text));
}

/** the copies a sample is read from: what the traces its builder was told go by (told-traces.js) */
const toldKey = (/** @type {Stub} */ st) => JSON.stringify([st.ds, st.members.map(m => [m.store, m.size, m.mtime])]);

/** What the page reads of a sample of a maker's file by itself: the series of the instrument log (`status:…`, `trailer:…`) and the scans with their ion mobility. One session of the module is kept for them and closed when idle (a second copy of a big file is not held longer than it is used). */
function registroDi(stubOf, memberFiles, ext, jerr) {
  /** @type {{ name: string, s: any, c: number, timer: any } | null} */
  let log = null;
  const IDLE = 30000;
  const close = () => { if (log) { clearTimeout(log.timer); try { log.s.close(); } catch (_) { /* already closed */ } log = null; } };
  /** the session over the sample `name`; null when it is no sample of a maker's file */
  async function sessionOf(/** @type {string} */ name) {
    if (!log || log.name !== name) {
      close();
      const st = await stubOf(name);
      if (!st) return null;
      const files = await memberFiles(st);
      await ext.prepara(st.members.map(m => m.name), undefined, st.mod);
      const s = await viaHandles(st, files, rd => ext.open(st.members.map(m => m.name), Float64Array.from(files.map(f => f.size)), Object.assign(rd, { told: toldKey(st) })));      // the session outlives the handles (idle: none held); its later reads use the Blobs
      if (!s) jerr("err.route.unavailable");
      log = { name, s, c: st.c || 0, timer: 0 };
    }
    clearTimeout(log.timer);
    const cur = log;
    cur.timer = setTimeout(() => { if (log === cur) close(); }, IDLE);
    return cur;
  }
  /** one series as the module's chromatogram JSON; the points are computed here, when asked for */
  async function registro(/** @type {string} */ name, /** @type {string} */ id) {
    const cur = await sessionOf(name) || jerr("err.session.fileNotFound");
    return cur.s.chromatogram(0, id);
  }
  /** `frame(k)`: scan `k` with the ion mobility of its points (crates/mzlab-core/src/mobility_frames.rs); null when `name` is an mzML */
  async function framesOf(/** @type {string} */ name) {
    const cur = await sessionOf(name);
    if (cur && !cur.s.frame) jerr("err.mobility.none");      // a family without ion mobility
    return cur && ((/** @type {number} */ k) => cur.s.frame(cur.c, k));
  }
  return { registro, framesOf, forget: (/** @type {string} */ n) => { if (log && log.name === n) close(); }, forgetAll: close };
}


const WHOLE = new Map();                                  // dataset key, name, size and date of a member copied in part -> Promise of the fingerprints of the user's whole File
/** a member copied in part (zeros elsewhere): the index must record the fingerprints of the user's File, not of the copy, so the hash workers read the File once for all
 *  the samples and the builder waits for them (`hashing`); nothing is awaited here */
function whole(/** @type {any} */ impronte, /** @type {Map<string, string[]>} */ taken, /** @type {Map<string, Promise<string[] | null>> | undefined} */ hashing, /** @type {string} */ store, /** @type {Blob} */ blob) {
  if (!hashing || taken.has(store) || hashing.has(store) || !impronte?.file) return;
  const { key, name } = storeParts(store), id = [key, name, blob.size, /** @type {any} */ (blob).lastModified || 0].join("|");
  let job = WHOLE.get(id);
  if (!job) { const r = impronte.file(blob); if (!r) return; job = r.all.catch(() => null); WHOLE.set(id, job); job.then((/** @type {string[] | null} */ o) => { if (!o) WHOLE.delete(id); }); }
  hashing.set(store, job.then((/** @type {string[] | null} */ o) => { if (o) taken.set(store, o); hashing.delete(store); return o; }));
}
/** one member copied to OPFS unless it is there (or being written for another sample); its fingerprints are taken in the same pass, or, for a member already there that this worker did not copy, read from a stub of another sample (`known`).
 *  With `hashing` the copy waits for the SHA-1 at most (`free` of impronta.js): the rest of the hash goes on, `hashing` holds its promise until it ends and `settle` writes it in the stub */
export async function copyMember(/** @type {{ ARCH: any, impronte?: { start: (size: number) => import("./impronta.js").Presa, free?: (size: number, source: Blob) => import("./impronta.js").Libera | null, file?: (file: Blob, onRead?: (n: number) => void) => { sha1: Promise<string | null>, all: Promise<string[] | null> } | null }, writing: Map<string, Promise<void>>, taken: Map<string, string[]>, hashing?: Map<string, Promise<string[] | null>>, known?: (store: string, size: number, mtime: number) => Promise<string[] | null>, sparse?: typeof putSparse, ready?: (store: string, blob: Blob) => boolean, counts?: { checked: number, ready: number } }} */ { ARCH, impronte, writing, taken, hashing, known, sparse = putSparse, ready, counts }, /** @type {Blob & { name?: string }} */ blob, /** @type {string} */ store, /** @type {(n: number) => void} */ bump, /** @type {number[][] | undefined} */ ranges = undefined) {
  const from = (/** @type {number} */ end) => { const r = steadyReader(blob, blob.name || storeParts(store).name, end); return Object.assign(async (/** @type {number} */ o, /** @type {number} */ n) => { const b = await r(o, n); bump(b.length); return b; }, { steady: r.steady }); };
  if (ready && ready(store, blob)) { if (counts) counts.ready++; bump(blob.size); return; }      // copied (and its fingerprints looked up) by the dialog's prefetch, held since: nothing to check again
  if (counts) counts.checked++;
  const have = await ARCH.get("files", store);
  if (writing.has(store)) { await writing.get(store); bump(blob.size); return; }
  if (have && have.size === blob.size) { bump(blob.size); if (!taken.has(store) && known) { const o = await known(store, blob.size, /** @type {any} */ (blob).lastModified || 0); if (o) taken.set(store, o); } if (ranges) whole(impronte, taken, hashing, store, blob); return; }
  // only some byte ranges are wanted (the sample chosen in a big .wiff.scan, `nat.ranges` of the engine's copy plan): a sparse file, whose fingerprints are those of the user's File (`whole`)
  if (ranges) { const job = sparse("files", store, blob.size, ranges, from(ranges.length ? ranges[ranges.length - 1][1] : 0)).then(() => {}); writing.set(store, job); try { await job; } finally { writing.delete(store); } whole(impronte, taken, hashing, store, blob); return; }
  const source = from(blob.size), free = hashing && impronte?.free ? impronte.free(blob.size, blob) : null, pass = free || (impronte ? impronte.start(blob.size) : null);      // each piece goes to the hash once written
  const job = putChunks("files", store, blob.size, source, pass ? b => pass.add(b) : undefined, true)
    .then(async (/** @type {File} */ f) => {
      if (free && hashing) {
        const r = free.end(f), sha1 = r.beside ? null : await r.sha1.catch(() => null);
        if (sha1) taken.set(store, ["", sha1, ""]);                     // the stub has the SHA-1 the reader of the members needs; the rest arrives later
        hashing.set(store, Object.assign(r.all.catch(() => null).then(async o => { const own = r.beside && !(await source.steady()) ? null : o; if (own) taken.set(store, own); hashing.delete(store); return own; }), { sha1: r.sha1.catch(() => null) }));      // hashed from the user's File after it changed: not the fingerprints of the copy, the builder takes those
        return;
      }
      const o = pass && await /** @type {import("./impronta.js").Presa} */ (pass).end().catch(() => null); if (o) taken.set(store, o);
    }, async e => { if (free) free.drop(); else if (pass) /** @type {import("./impronta.js").Presa} */ (pass).end().catch(() => null); throw e; });
  writing.set(store, job);
  try { await job; } finally { writing.delete(store); }
}

/** the byte ranges of member `x` of `nat` to copy, when the engine's plan (`nat.ranges`: member name -> [[start, end], ..]) leaves bytes out; undefined for the whole member */
export const partOf = (/** @type {any} */ nat, /** @type {{ name: string, blob: Blob }} */ x) => { const r = nat.ranges && nat.ranges[x.name]; return r && !(r.length === 1 && r[0][0] === 0 && r[0][1] >= x.blob.size) ? /** @type {number[][]} */ (r) : undefined; };
/** the bytes a copy of `x` writes */
const workOf = (/** @type {any} */ nat, /** @type {{ name: string, blob: Blob }} */ x) => { const r = partOf(nat, x); return r ? r.reduce((/** @type {number} */ a, /** @type {number[]} */ b) => a + b[1] - b[0], 0) : x.blob.size; };
// a member copied only in part carries the plan's tag in its name: another choice of samples never finds (and reuses) a copy whose other ranges are zeros
export const storeOf = (/** @type {any} */ nat, /** @type {{ name: string, blob?: Blob }} */ x) => PREFIX + nat.key + "~" + (nat.tag && x.blob && partOf(nat, /** @type {any} */ (x)) ? nat.tag + "~" : "") + x.name.replace(/[\\/]/g, "~");
export const LOCK = "mzlab-nat:";                          // Web Lock of a dataset, held (shared) by a tab while it copies the members and writes the stub
const locks = () => /** @type {any} */ (self.navigator) && navigator.locks;
/** the dataset key and the file name a member store stands for (`nat~<key>~<path>`: a key never holds «~») */
export const storeParts = (/** @type {string} */ s) => { const [key, ...path] = s.slice(PREFIX.length).replace(/\.part$/, "").split("~"); return { key, name: path[path.length - 1] || "" }; };
/** the fingerprints of a member read in place, from the hash workers reading the user's File: the SHA-1 is awaited (the reader of a .raw opens the file with it), SHA-256 and probe
 *  go on beside the build (`hashing`, as after a copy), so the builder does not read the whole member once more to take them; without a hash worker the builder takes them as before */
async function inPlace(/** @type {any} */ impronte, /** @type {Map<string, string[]>} */ taken, /** @type {Map<string, Promise<string[] | null>>} */ hashing, /** @type {string} */ store, /** @type {Blob} */ blob, /** @type {(n: number) => void} */ bump) {
  const r = !taken.has(store) && !hashing.has(store) && impronte?.file ? impronte.file(blob, bump) : null;
  if (!r) { bump(blob.size); return; }
  const sha1 = await r.sha1.catch(() => null);
  if (!sha1) return;
  taken.set(store, ["", sha1, ""]);
  hashing.set(store, r.all.catch(() => null).then(o => { if (o) taken.set(store, o); hashing.delete(store); return o; }));
}
/** the bytes of the members of `nat` that are not in OPFS yet nor being written for another sample (a .wiff.scan shared by the samples of a .wiff counts for the first only); a store the prefetch holds complete (`ready`) is not looked up */
async function missing(/** @type {any} */ ARCH, /** @type {Map<string, Promise<void>>} */ writing, /** @type {any} */ nat, /** @type {((store: string, blob: Blob) => boolean) | undefined} */ ready = undefined) {
  let n = 0;
  for (const x of nat.members) {
    const store = storeOf(nat, x);
    if (ready && ready(store, x.blob)) continue;
    const have = await ARCH.get("files", store);
    if (!writing.has(store) && !(have && have.size === x.blob.size)) n += workOf(nat, x);
  }
  return n;
}
/** the fingerprints of a member already in OPFS, from a stub of another sample that recorded them for the same name, size and lastModified (after a restart of the worker or in a later session) */
async function known(/** @type {any} */ ARCH, /** @type {(n: string) => Promise<Stub | null>} */ stubOf, /** @type {string} */ store, /** @type {number} */ size, /** @type {number} */ mtime) {
  if (!mtime) return null;
  for (const e of await ARCH.list("files")) {
    if (!/\.mzml$/i.test(e.name)) continue;
    const st = await stubOf(e.name);
    const m = st && st.members.find(y => y.store === store && y.size === size && y.mtime === mtime && y.sha256 && y.sha1 && y.probe);
    if (m) return [/** @type {string} */ (m.sha256), /** @type {string} */ (m.sha1), /** @type {string} */ (m.probe)];
  }
  return null;
}
/** the fingerprints of the members of `st` (flat, as `prints`) when the hash of one still goes on after its copy (`hashing`): a promise of them (null if one fails), else undefined */
function pending(/** @type {Map<string, Promise<string[] | null>>} */ hashing, /** @type {Map<string, string[]>} */ taken, /** @type {Stub} */ st) {
  if (!st.members.some(m => !m.sha256 && (hashing.has(m.store) || taken.has(m.store)))) return undefined;      // also a hash that ended after the stub was written (`taken`): the builder would take the fingerprints of the copy, wrong for a member copied in part
  return Promise.all(st.members.map(m => m.sha256 ? [m.sha256, m.sha1, m.probe] : hashing.get(m.store) || taken.get(m.store) || null))
    .then(all => all.every(o => o && o.length === 3 && o.every(Boolean)) ? /** @type {string[]} */ (all.flat()) : null);
}

/** the job of the index builder (`indexJob`) when the hash of a member still goes on: with shared memory the builder starts now and waits for the fingerprints where
 *  it writes the source (`late`); without it they are awaited here and given to it */
async function lateJobDi(/** @type {Map<string, Promise<string[] | null>>} */ hashing, /** @type {Map<string, string[]>} */ taken, /** @type {{ st: Stub, files: Blob[] } | null} */ job, /** @type {boolean} */ isolated) {
  const p = job && pending(hashing, taken, job.st);
  if (!job || !p) return job;
  if (!isolated) { const o = await p; return o ? { ...job, st: { ...job.st, members: job.st.members.map((m, i) => ({ ...m, sha256: o[3 * i], sha1: o[3 * i + 1], probe: o[3 * i + 2] })) } } : job; }
  const late = new SharedArrayBuffer(LATE_BYTES);
  p.then(o => fillLate(late, o), () => fillLate(late, null));
  return { ...job, late };
}

/** while the builder works on `job`: the reader this worker needs for the entry of the file is opened and its header read as soon as the SHA-1 is there (a big `.raw`, about 0.7 s that the page waited for after the index).
 *  Asked once the builder reads the scans: it has its handle by then, and a browser that gives one handle a file (Firefox) sends these reads through the Blob, not the builder's.
 *  The others (a SCIEX pair, the folders, a `.lcd`) are opened while the index is written: before, a click on the first trace would wait for it.
 *  Returns null when it is not the time, else what ends it: `keep` (the index is there) only opens nothing more, without it the session goes too */
function openAheadDi(/** @type {ReturnType<typeof createEsterno>} */ ext, /** @type {Map<string, any>} */ hashing, /** @type {Map<string, string[]>} */ taken, /** @type {{ st: Stub, files: Blob[] } | null} */ job, /** @type {string} */ phase) {
  const st = job && job.st; if (st?.lean || phase !== "chrom" && !(phase === "scans" && st && /\.raw$/i.test(st.members[0].name) && st.members.length === 1)) return null;
  let close = () => {}, stop = false;
  if (job && st && st.members.reduce((a, m) => a + m.size, 0) >= BIG) (async () => {
    const names = st.members.map(m => m.name), sums = await Promise.all(st.members.map(async m => m.sha1 || taken.get(m.store)?.[1] || await hashing.get(m.store)?.sha1));
    if (stop || !sums.every(Boolean)) return;
    await ext.prepara(names, st.members.map((m, i) => ({ ...m, sha1: sums[i] })), st.mod);
    await viaHandles(st, job.files, rd => { if (!stop && !ext.has(toldKey(st))) close = ext.ahead(names, Float64Array.from(st.members, m => m.size), sums, rd, st.c); });      // read later than this, it goes on through the Blob
  })().catch(() => {});
  return (/** @type {boolean} */ keep = false) => { stop = true; if (!keep) close(); };
}

/** an index that ended with no room (`why`, the error): a Shimadzu `.lcd` is read once more without its profile scans, which are most of its points (lettore-esterno.js `leave`). True when it is worth another try */
const leanDi = (/** @type {any} */ ARCH, /** @type {(n: string) => Promise<any>} */ stubOf) => async (/** @type {string} */ name, /** @type {string} */ why) => {
  const st = await stubOf(name);
  if (!st || st.lean || !/\.lcd$/i.test(st.members[0].name)) return false;
  st.lean = why; await ARCH.put("files", name, new TextEncoder().encode(JSON.stringify(st)));
  return true;
};

/** the choice of the user for the lock mass correction of a maker's file (rust-functions.js), kept in its stub. False when `name` is not a sample of one */
const measuredDi = (/** @type {any} */ ARCH, /** @type {(n: string) => Promise<any>} */ stubOf) => async (/** @type {string} */ name, /** @type {boolean} */ off) => {
  const st = await stubOf(name); if (!st) return false;
  if (off) st.measured = true; else delete st.measured;
  await ARCH.put("files", name, new TextEncoder().encode(JSON.stringify(st)));
  return true;
};

/** @param {{ ARCH: any, readerFor: (b: Blob) => (o: number, n: number) => Uint8Array, fileOf: (n: string) => Promise<File>, jerr: (k: string) => never, native_samples: Function, sample_ranges: Function, native_to_mzml: Function, native_srm: Function, native_external: Function, parent_ms2_native?: Function, impronte?: { start: (size: number) => import("./impronta.js").Presa, free?: (size: number, source: Blob) => import("./impronta.js").Libera | null, file?: (file: Blob, onRead?: (n: number) => void) => { sha1: Promise<string | null>, all: Promise<string[] | null> } | null } }} h */
/** which of `names` are samples of the same files as `members` ([{ name, size, mtime }]: same names, sizes and lastModified, and in OPFS or read in place in this tab, `posto`): the same pair given again */
async function sameDi(/** @type {(n: string) => Promise<Stub | null>} */ stubOf, /** @type {any} */ ARCH, /** @type {{ name: string, size: number, mtime: number }[]} */ members, /** @type {string[]} */ names, /** @type {Map<string, Blob>} */ posto) {
  const key = (/** @type {{ name: string, size: number, mtime?: number, gz?: { name: string, size: number, mtime: number } }[]} */ ms) => JSON.stringify(ms.map(x => x.gz || x).map(m => [m.name, m.size, m.mtime || 0]).sort());
  const want = key(members), out = [];
  for (const n of names) {
    const st = await stubOf(n).catch(() => null);
    if (st && st.members.every(m => m.mtime) && key(st.members) === want && (await Promise.all(st.members.map(async m => await ARCH.get("files", m.store) || posto.get(m.store)))).every((f, i) => f && f.size === st.members[i].size)) out.push(n);
  }
  return out;
}

/** the stores some stub of files/ points to, each stub read afresh (one that cannot be read throws: nothing is then taken for unused) */
async function usedStores(/** @type {any} */ ARCH, /** @type {(n: string) => Promise<Stub | null>} */ fresh) {
  const used = new Set();
  for (const e of await ARCH.list("files")) if (/\.mzml$/i.test(e.name)) { const st = await fresh(e.name); if (st) st.members.forEach(x => used.add(x.store)); }
  return used;
}
/** at boot: a copy of a member that is not whole (the computer stopped within seconds of the opening: nobody waits for the disk, `copy` of archivio.js; or the browser's storage was damaged): its sample
 *  goes with its index, so the copy is one more that was not finished. The sizes come with the one listing of the folder. Returns dataset key -> the file or folder the user opened, to name it */
async function shortDi(/** @type {any} */ ARCH, /** @type {(n: string) => Promise<Stub | null>} */ fresh) {
  const all = await ARCH.list("files"), sizes = new Map(all.map((/** @type {{ name: string, size: number }} */ e) => [e.name, e.size]));
  const cut = /** @type {Map<string, string>} */ (new Map());
  for (const e of all) {
    const st = /\.mzml$/i.test(e.name) ? await fresh(e.name) : null;
    if (!st?.members.some(x => sizes.has(x.store) && sizes.get(x.store) !== x.size)) continue;      // a member read in place has no copy
    st.members.forEach(x => cut.set(storeParts(x.store).key, sourceOf(st)));
    await ARCH.remove("idx", e.name + ".mzidx"); await ARCH.remove("files", e.name);
  }
  return cut;
}
/** at boot: the members no stub points to are what a closed tab left of a copy it never finished; they go, unless another tab still holds the
 *  lock of their dataset (it is copying them now). Checked again under the lock: a stub written in the meantime keeps its members. Returns the names of the files to load again. */
async function orphansDi(/** @type {any} */ ARCH, /** @type {(n: string) => Promise<Stub | null>} */ fresh) {
  const L = locks();
  if (!L) return [];                                      // without Web Locks another tab's copy cannot be told apart: nothing is removed
  const cut = await shortDi(ARCH, fresh);
  const by = new Map(), used = await usedStores(ARCH, fresh), bare = (/** @type {string} */ n) => n.replace(/\.part$/, "");
  for (const e of await ARCH.list("files")) if (e.name.startsWith(PREFIX) && !used.has(bare(e.name))) { const k = storeParts(e.name).key; by.set(k, [...(by.get(k) || []), e.name]); }
  /** @type {string[]} */ const out = [];
  for (const [k, names] of by) await L.request(LOCK + k, { ifAvailable: true }, async (/** @type {any} */ l) => {
    if (!l) return;
    const now = await usedStores(ARCH, fresh), gone = names.filter((/** @type {string} */ n) => !now.has(bare(n)));
    for (const n of gone) await ARCH.remove("files", n);
    const shown = [...new Set(gone.map((/** @type {string} */ n) => storeParts(n).name))];
    if (shown.length) out.push(cut.get(k) || shown.find(n => !/\.scan$/i.test(n)) || shown[0]);
  });
  return out;
}

/** the members that no stub points to any more go (`pre`: the prefetch, whose copies stay). As in `orphansDi` the stubs are read again under the lock of the dataset: a stub that another tab wrote
 *  just before the lock was given keeps its members. A builder stopped by «Cancel» holds its members for a moment more: they are tried again for about 5 s. A dataset being copied (its lock is
 *  held) is left alone: the same file given again uses these copies */
async function sweepDi(/** @type {any} */ ARCH, /** @type {(n: string) => Promise<Stub | null>} */ stubOf, /** @type {(n: string) => Promise<Stub | null>} */ fresh, /** @type {{ holds: Map<string, string>, unready: (store: string | null) => void }} */ pre) {
  const L = locks(), used = await usedStores(ARCH, stubOf);      // the candidates only, from the stubs already read
  let left = (await ARCH.list("files")).map((/** @type {any} */ e) => e.name).filter((/** @type {string} */ n) => n.startsWith(PREFIX) && !used.has(n));
  for (let i = 0; left.length && i < 10; i++) {
    if (i) await new Promise(r => setTimeout(r, 50 << Math.min(i, 4)));
    /** @type {string[]} */ const busy = [];
    for (const k of new Set(left.map((/** @type {string} */ n) => storeParts(n).key))) {
      const drop = async (/** @type {any} */ l) => {
        if (l === null) return;
        const names = left.filter((/** @type {string} */ n) => storeParts(n).key === k), now = await usedStores(ARCH, fresh).catch(() => null);
        if (!now) { busy.push(...names); return; }        // a stub went away while it was read: nothing is taken for unused, tried again
        for (const n of names) if (!now.has(n) && !pre.holds.has(n)) { pre.unready(n); if (!(await ARCH.remove("files", n)) && await ARCH.get("files", n)) busy.push(n); }
      };
      await (L ? L.request(LOCK + k, { ifAvailable: true }, drop) : drop(undefined));
    }
    left = busy;
  }
}

/** runs fn while holding the dataset's shared Web Lock (directly where the browser has none) */
export const held = (/** @type {string} */ key, /** @type {() => Promise<any>} */ fn) => { const L = locks(); return L ? L.request(LOCK + key, { mode: "shared" }, fn) : fn(); };

/** The writer of «Download .mzML» for a stub: a .wiff sample is written by the `sciex` module with the options of `mzlab-cli file convert`, a Thermo `.raw` by `thermo` when the UV spectra or the detector delay are asked for (the engine writes neither), any other run by the module of its family when the UV spectra are asked for (no delay there); the engine alone
 * leaves out what `estesi` writes (SRM dwell and energy, the isolated m/z and window of a SWATH or MRM-HR scan, TIC and BPC of a Full Scan); the other samples by the engine. Rejects with `err.file.moduleLoad`. */
async function writerOf(/** @type {Stub} */ st, /** @type {Function} */ native_to_mzml, delay = "", dad = false, /** @type {{ taken: Map<string, string[]>, hashing: Map<string, Promise<string[] | null>> } | undefined} */ from = undefined) {      // delay, dad: `--dad-delay` and `conv.dad` of «Download .mzML», which the engine's writer does not have (the page notes a delay not applied)
  const wiff = st.members.some(x => /\.wiff$/i.test(x.name)), raw = st.members.length === 1 && /\.raw$/i.test(st.members[0].name) && (dad || !!delay);
  const uv = dad && !wiff && !raw ? famigliaEsterna(st.members.map(x => x.name)) : "";
  if (!wiff && !raw && !uv)
    return (/** @type {any[]} */ ...a) => native_to_mzml(a[0], a[1], a[2], a[3], st.centroid, a[4], a[5], a[6]);
  const fam = wiff ? "sciex" : raw ? "thermo" : uv, w = await loadModulo(fam).catch(e => { throw JSON.stringify({ error_key: "err.file.moduleLoad", params: { family: fam, detail: String(e && e.message || e) } }); });
  const write = trapGuard(fam, w.to_mzml_with), sha1 = await Promise.all(st.members.map(async x => x.sha1 || from?.taken.get(x.store)?.[1] || (await from?.hashing.get(x.store))?.[1] || ""));     // a trapped module is not used for the next sample; sha1: of the user's Files (a copy in part has zeros)
  return (/** @type {any[]} */ ...a) => write(a[0], a[1], a[2], a[3], dad, a[4], uv ? "" : delay, a[5], a[6], !!st.centroid && !uv, sha1);
}

/** @typedef {(m: { blob: Blob, name: string, id: any }, dest: string, tell: (frac: number) => void) => Promise<File>} Gunzip `gunzipTo` of rust-carica.js */
const isGz = (/** @type {any} */ nat) => nat.members.some((/** @type {any} */ x) => x.gz);
/** the upload `m` of a .mzXML.gz with its member inflated into its store: from here on it is the plain mzXML, already copied; the .gz stays in the stub (the same file given again, the name to show) */
async function inflated(/** @type {any} */ m, /** @type {(frac: number) => void} */ tell, /** @type {Gunzip | undefined} */ gunzipTo) {
  if (!gunzipTo) throw JSON.stringify({ error_key: "err.file.gzStream", params: {} });
  const [x] = m.nat.members, blob = await gunzipTo({ blob: x.blob, name: m.name, id: m.id }, storeOf(m.nat, x), tell);
  return { ...m, nat: { ...m.nat, members: [{ name: x.name, blob, gz: { name: x.blob.name, size: x.blob.size, mtime: x.blob.lastModified || 0 } }] } };
}

const quotaErr = (/** @type {any} */ e) => /quota/i.test(typeof e === "string" ? e : String(e && (e.name || e.message)));
/** at boot: a sample read in place (stub `sul`) whose members were the Files of a closed tab: the stub and the members it alone kept go; returns their names */
async function lostDi(/** @type {any} */ ARCH, /** @type {(n: string) => Promise<Stub | null>} */ fresh) {
  /** @type {string[]} */ const out = [], drop = new Set();
  for (const e of await ARCH.list("files")) {
    const st = /\.mzml$/i.test(e.name) ? await fresh(e.name) : null;
    if (!st || !st.sul || (await Promise.all(st.members.map(x => ARCH.get("files", x.store)))).every(Boolean)) continue;
    await ARCH.remove("files", e.name); out.push(e.name); st.members.forEach(x => drop.add(x.store));
  }
  if (out.length) { const used = await usedStores(ARCH, fresh); for (const n of drop) if (!used.has(n)) await ARCH.remove("files", n); }      // not named again as an interrupted copy
  return out;
}
export function createNativo({ ARCH, readerFor, fileOf, jerr, native_samples, sample_ranges, native_to_mzml, native_srm, native_external, parent_ms2_native, impronte, pool, post, slots, idxConf = () => ({ cap: 0, budget: /** @type {number | undefined} */ (undefined), isolated: false }) }) {
  const ext = createEsterno(native_external), early = createTicNativo(pool, post);   // a .raw is read through `thermo` (lettore-esterno.js); its TIC is read while it is copied (tic-nativo.js)
  const stubs = new Map();                                // mzML name -> Stub (read from the file once)
  const writing = new Map();                              // store name -> Promise: the samples of a .wiff share their members, written once
  const taken = new Map(), hashing = new Map();          // store name -> [sha256, sha1, probe] taken while it was copied here (the other samples find it again); -> Promise of them while the hash goes on after the copy
  const posto = new Map(), stubOf = async (/** @type {string} */ name) => stubs.get(name) || stubs.set(name, await readStub(await fileOf(name))).get(name);      // posto: store name -> the user's File of a member read in place, gone with the tab
  const pre = createPrefetch({ ARCH, jerr, held, copy: copyMember, deps: { ARCH, impronte, writing, taken, hashing, known: (/** @type {string} */ st, /** @type {number} */ size, /** @type {number} */ mtime) => known(ARCH, stubOf, st, size, mtime) }, storeOf, partOf, workOf, missing: (/** @type {any} */ nat) => missing(ARCH, writing, nat), ensureRoom, release, stubOf, ahead: createIndexAhead({ ARCH, pool, conf: idxConf, taken, lateJob: (job, isolated) => lateJobDi(hashing, taken, job, isolated), storeOf, prefix: PREFIX, magic: MAGIC, slots }) });      // the samples ticked in the «Choose samples» dialog are copied ahead (rust-prefetch.js), into the stores `putHeld` finds
  const isReady = (/** @type {string} */ store, /** @type {Blob} */ blob) => !writing.has(store) && pre.ready(store, blob), counts = { checked: 0, ready: 0 };      // a member the dialog's prefetch copied, same size and date, not removed since: Open neither looks it up again nor scans the stubs for its fingerprints (`counts`: test hook natstats)
  /** the Files of the members of a stub (read from OPFS) */
  async function memberFiles(/** @type {Stub} */ st) {
    const out = [];
    for (const m of st.members) { const f = await ARCH.get("files", m.store) || posto.get(m.store); if (!f) jerr("err.session.fileNotFound"); out.push(f); }
    return out;
  }
  /** attaches slot `slot` (whose .mzidx is open) to its reader when `name` is a native sample; true when it is */
  async function attach(/** @type {any} */ engine, /** @type {string} */ name, /** @type {number} */ slot) { const st = await stubOf(name); if (!st) return false; await attachStub(engine, st, slot); return true; }
  /** the same for a stub not written yet (the index opened ahead, rust-ahead-slots.js) */
  async function attachStub(/** @type {any} */ engine, /** @type {Stub} */ st, /** @type {number} */ slot) {
    const files = await memberFiles(st);      // the engine keeps ONE open reader per dataset key: samples copied apart (other byte ranges, other stores) need a key of their own, so it names the stores too
    await ext.prepara(st.members.map(m => m.name), st.members, st.mod);
    await Promise.all(st.members.filter(m => !posto.has(m.store)).map(m => ARCH.lease("files", m.store)));      // the reads after the index go through the read leases of the copies (parked between requests, woken by `stores`); a member read in place has none: its File answers
    engine.native_attach(slot, st.ds + (st.measured ? "|measured|" : "|") + st.members.map(m => m.store).join(","), st.members.map(m => m.name), Float64Array.from(files.map(f => f.size)), Object.assign(reader(files, undefined, files.map((f, i) => leaseSource(ARCH, "files", st.members[i].store, f))), { told: toldKey(st), lean: st.lean, measured: st.measured }), st.c, st.centroid);
  }

  /** the members of an upload copied to OPFS (once per store name), then the stub, under the dataset lock (`put`: another tab's boot leaves them alone); `tell(frac)` 0..1 of the copy */
  async function putHeld(/** @type {any} */ m, /** @type {(f: number) => void} */ tell) {
    const nat = m.nat, total = nat.members.reduce((/** @type {number} */ a, /** @type {any} */ x) => a + x.blob.size, 0), work = nat.members.reduce((/** @type {number} */ a, /** @type {any} */ x) => a + workOf(nat, x), 0);
    const can = nat.members.every((/** @type {any} */ x) => x.blob instanceof File), quota = (/** @type {any} */ e) => { if (!(can && quotaErr(e))) throw e; }; let sul = false; try { if (!isGz(nat)) await ensureRoom(await missing(ARCH, writing, nat, isReady), m.name); } catch (e) { quota(e); sul = true; }      // room for the members still to write (and their index), held for this sample until lr_index ends; with none (refused before, or by the browser halfway) the members left, if all are the user's Files, are read in place (`posto`)
    let done = 0, last = 0;
    const bump = (/** @type {number} */ n) => { done += n; const t = performance.now(); if (t - last > TICK || done >= work) { last = t; tell(work ? Math.min(1, done / work) : 1); } };
    /** @type {StubMember[]} */ const members = [];
    for (const x of nat.members) {
      const store = storeOf(nat, x);
      const member = /** @type {StubMember} */ ({ name: x.name, store, size: x.blob.size, mtime: /** @type {any} */ (x.blob).lastModified || 0 });
      if (x.gz) member.gz = x.gz;
      members.push(member);
      if (!sul) try { await copyMember({ ARCH, impronte, writing, taken, hashing, known: (store, size, mtime) => known(ARCH, stubOf, store, size, mtime), ready: isReady, counts }, x.blob, store, bump, partOf(nat, x)); } catch (e) { quota(e); sul = true; } if (sul && !(await ARCH.get("files", store))) { posto.set(store, x.blob); await inPlace(impronte, taken, hashing, store, x.blob, bump); }
      const o = taken.get(store);
      if (o) [member.sha256, member.sha1, member.probe] = o;
    }
    /** @type {Stub} */
    const st = /** @type {Stub} */ ({ mzlab: MAGIC, ds: nat.key, c: nat.c, id: nat.id, centroid: !!nat.centroid, members, size: total, dim: nat.size != null ? nat.size : null }); if (nat.mod) st.mod = nat.mod; if (sul) { await ensureRoom(total * (ROOM - 1) / ROOM, m.name); st.sul = true; if (post) post({ op: "notice", key: "load.sulPosto", params: { name: m.name } }); }      // the room of its index alone      // size = the sum of the members (what the index records); dim = the size of this sample to show
    stubs.delete(m.name);
    return ARCH.put("files", m.name, new TextEncoder().encode(JSON.stringify(st))).then(f => { pre.landed(members); return f; });      // a stub points to its members now: the sweep keeps them (pre)
  }

  /** the fingerprints that ended after the stub of `name` was written go into it: a later session opens the reader with the SHA-1 and reads no member to take it. The new File of the stub, or null */
  async function settle(/** @type {string} */ name, /** @type {any} */ told = null) {
    const st = await stubOf(name); let n = 0; if (st) ext.told.give(toldKey(st), st.c, told);
    for (const m of st ? st.members : []) { const o = !m.sha256 && taken.get(m.store); if (o && o.every(Boolean)) { [m.sha256, m.sha1, m.probe] = o; n++; } }
    return n ? /** @type {Promise<File>} */ (ARCH.put("files", name, new TextEncoder().encode(JSON.stringify(st)))) : null;
  }

  /** the message of the index builder for a native sample (idx-worker.js); progress comes back as { frac, phase } */
  async function indexJob(/** @type {string} */ name) {
    const st = await stubOf(name);
    if (!st) return null;
    const files = await memberFiles(st);
    st.members.forEach((m, i) => { if (!m.sha1) whole(impronte, taken, hashing, m.store, files[i]); });      // a stub left by a tab closed before `settle`
    return { st, files };
  }

  /** «Scarica .mzML»: the mzML of a sample written to a file of OPFS (`dest` in conv/) */
  async function toMzml(/** @type {any} */ m, /** @type {(p: any) => void} */ post) {
    const own = await stubOf(m.name);
    if (!own) jerr("err.session.fileNotFound");
    const st = m.centroid ? { ...own, centroid: true } : own, files = await memberFiles(/** @type {Stub} */ (st));
    await ext.prepara(/** @type {Stub} */ (st).members.map(x => x.name), /** @type {Stub} */ (st).members, /** @type {Stub} */ (st).mod);
    const write = await writerOf(/** @type {Stub} */ (st), native_to_mzml, m.dad_delay || "", !!m.dad, { taken, hashing });
    const sink = await rawSink(m.dest, m.cap || 0);
    let written = 0, last = 0, scans = 0, scansTotal = null;
    const tick = (/** @type {boolean} */ force) => { const t = performance.now(); if (force || t - last > TICK) { last = t; post({ written, scans, scansTotal }); } };
    try {
      await viaHandles(/** @type {Stub} */ (st), files, rd => write(/** @type {Stub} */ (st).members.map(x => x.name), Float64Array.from(files.map(f => f.size)), rd, /** @type {Stub} */ (st).c, m.compression || "standard",
        (/** @type {Uint8Array} */ piece) => { sink.write(piece); written += piece.length; tick(false); },
        (/** @type {number} */ d, /** @type {number} */ t) => { scans = d; scansTotal = t; tick(d === 0 || d === t); }));
    } catch (e) { const q = await sink.error(); await sink.abort(); throw q || e; }
    return sink.finish();
  }

  const samples = (/** @type {{ name: string, blob: Blob }[]} */ members, /** @type {boolean | undefined} */ listing) => samplesDi(native_samples, ext, members, listing), plan = (/** @type {{ name: string, blob: Blob }[]} */ members, /** @type {string} */ text) => planDi(sample_ranges, ext, members, text);
  const log = registroDi(stubOf, memberFiles, ext, jerr);
  return { stubOf, settle, lean: leanDi(ARCH, stubOf), measured: measuredDi(ARCH, stubOf), attach, attachStub, framesOf: log.framesOf, stores: (/** @type {string[]} */ names) => names.flatMap(n => (stubs.get(n)?.members || []).map(m => m.store)), pre: pre.op, adopt: async (/** @type {string} */ name) => { const st = await stubOf(name); return st ? pre.ahead.adopt(name, st) : null; }, ahead: pre.ahead.stats, put: (/** @type {any} */ given, /** @type {(f: number) => void} */ tell, /** @type {Gunzip | undefined} */ gunzipTo = undefined) => { let m = given; if (!isGz(m.nat)) early.start(m); return held(m.nat.key, async () => { if (isGz(m.nat)) early.start(m = await inflated(m, tell, gunzipTo)); return putHeld(m, f => { early.tell(m.name, m.id, { frac: f, phase: "read" }); tell(f); }); }).catch((/** @type {unknown} */ e) => { pre.landed(m.nat.members.map((/** @type {any} */ x) => ({ store: storeOf(m.nat, x) }))); throw e; }); }, early, counts, ready: (/** @type {any} */ nat) => nat.members.every((/** @type {any} */ x) => isReady(storeOf(nat, x), x.blob)), same: (/** @type {{ name: string, size: number, mtime: number }[]} */ ms, /** @type {string[]} */ ns) => sameDi(stubOf, ARCH, ms, ns, posto), indexJob, openAhead: (/** @type {{ st: Stub, files: Blob[] } | null} */ job, /** @type {string} */ phase) => openAheadDi(ext, hashing, taken, job, phase), lateJob: (/** @type {{ st: Stub, files: Blob[] } | null} */ job, /** @type {boolean} */ isolated) => lateJobDi(hashing, taken, job, isolated), toMzml, samples, plan, parentMs2: (/** @type {any} */ m) => parentMs2Di(parent_ms2_native || (() => jerr("err.parent.ms2")), ext, m), sweep: () => sweepDi(ARCH, stubOf, async (/** @type {string} */ n) => readStub(await fileOf(n)), pre), orphans: () => { pre.unready(null); return orphansDi(ARCH, (/** @type {string} */ n) => { stubs.delete(n); return stubOf(n); }); }, lost: () => { pre.unready(null); return lostDi(ARCH, (/** @type {string} */ n) => { stubs.delete(n); return stubOf(n); }); }, srm: async (/** @type {string} */ name) => srmDi(await stubOf(name) || jerr("err.session.fileNotFound"), memberFiles, native_srm, ext), forget: (/** @type {string} */ n) => { const st = stubs.get(n); if (st) ext.told.give(toldKey(st), st.c, null); log.forget(n); stubs.delete(n); early.drop(n); }, forgetAll: () => { pre.unready(null); stubs.clear(); posto.clear(); ext.told.clear(); log.forgetAll(); }, registro: log.registro };
}
