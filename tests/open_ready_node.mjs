// «Open selected» after the dialog's copy ahead (rust-prefetch.js `ready`, rust-nativo.js `putHeld`): a sample whose members the prefetch copied (and whose fingerprints it looked up) is opened
// with no copy re-check per member (no lookup of its stores, no scan of the other stubs), and its stub has the same bytes as one written by an opening without the prefetch.
// Also: a copy that fails half way, an opening in the copy phase, untick, X and a dialog reopened after X, two dialogs (two datasets) at once, the sweep: each leaves `ready` false where the
// store may have changed, so the opening checks it as before. argv[2] = mzlab/web. Fails on any difference, never skips.
import assert from "assert";
import { pathToFileURL } from "url";
const root = pathToFileURL(process.argv[2]).href;
globalThis.self = globalThis;
Object.defineProperty(globalThis, "navigator", { configurable: true, value: { storage: { estimate: async () => ({ quota: 0, usage: 0 }) }, locks: { request: (_n, _o, fn) => Promise.resolve().then(fn) } } });
const { createNativo, PREFIX, MAGIC, copyMember, held, storeOf, partOf } = await import(root + "/rust-nativo.js");
const { createPrefetch } = await import(root + "/rust-prefetch.js");
const { createCopyGate } = await import(root + "/rust-carica.js");

// ---- with the worker's own createNativo over a fake OPFS: the members are in OPFS already (another sample of the pair), so the prefetch finds them in place
function nativo() {
  const files = new Map(), seen = { gets: [], lists: 0 };
  const ARCH = {
    get: async (_k, n) => { seen.gets.push(n); return files.get(n) || null; },
    list: async () => { seen.lists++; return [...files.keys()].map(name => ({ name })); },
    put: async (_k, n, data) => { const f = new File([data], n); files.set(n, f); return f; },
    remove: async (_k, n) => { files.delete(n); return true; }, removeHeld: async (_k, n) => { files.delete(n); }, release: () => {},
  };
  const member = (name, size, mtime) => ({ name, blob: { size, lastModified: mtime, slice: () => { throw new Error("no copy expected"); } } });
  const nat = { key: "k", c: 1, id: 2, centroid: false, size: 30, members: [member("a.wiff", 10, 7), member("a.wiff.scan", 20, 8)] };
  for (const x of nat.members) files.set(PREFIX + "k~" + x.name, { size: x.blob.size });
  // an older sample of the same pair recorded the fingerprints of the .wiff (not of the .wiff.scan): the opening borrows them (`known`)
  files.set("old.mzML", new File([JSON.stringify({ mzlab: MAGIC, ds: "k", c: 0, id: 1, centroid: false, members: [{ name: "a.wiff", store: PREFIX + "k~a.wiff", size: 10, mtime: 7, sha256: "aa", sha1: "bb", probe: "cc" }], size: 10, dim: null })], "old.mzML"));
  files.set("plain.mzML", new File(["<mzML/>".repeat(10)], "plain.mzML"));
  const n = createNativo({ ARCH, readerFor: null, fileOf: async f => files.get(f) || null, jerr: k => { throw k; }, native_samples: null, native_to_mzml: null, native_srm: null, native_external: null, impronte: undefined });
  const copies = createCopyGate();
  const prefetch = () => n.pre({ op: "natprefetch", id: 1, key: "k", sid: 2, members: nat.members, ranges: {}, tag: "2" }, copies, () => "cancelled", () => {});
  const x = () => n.pre({ op: "natunprefetch", key: "k", sids: null, end: true }, copies, () => "cancelled", () => {});
  const open = async name => { seen.gets.length = 0; seen.lists = 0; const c0 = { ...n.counts }; await n.put({ name, nat }, () => {}); return { stub: await files.get(name).text(), gets: [...seen.gets], lists: seen.lists, checked: n.counts.checked - c0.checked, ready: n.counts.ready - c0.ready }; };
  return { n, nat, files, ARCH, prefetch, x, open };
}
const stores = [PREFIX + "k~a.wiff", PREFIX + "k~a.wiff.scan"];
let before;
{ // an opening without any prefetch: every member is checked, the stubs are scanned for the fingerprints
  const w = nativo();
  assert.strictEqual(w.n.ready(w.nat), false);
  before = await w.open("s.mzML");
  assert.strictEqual(before.checked, 2); assert.strictEqual(before.ready, 0);
  assert.ok(before.lists >= 1, "the stubs were scanned for the .wiff.scan"); assert.ok(stores.every(s => before.gets.includes(s)), before.gets);
  assert.deepStrictEqual(JSON.parse(before.stub).members.map(m => m.sha256 || null), ["aa", null]);
}
{ // after the background load: Open does no copy re-check per member (no lookup of the stores, no scan of the stubs) and writes the very same stub
  const w = nativo(); await w.prefetch();
  assert.strictEqual(w.n.ready(w.nat), true, "the worker's lr_put skips the copy gate");
  const got = await w.open("s.mzML");
  assert.strictEqual(got.checked, 0); assert.strictEqual(got.ready, 2);
  assert.strictEqual(got.lists, 0, "no scan of the stubs at Open"); assert.ok(!stores.some(s => got.gets.includes(s)), got.gets);
  assert.strictEqual(got.stub, before.stub, "same stub bytes");
  // the second sample of the pair (same members) is opened the same way after the first one's stub was written
  const two = await w.open("t.mzML"); assert.strictEqual(two.checked, 0); assert.strictEqual(two.lists, 0);
  // X after the opening: the stores a stub uses stay and stay ready; the sweep that removes them makes them not ready
  await w.x(); assert.strictEqual(w.n.ready(w.nat), true);
  for (const n of ["s.mzML", "t.mzML"]) { w.files.delete(n); w.n.forget(n); }
  await w.n.sweep(); assert.ok(!w.files.has(stores[1])); assert.strictEqual(w.n.ready(w.nat), false);
}
{ // X before Open, then the dialog reopened: after X the opening checks again; after the reload it skips again
  const w = nativo(); await w.prefetch(); await w.x();
  assert.strictEqual(w.n.ready(w.nat), false);
  const a = await w.open("s.mzML"); assert.strictEqual(a.checked, 2); assert.strictEqual(a.stub, before.stub);
  w.files.delete("s.mzML"); await w.prefetch(); assert.strictEqual(w.n.ready(w.nat), true);
  const b = await w.open("s.mzML"); assert.strictEqual(b.checked, 0); assert.strictEqual(b.stub, before.stub);
}
{ // the sweep after «Cancel»: a member the stopped builder still holds is tried again until it goes; one that a stub takes meanwhile, or whose dataset is being copied, stays
  const w = nativo(), [wiff, scan] = stores, rm = w.ARCH.remove; let refused = 0;
  w.ARCH.remove = async (k, n) => n === scan && refused < 2 ? (refused++, false) : rm(k, n);
  await w.n.sweep(); assert.strictEqual(refused, 2); assert.ok(!w.files.has(scan) && w.files.has(wiff));
  w.files.set(scan, { size: 20 }); refused = 0;
  w.ARCH.remove = async (k, n) => { refused++; await w.open("s.mzML"); return false; };
  await w.n.sweep(); assert.strictEqual(refused, 1); assert.ok(w.files.has(scan), "the new stub keeps it");
  const v = nativo(), request = navigator.locks.request; navigator.locks.request = async (_n, _o, fn) => fn(null);
  await v.n.sweep(); assert.ok(v.files.has(wiff) && v.files.has(scan));
  // another tab writes its stub after the list of the unused members and before the lock is given: at the first try already, its members stay
  const o = nativo(), stub = name => new File([before.stub], name); navigator.locks.request = async (_n, _o, fn) => { o.files.set("other.mzML", stub("other.mzML")); return fn({}); };
  await o.n.sweep(); assert.ok(o.files.has(scan) && o.files.has(wiff), "the stub of the other tab keeps its members");
  // the same name written again by the other tab for these members: the stub this tab read before does not count
  const q = nativo(); q.files.set("s.mzML", new File(["<mzML/>".repeat(10)], "s.mzML")); await q.n.stubOf("s.mzML");
  navigator.locks.request = async (_n, _o, fn) => { q.files.set("s.mzML", stub("s.mzML")); return fn({}); };
  await q.n.sweep(); navigator.locks.request = request; assert.ok(q.files.has(scan), "the stub is read afresh");
}
{ // a new session (forgetAll) or the boot clean-up forgets what was ready
  const w = nativo(); await w.prefetch(); w.n.forgetAll(); assert.strictEqual(w.n.ready(w.nat), false);
}

// ---- the copies themselves (fake sparse copy, gates the test opens): the prefetch and the opening's copyMember with `ready`, as putHeld calls it
function world() {
  const files = new Map([["nat~k~a.wiff", { size: 10 }], ["nat~k2~a.wiff", { size: 10 }]]), gates = new Map(), writing = new Map(), taken = new Map(), fail = { store: "" };
  let lists = 0;
  const ARCH = { get: async (_k, n) => files.get(n) || null, remove: async (_k, n) => { files.delete(n); return true; }, removeHeld: async (_k, n) => { files.delete(n); }, list: async () => { lists++; return []; } };
  const gate = n => { if (!gates.has(n)) { let go; const p = new Promise(r => { go = r; }); gates.set(n, { p, go }); } return gates.get(n); };
  const sparse = async (_k, store, size, _r, chunk) => {
    files.set(store, { size });
    try { await chunk(0, 1); await gate(store).p; if (fail.store === store) throw new Error("QuotaExceededError"); await chunk(1, size); } catch (e) { files.delete(store); throw e; }
  };
  const known = async () => { lists++; return null; };
  const deps = { ARCH, writing, taken, known, sparse };
  const pf = createPrefetch({ ARCH, jerr: k => { throw new Error(k); }, held, copy: copyMember, deps, storeOf, partOf, workOf: (nat, x) => { const r = partOf(nat, x); return r ? r.reduce((a, b) => a + b[1] - b[0], 0) : x.blob.size; },
    missing: async () => 0, ensureRoom: async () => {}, release: () => {}, stubOf: async () => null, now: () => 0 });
  const copies = createCopyGate();
  const blob = size => ({ size, lastModified: 3, slice: (o, e) => ({ arrayBuffer: async () => new ArrayBuffer(e - o) }) });
  const m = (key, sid) => ({ op: "natprefetch", id: sid, key, sid, tag: String(sid), ranges: { "a.wiff.scan": [[0, 50]] }, members: [{ name: "a.wiff", blob: blob(10) }, { name: "a.wiff.scan", blob: blob(100) }] });
  const run = (key, sid) => pf.op(m(key, sid), copies, () => new Error("cancelled"), () => {}).then(() => "done", e => String(e.message));
  const counts = { checked: 0, ready: 0 };
  // the opening's pass over the members of sample `sid`, as putHeld makes it
  const open = async (key, sid) => { const nat = m(key, sid); for (const x of nat.members) await copyMember({ ...deps, ready: (s, b) => !writing.has(s) && pf.ready(s, b), counts }, x.blob, storeOf(nat, x), () => {}, partOf(nat, x)); };
  const ready = (key, sid) => { const nat = m(key, sid); return nat.members.every(x => !writing.has(storeOf(nat, x)) && pf.ready(storeOf(nat, x), x.blob)); };
  return { files, gate, fail, pf, run, open, ready, counts, lists: () => lists };
}
const tick = () => new Promise(r => setTimeout(r, 5));
{ // a finished copy is ready; the fingerprints were looked up during the prefetch, not at Open
  const w = world(); const r = w.run("k", 1); await tick(); w.gate("nat~k~1~a.wiff.scan").go(); assert.strictEqual(await r, "done");
  assert.ok(w.ready("k", 1)); const l = w.lists(); await w.open("k", 1);
  assert.deepStrictEqual(w.counts, { checked: 0, ready: 2 }); assert.strictEqual(w.lists(), l, "no lookup of the fingerprints at Open");
}
{ // a copy that fails half way (storage full): not ready, the store is gone, the opening checks (and would copy) as before
  const w = world(); w.fail.store = "nat~k~1~a.wiff.scan"; const r = w.run("k", 1); await tick(); w.gate("nat~k~1~a.wiff.scan").go();
  assert.notStrictEqual(await r, "done"); assert.ok(!w.ready("k", 1)); assert.ok(!w.files.has("nat~k~1~a.wiff.scan"));
}
{ // Open in the copy phase: not ready, the opening waits for the running copy (`writing`) and writes nothing again
  const w = world(); const r = w.run("k", 1); await tick();
  assert.ok(!w.ready("k", 1), "a copy still running is not ready");
  const o = w.open("k", 1); await tick(); w.gate("nat~k~1~a.wiff.scan").go(); await Promise.all([r, o]);
  assert.ok(w.counts.checked >= 1, w.counts); assert.ok(w.ready("k", 1), "ready once the copy ended");
}
{ // two dialogs (two datasets) at once; untick in one and X in the other leave the rest ready
  const w = world(); const rs = [w.run("k", 1), w.run("k", 2), w.run("k2", 1)]; await tick();
  for (const s of ["nat~k~1~a.wiff.scan", "nat~k~2~a.wiff.scan", "nat~k2~1~a.wiff.scan"]) { w.gate(s).go(); await tick(); }
  assert.deepStrictEqual(await Promise.all(rs), ["done", "done", "done"]); assert.ok(w.ready("k", 1) && w.ready("k", 2) && w.ready("k2", 1));
  await w.pf.unprefetch({ key: "k", sids: [2], end: false }); assert.ok(!w.ready("k", 2) && w.ready("k", 1) && w.ready("k2", 1));
  await w.pf.unprefetch({ key: "k2", sids: null, end: true }); assert.ok(!w.ready("k2", 1) && w.ready("k", 1));
}
console.log("ok");
