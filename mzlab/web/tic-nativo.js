// @ts-strict
// The provisional TIC of a Thermo .raw while it loads (rust-nativo.js): a side worker of the index pool (idx-worker.js, op "warm") opens the dropped files on the `thermo`
// module and reads the MS1 rt/tic of the scan index (else `native_early_tic` of the engine) while the engine's worker copies the members to OPFS. The TIC reaches the page as
// `early_tic` of the progress of the rpc that loads the sample at that moment (the copy, then the index), as the scan table of an mzML does (idx-aiuti.js earlyTicInputs).
// An mzML gives its TIC with its scan table (idx-worker.js scanTable); the table is kept here (`table`) and, at the first scan asked, a worker beside its builder reads from it (op "table").

import { createXicNativo } from "./xic-nativo.js";

const WARM = "warm\0";      // the name of the pool job that keeps the `.raw` of a sample open, beside the jobs named after the sample

/** @typedef {{ k?: number, rt?: number, parent?: number }} Ask */
/** the questions to a worker that keeps a file open (idx-worker.js serve): `ask` waits for its answer, `end` answers none to the ones still waiting and to the later ones */
function line() {
  const ch = new MessageChannel(), wait = new Map(); let n = 0, live = true;
  ch.port1.onmessage = ev => { const r = wait.get(ev.data.id); wait.delete(ev.data.id); if (r) r(ev.data.buf || null); };
  return {
    port: ch.port2,
    ask: (/** @type {Ask} */ q) => live ? new Promise((/** @type {(b: ArrayBuffer | null) => void} */ r) => { const id = ++n; wait.set(id, r); ch.port1.postMessage({ id, k: q.k, rt: q.rt, parent: q.parent }); }) : Promise.resolve(null),
    end() { live = false; for (const r of wait.values()) r(null); wait.clear(); ch.port1.close(); },
  };
}

/** @param {() => { build: (job: any) => Promise<any>, cancel: (name: string) => void }} pool @param {(m: any) => void} post */
export function createTicNativo(pool, post) {
  const xic = createXicNativo(pool);      // an XIC asked while the sample loads is read from the same dropped files (xic-nativo.js)
  /** @type {Map<string, { id: number, p: any, tic: any, nat: any, done?: Promise<void>, apex?: { rt: number, buf: ArrayBuffer }, ask?: (q: Ask) => Promise<ArrayBuffer | null> }>} the samples being loaded: the rpc now loading each, its last progress, the TIC once read, the scan at its apex read with it, the worker that keeps its file open */
  const by = new Map();
  return {
    /** starts the read for the lr_put `m` of a sample of a .raw (nothing for the other makers: their open reads more than the scan index) */
    start(/** @type {any} */ m) {
      const nat = m.nat; xic.start(m);
      if (!nat || !nat.members.some((/** @type {{ name: string }} */ x) => /\.raw$/i.test(x.name))) return;
      const e = { id: m.id, p: { frac: 0, phase: "read" }, tic: null, nat };
      by.set(m.name, e);
      const show = (/** @type {any} */ t) => {
        if (by.get(m.name) !== e || e.tic || !t || t.rt.length < 2) return;      // loaded again, cancelled, shown already, or not read: the real TIC comes with the index
        e.tic = t;
        post({ ...e.p, op: "progress", id: e.id, early_tic: e.tic });
      };
      // One worker of the pool reads the head once and keeps the `.raw` open (idx-worker.js op "warm"; it leaves its place once the apex is read): the TIC comes first (a progress), then
      // the scan at its apex (a progress, or the end of the job when the file cannot be kept open, as the `early` job), then each click on the
      // provisional TIC reads its scan alone, without a new worker, module or head (`ask`). It ends when the sample is loaded or dropped (drop).
      const l = line(); let seen = /** @type {(v?: void) => void} */ (() => {});
      const end = () => { l.end(); seen(); };
      e.ask = l.ask;
      // the page asks first the scan at the time of the TIC's first highest point (tic-provvisorio.js apex): kept, it answers at once
      const apex = (/** @type {any} */ tic, /** @type {ArrayBuffer | null} */ scan) => { if (scan && tic && by.get(m.name) === e) { let b = 0; for (let i = 1; i < tic.tic.length; i++) if (tic.tic[i] > tic.tic[b]) b = i; e.apex = { rt: tic.rt[b], buf: scan }; } seen(); };
      e.done = new Promise(r => { seen = r; });
      const msg = { op: "warm", port: l.port, names: nat.members.map((/** @type {{ name: string }} */ x) => x.name), files: nat.members.map((/** @type {{ blob: Blob }} */ x) => x.blob), c: nat.c, centroid: !!nat.centroid };
      pool().build({ name: WARM + m.name, msg, transfer: [l.port], onProgress: (/** @type {any} */ p) => { show(p.tic); if ("apex" in p) apex(e.tic, p.apex); } }).then(r => {
        if (r.ok && r.stats) { const { scan, ...tic } = r.stats; show(tic); apex(tic, scan); }
      }).catch(() => {}).finally(end);                                                     // a failed read shows nothing early: the real TIC comes with the index
    },
    /** the scan table `rows` of the mzML `blob` that the pool indexes now: the scans under its TIC are read with it; the worker starts at the first one asked */
    table(/** @type {string} */ name, /** @type {Blob} */ blob, /** @type {ArrayBuffer} */ rows) {
      const e = { id: 0, p: {}, tic: null, nat: null, ask: (/** @type {Ask} */ q) => {
        const l = line(); e.ask = l.ask;
        pool().build({ name: WARM + name, msg: { op: "table", port: l.port, blob, rows }, transfer: [l.port, rows], side: true }).catch(() => {}).finally(l.end);
        return l.ask(q);
      } };
      by.set(name, e);
    },
    /** the progress `p` of the rpc `id` that loads `name` now: a TIC read later goes with it */
    tell(/** @type {string} */ name, /** @type {number} */ id, /** @type {any} */ p) { const e = by.get(name); if (e) { e.id = id; e.p = p; } },
    drop: (/** @type {string} */ name) => { const e = by.get(name); by.delete(name); xic.drop(name); if (e) pool().cancel(WARM + name); },
    xic: xic.ask,
    /** one scan of the sample being loaded, read from the dropped files before the index (`early_scan/1` bytes; null once the sample is loaded, or when it cannot be read) */
    async scan(/** @type {string} */ name, /** @type {Ask} */ q) {
      const e = by.get(name); if (!e) return null;
      // Never use the nearest-scan fallback for an unresolved parent, including on an older reader.
      if (q.parent != null) return e.ask ? e.ask(q) : null;
      if (q.k == null && e.done) { await e.done; if (e.apex && q.rt === e.apex.rt) return e.apex.buf.slice(0); }
      const got = e.ask ? await e.ask(q) : null; if (got || !e.nat) return got;      // the kept reader; a scan it leaves to the reader goes the long way below
      const r = await pool().build({ name, msg: { op: "earlyscan", names: e.nat.members.map((/** @type {{ name: string }} */ x) => x.name), files: e.nat.members.map((/** @type {{ blob: Blob }} */ x) => x.blob), c: e.nat.c, centroid: !!e.nat.centroid, k: q.k, rt: q.rt } }).catch(() => null);
      return r && r.ok && r.stats && r.stats.buf || null;
    },
    /** the worker's answer to the page's `natscan` (lr.js earlyScan): the bytes, or none */
    async answer(/** @type {any} */ m, /** @type {(msg: any, t: Transferable[]) => void} */ send) {
      const b = await this.scan(m.name, { k: m.k, rt: m.rt, parent: m.parent });
      send({ id: m.id, op: m.op, n: b ? b.byteLength : 0, info: null, buf: b, len: b ? b.byteLength : 0 }, b ? [b] : []);
    },
  };
}
