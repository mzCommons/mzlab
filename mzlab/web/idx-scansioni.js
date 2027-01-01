// @ts-check
// @ts-strict
// The scans of a Thermo `.raw`, a Waters folder or a timsTOF TDF run decoded ahead for the index build (rust-nativo.js buildNative). Each helper worker (idx-aiuto.js) opens the same copies on its own module and
// decodes every t-th run of RUN scans into a ring of shared memory; the session of the builder (lettore-esterno.js) gives the engine what is there instead of decoding it. The engine asks
// the same two questions (`scan_parts`, `row_extra`) and gets the same bytes. A scan that does not decode, does not fit or changes the losses of the file is left to the builder, which
// counts it as it always did (as the threads of the desktop app, crates/mzlab-core/src/mzidx_par/threads.rs). Without shared memory there are no helpers.

const RUN = 16, SLOTS = 3, SLOT = 8 << 20;
// a slot: for each scan [given, bytes of the head, points, 64-bit intensities, bytes of the extras], then the scans one after the other
const CELL = 5, HEAD = 4 * CELL * RUN;
// the control words: runs made, runs taken back, the builder stops, the helper cannot work
const MADE = 0, USED = 1, STOP = 2, LOST = 3;
// a helper that does not answer in this time is given up: the builder decodes everything from then on
const WAIT_MS = 20000;

/** @typedef {{ members: any[], mod?: string, files: Blob[], c: number, measured?: boolean }} What the dataset and its sample (`measured`: no lock mass correction, as the builder reads it) */
/** @typedef {{ ctrl: SharedArrayBuffer, data: SharedArrayBuffer }} Ring */

const up8 = (/** @type {number} */ n) => (n + 7) & ~7;
/** where the parts of a scan lie from `p` on @param {number} p @param {number} head @param {number} n @param {number} wide @param {number} extra */
const layout = (p, head, n, wide, extra) => { const mz = p + up8(head), it = mz + 8 * n, x = it + up8((wide ? 8 : 4) * n); return { p, mz, it, x, end: x + up8(extra) }; };

/** the decoders of the build `j` (rust-nativo.js), started: those of a `.raw` and of a Waters folder are the helpers of the index, those of a TDF run workers of their own
 * @param {Worker[]} helpers @param {{ st: { members: any[], mod?: string, c: number, measured?: boolean }, files: Blob[] }} j */
export async function forBuild(helpers, j) {
  const { members, mod, c, measured } = j.st, names = members.map(m => m.name), raw = j.files.length === 1 && /\.raw$/i.test(names[0]), tdf = names.some(n => /(^|[/\\])analysis\.tdf$/i.test(n));
  const shared = raw || (!tdf && (await import("./lettore-esterno.js")).famigliaEsterna(names) === "waters");      // the helpers of the index decode them
  if (!shared && !tdf) return null;
  // of a `.raw` or a folder two of the cores hash the members meanwhile, of a TDF run one is left free; never fewer than one decoder
  const n = Math.max(1, helpers.length - (shared ? 2 : 1));
  // the decoders of a TDF run are ended with the scans: their modules and tables are not held while the index is put together
  const decoders = shared ? helpers.slice(0, n) : await (await import("./idx-aiuti.js")).avvia(n, { op: "load" });
  return decoders.length ? ahead(decoders, { members, mod, files: j.files, c, measured }, !shared) : null;
}

/** the builder's side: what the helpers `workers` decode of `what`; those of their `own` are ended with the scans @param {Worker[]} workers @param {What} what @param {boolean} [own] */
export function ahead(workers, what, own = false) {
  const t = workers.length;
  /** @type {Ring[]} */ const rings = workers.map(() => ({ ctrl: new SharedArrayBuffer(16), data: new SharedArrayBuffer(SLOTS * SLOT) }));
  const ctrl = rings.map(r => new Int32Array(r.ctrl));
  workers.forEach((w, i) => w.postMessage({ op: "scans", ...what, ...rings[i], i, t }));
  let run = -1, stopped = false, given = 0, data = rings[0].data;
  let cells = /** @type {Int32Array<ArrayBufferLike>} */ (new Int32Array(0)), at = /** @type {number[]} */ ([]);
  /** the helpers end their run and are free for the rounds of the index */
  const stop = () => { if (stopped) return; stopped = true; for (const h of ctrl) { Atomics.store(h, STOP, 1); Atomics.add(h, USED, 1 << 20); Atomics.notify(h, USED); } if (own) { for (const w of workers) w.terminate(); rings.length = 0; data = new SharedArrayBuffer(0); cells = new Int32Array(0); } };
  /** true when run `r` is the one held: they come in order, and the one before goes back to its helper */
  const hold = (/** @type {number} */ r) => {
    if (r === run && !stopped) return true;
    if (stopped || r < run) return false;
    if (r > run + 1) { if (run >= 0) stop(); return false; }      // before the first run the builder may probe a later scan: the helpers still wait
    if (run >= 0) { const h = ctrl[run % t]; Atomics.add(h, USED, 1); Atomics.notify(h, USED); }
    run = r;
    const h = ctrl[r % t], k = Math.floor(r / t);
    for (let made; (made = Atomics.load(h, MADE)) <= k;) if (Atomics.load(h, LOST) || Atomics.wait(h, MADE, made, WAIT_MS) === "timed-out") break;
    if (Atomics.load(h, LOST) || Atomics.load(h, MADE) <= k) { stop(); return false; }
    data = rings[r % t].data;
    const o = (k % SLOTS) * SLOT;
    cells = new Int32Array(data, o, CELL * RUN); at = [];
    for (let j = 0, p = o + HEAD; j < RUN; j++) { at.push(p); const [ok, head, n, wide, extra] = cells.subarray(CELL * j, CELL * j + CELL); if (ok) p = layout(p, head, n, wide, extra).end; }
    return true;
  };
  const cell = (/** @type {number} */ c, /** @type {number} */ k) => {
    if (c !== what.c || !hold(Math.floor(k / RUN))) return null;
    const j = k % RUN, [ok, head, n, wide, extra] = cells.subarray(CELL * j, CELL * j + CELL);
    return ok ? { ...layout(at[j], head, n, wide, extra), head, n, wide, extra } : null;
  };
  return {
    /** the scan as `scan_parts` of the module gives it, or null (the module decodes it) */
    parts(/** @type {number} */ c, /** @type {number} */ k) {
      const q = cell(c, k); if (!q) return null;
      given++;
      return [new Uint8Array(data, q.p, q.head), new Float64Array(data, q.mz, q.n), q.wide ? new Float64Array(data, q.it, q.n) : new Float32Array(data, q.it, q.n)];
    },
    /** its `row_extra`, or null */
    extra(/** @type {number} */ c, /** @type {number} */ k) { const q = cell(c, k); return q && new Uint8Array(data, q.x, q.extra); },
    stop,
    /** the scans the helpers gave (tests) */
    given: () => given,
  };
}

/** the session of a helper on the dataset of `m`, with the number of its scans and the handles to close; null when it does not open here @param {What} m */
async function openHere(m) {
  const [{ createEsterno }, { openSource }, { reader }] = await Promise.all([import("./lettore-esterno.js"), import("./lettura-sync.js"), import("./rust-nativo.js")]);
  const names = m.members.map(x => x.name), ext = createEsterno(() => {}, true);
  await ext.prepara(names, m.members.map(x => ({ ...x, sha1: x.sha1 || "late" })), m.mod);
  const fonti = await Promise.all(m.files.map((f, i) => openSource("files", m.members[i].store, f)));
  const close = () => fonti.forEach(f => f.close());
  try {
    const s = ext.open(names, Float64Array.from(m.files.map(f => f.size)), Object.assign(reader(m.files, undefined, fonti), { measured: m.measured }), undefined, undefined);
    if (s && s.scan_parts && s.row_extra) return { s: /** @type {any} */ (s), n: /** @type {number} */ (JSON.parse(s.samples()).campioni[m.c].scans), close };
  } catch (_) { /* the builder says why */ }
  close(); return null;
}

/** the helper's side: decodes its runs until the last one, or until the builder stops @param {What & Ring & { i: number, t: number }} m */
export async function feed(m) {
  const ctrl = new Int32Array(m.ctrl), made = () => { Atomics.add(ctrl, MADE, 1); Atomics.notify(ctrl, MADE); };
  const here = await openHere(m).catch(() => null);
  if (!here) { Atomics.store(ctrl, LOST, 1); made(); return; }
  const { s, n, close } = here, lost = () => s.missing(m.c) + s.cause(m.c);
  /** one scan at `p`: what follows it, or null when it is left to the builder @param {number} k @param {number} p @param {number} end @param {Int32Array} cell */
  const one = (k, p, end, cell) => {
    const [head, mz, it] = s.scan_parts(m.c, k), x = s.row_extra(m.c, k), wide = it.BYTES_PER_ELEMENT === 8 ? 1 : 0, q = layout(p, head.length, mz.length, wide, x.length);
    if (it.length !== mz.length || q.end > end) return null;
    new Uint8Array(m.data, q.p, head.length).set(head); new Float64Array(m.data, q.mz, mz.length).set(mz);
    (wide ? new Float64Array(m.data, q.it, it.length) : new Float32Array(m.data, q.it, it.length)).set(it); new Uint8Array(m.data, q.x, x.length).set(x);
    cell.set([1, head.length, mz.length, wide, x.length]);
    return q.end;
  };
  try {
    let was = lost();
    for (let run = m.i, k = 0; run * RUN < n; run += m.t, k++) {
      for (let u; k - (u = Atomics.load(ctrl, USED)) >= SLOTS;) Atomics.wait(ctrl, USED, u);
      if (Atomics.load(ctrl, STOP)) break;
      const o = (k % SLOTS) * SLOT, cells = new Int32Array(m.data, o, CELL * RUN).fill(0);
      for (let j = 0, p = o + HEAD; j < RUN && run * RUN + j < n; j++) {
        try { p = one(run * RUN + j, p, o + SLOT, cells.subarray(CELL * j, CELL * j + CELL)) ?? p; } catch (_) { /* the builder decodes it and says why */ }
      }
      const now = lost(); if (now !== was) { was = now; cells.fill(0); }
      made();
    }
    s.close();
  } catch (_) { Atomics.store(ctrl, LOST, 1); made(); }      // the module trapped: the builder goes on alone
  close();
}
