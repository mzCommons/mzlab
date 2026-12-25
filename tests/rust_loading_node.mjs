// Node checks of the loading helpers of the Rust engine (rust-centroidi.js, rust-xicbin.js, rust-recycle.js, rust-read-ahead.js) and the packed queries of «Identify all» (libreria-tutti.js) against fake bridge handles; prints one JSON object. See tests/test_rust_loading.py.
globalThis.self = globalThis;
Object.defineProperty(globalThis, "navigator", { configurable: true, value: { storage: { estimate: async () => ({ quota: 1, usage: 0 }), getDirectory: async () => { throw new Error("no OPFS"); } } } });
const { makeConvertCentroids } = await import("../mzlab/web/rust-centroidi.js");
const { indexXicBin } = await import("../mzlab/web/rust-xicbin.js");
const { makeRecycler, FREED_MB } = await import("../mzlab/web/rust-recycle.js");
const { closeWindows, readAhead, readIndex } = await import("../mzlab/web/rust-read-ahead.js");
const out = {};
const outcome = p => p.then(v => ({ ok: true, v }), e => ({ ok: false, cancelled: !!e.cancelled, key: e.json && e.json.error, msg: e.message }));

// C-D (1): Cancel pressed while the quota check is awaited must not start the conversion
{
  const w = {}, calls = { rpc: 0, abort: 0 };
  const h = { current: () => w, base: n => n, abort: () => { calls.abort++; }, rpc: async () => { calls.rpc++; return { none: true }; } };
  const ac = new AbortController();
  const p = outcome(makeConvertCentroids(h)("a.mzML", 1, null, ac.signal));
  ac.abort();
  out.abortInWindow = { ...(await p), ...calls };
}
// C-D (2): the listener asks for the worker that is current when Cancel is pressed, not the one read at the start
{
  const w1 = {}, w2 = {}; let cur = w1; const aborted = [];
  let release;
  const h = { current: () => cur, base: n => n, abort: w => aborted.push(w === w1 ? "w1" : "w2"), rpc: () => new Promise(r => { release = r; }) };
  const ac = new AbortController();
  const p = outcome(makeConvertCentroids(h)("a.mzML", 1, null, ac.signal));
  await new Promise(r => setTimeout(r, 5));
  cur = w2; ac.abort(); release({ cancelled: true });
  out.abortStaleWorker = { ...(await p), aborted };
}
// C-D (3): a failure of the quota check that is not a JSON string (here a TypeError from the size) comes out as itself, not as a SyntaxError of JSON.parse
{
  const h = { current: () => ({}), base: n => n, abort() {}, rpc: async () => ({ none: true }) };
  out.quotaJson = await outcome(makeConvertCentroids(h)("a.mzML", 1e9, null));
  globalThis.MZLAB_DESKTOP = true; out.quotaApp = await outcome(makeConvertCentroids(h)("a.mzML", 1e9, null)); delete globalThis.MZLAB_DESKTOP;      // the app writes on the disk
  const plain = await makeConvertCentroids(h)("a.mzML", 1n, null).catch(e => e);
  out.plainError = { name: plain.name, json: plain.json || null };
}

// C-F + P8: tol, parallel RPCs, buffers always go back to the pool
const mkBridge = (replies, log) => {
  const slots = { 0: { opening: null, idx: {}, bad: false }, 1: { opening: null, idx: {}, bad: false }, 2: { opening: null, idx: {}, bad: false } };
  let i = 0, inFlight = 0, maxInFlight = 0;
  return {
    slots, stats: { rust: 0 },
    recycle: buf => log.recycled.push(buf),
    rpc: async msg => { log.rpc.push(msg.slot); inFlight++; maxInFlight = Math.max(maxInFlight, inFlight); log.maxInFlight = maxInFlight; await Promise.resolve(); inFlight--; return replies[msg.slot] || { error: "none" }; },
    handle: async () => null,
  };
};
const rep = n => ({ n, len: 2 * n, buf: new Float64Array(Array.from({ length: 2 * n }, (_, j) => j + n * 100)).buffer });
const url = q => new URL("http://x/api/xicbin?" + q);
{
  const log = { rpc: [], recycled: [] };
  const b = mkBridge({}, log);
  out.tolNaN = { res: await indexXicBin(b, url("k=0&mz=300&tol=abc"), 1, 0), rpc: log.rpc.length };
  const log2 = { rpc: [], recycled: [] }, r1 = rep(2), r2 = rep(3);
  const b2 = mkBridge({ 0: r1, 1: { dead: true }, 2: r2 }, log2);
  const res2 = await indexXicBin(b2, url("k=0,1,2&mz=300"), 1, 0);
  out.failureRecycles = { res: res2, recycled: log2.recycled.length, same: log2.recycled.every(x => x === r1.buf || x === r2.buf) };
  const log3 = { rpc: [], recycled: [] }, q1 = rep(2), q2 = rep(1);
  const b3 = mkBridge({ 0: q1, 1: q2, 2: rep(0) }, log3);
  const res3 = await indexXicBin(b3, url("k=2,0,1&mz=300"), 1, 0);
  const dv = new DataView(res3.buf), hl = dv.getUint32(0, true), head = JSON.parse(new TextDecoder().decode(new Uint8Array(res3.buf, 4, hl)));
  out.success = { order: head.traces.map(t => t.k), n: head.traces.map(t => t.n), recycled: log3.recycled.length, rust: b3.stats.rust, parallel: log3.maxInFlight };
}

// C-I: now() honours disabled() and clears the idle timer
{
  const timers = []; const realSet = globalThis.setTimeout, realClear = globalThis.clearTimeout;
  globalThis.setTimeout = fn => { const t = { fn, cleared: false }; timers.push(t); return t; };
  globalThis.clearTimeout = t => { if (t) t.cleared = true; };
  let recycled = 0, off = false;
  const r = makeRecycler({ pending: new Set(), worker: () => ({}), recycleNow: () => { recycled++; }, disabled: () => off, limitMb: () => 1 });
  r.seen(300 * 1048576);
  const armed = timers.length === 1;
  r.now();
  const cleared = timers[0].cleared;
  off = true; r.now();
  globalThis.setTimeout = realSet; globalThis.clearTimeout = realClear;
  out.recycler = { armed, cleared, recycled };
}
// the files are gone: what they filled is above FREED_MB though under the budget, so the idle engine is recycled; with most of them still open it is not
{
  const timers = []; const realSet = globalThis.setTimeout, realClear = globalThis.clearTimeout;
  globalThis.setTimeout = fn => { const t = { fn, cleared: false }; timers.push(t); return t; };
  globalThis.clearTimeout = t => { if (t) t.cleared = true; };
  let recycled = 0, files = 10; const live = () => timers.filter(t => !t.cleared).length;
  const r = makeRecycler({ pending: new Set(), worker: () => ({}), recycleNow: () => { recycled++; }, disabled: () => false, limitMb: () => 1024, files: () => files });
  r.seen(FREED_MB * 1048576 + 1); const open = live();
  files = 6; r.check(); const most = live();
  files = 5; r.check(); const half = live(); timers.find(t => !t.cleared).fn(); const afterHalf = recycled;
  r.seen(FREED_MB * 1048576 + 1); const again = live() - half;      // the five files left are now the full session: no loop of recycles
  files = 0; r.seen(FREED_MB * 1048576); const small = live() - half;
  globalThis.setTimeout = realSet; globalThis.clearTimeout = realClear;
  out.recyclerFreed = { open, most, half, afterHalf, again, small };
}
// readAhead: the bytes of every read are those of the plain reader (walk with gaps, steps back, jumps, large reads, the end of the file, reads outside it), with fewer reads
{
  const file = Uint8Array.from({ length: 5000 }, (_, i) => (i * 31 + (i >> 8)) & 255); let reads = 0, seed = 7;
  const plain = (o, n) => { reads++; return file.slice(o, o + n); }, rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
  const run = (/** @type {number[][]} */ asks) => { const r = readAhead(plain, file.length, 512); reads = 0; const same = asks.every(([o, n]) => { const a = r(o, n), b = file.slice(o, o + n); return a.length === b.length && a.every((v, i) => v === b[i]); }); return { same, reads }; };
  const mixed = []; let at = 0; for (let i = 0; i < 4000; i++) { const n = 1 + rnd(rnd(9) ? 90 : 700); at = rnd(12) ? at + rnd(40) : rnd(5200); if (at > 4990) at = rnd(300); mixed.push([at, n]); at += n; }
  out.ahead = { mixed: run(mixed).same, walk: run(Array.from({ length: 50 }, (_, i) => [i * 50, 50])), one: run([[100, 50]]), far: run([[0, 50], [2000, 50], [100, 50]]), large: run([[0, 300], [300, 300], [600, 300]]), end: run([[4900, 40], [4940, 40], [4980, 20], [4990, 60]]) };
}
// readIndex: columns read in turn, from a reader that answers one buffer it uses again; the windows go at the end of the request, so a file that changed is read again
{
  const SIZE = 1 << 20, file = Uint8Array.from({ length: SIZE }, (_, i) => (i * 31 + (i >> 8)) & 255), buf = new Uint8Array(SIZE); let reads = 0, seed = 5;
  const plain = (o, n) => { reads++; buf.set(file.subarray(o, o + n)); return buf.subarray(0, Math.max(0, Math.min(n, SIZE - o))); }, rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
  const r = readIndex(plain, SIZE), same = (o, n) => { const a = r(o, n), b = file.subarray(o, o + n); return a.length === b.length && a.every((v, i) => v === b[i]); };
  let ok = true; for (let i = 0; i < 300; i++) for (const col of [0, 300000, 600000]) ok = same(col + i * 900, 40) && ok;
  const columns = reads; reads = 0; closeWindows(); let far = true; for (let i = 0; i < 10; i++) far = same(i * 100000, 40) && far;
  const sparse = reads; let mixed = true; for (let i = 0; i < 3000; i++) mixed = same(rnd(4) * 250000 + i * 80, 1 + rnd(rnd(20) ? 400 : 200000)) && mixed;
  same(100, 40); same(200, 40); file[210] ^= 255; closeWindows(); const changed = same(200, 40);
  out.index = { ok, columns, far, sparse, mixed, changed };
}
// the MSn graph: the mzML goes through the window, the index through its own reader
{
  const { conAvanzamento } = await import("../mzlab/web/rust-msngrafo-nativo.js");
  const mzml = { size: 10000 }, idx = { size: 10000 }, reads = { mzml: 0, idx: 0 };
  const readerFor = b => (o, n) => { reads[b === mzml ? "mzml" : "idx"]++; return new Uint8Array(n).fill(o & 255); };
  const rd = conAvanzamento(readerFor, mzml, () => {}), of = [rd(mzml), rd(idx)];
  for (let i = 0; i < 100; i++) for (const r of of) r(i * 100, 100);
  out.graphReads = reads;
}
// «Identify all»: the message has the peaks of all queries in two arrays, and the pairs come back the same for an export
{
  globalThis.window = globalThis; globalThis.I18N = { t: k => k };
  await import("../mzlab/web/libreria-tutti.js");
  const L = globalThis.LIBALL, qs = [L.query({ key: 4, prec: 200.5 }, [50.1, 60.2], [3, 0]), L.query({ key: 5, prec: 300.5 }, [], []), L.query({ key: 6, prec: 400.5 }, [70.3], [9])], m = structuredClone(L.pack(qs));
  out.packed = { queries: m.queries, mz: [...m.mz], it: [...m.it], off: [...m.off], pairs: qs.map(q => q.peaks) };
  const { peaksAt } = await import("../mzlab/web/libreria-match.js"), arrays = p => { const k = p.filter(x => x[1] > 0 && x[0] > 0); return [Float64Array.from(k, x => x[0]), Float64Array.from(k, x => x[1])]; };
  const read = msg => qs.map((_, i) => peaksAt(msg, i, arrays).map(a => [...a]));
  out.packed.read = read(m); out.packed.same = JSON.stringify(read(m)) === JSON.stringify(read({ queries: qs.map(q => ({ peaks: q.peaks })) }));
}
console.log(JSON.stringify(out));
