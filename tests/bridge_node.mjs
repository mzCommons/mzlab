// Drives createBridge (mzlab/web/rust-bridge.js) with a scripted fake Worker: D1 (a stale open must not touch a respawned slot), M1 (a memory refusal
// reaches the notice with its numbers), M2 (an index refused for memory does not fall back to the whole mzML) and V8 (xic/mrm requests overlap).
import assert from "node:assert/strict";
import { fileURLToPath, pathToFileURL } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const workers = [];
class FakeWorker {
  constructor(url) { this.log = []; this.terminated = false; if (String(url).endsWith("rust-worker.js")) workers.push(this); }   // the memory probe starts workers of its own
  postMessage(m) { this.log.push(m); if (this.auto) this.auto(m, this); }
  terminate() { this.terminated = true; }
  reply(m) { this.onmessage({ data: m }); }
}
Object.assign(globalThis, { Worker: FakeWorker, window: globalThis, self: globalThis, MZLAB_DESKTOP: true, fetch: () => Promise.reject(new Error("no net")) });
const { createBridge } = await import(pathToFileURL(path.join(root, "mzlab/web/rust-bridge.js")).href);

const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async f => { for (let i = 0; i < 400 && !f(); i++) await sleep(5); assert.ok(f(), "timeout"); };
const sent = (w, op) => w.log.filter(m => m.op === op);
const blob = new Blob(["x"]);
function make() {
  workers.length = 0;
  const notes = [], withParams = [];
  const b = createBridge({ workerUrl: new URL("file:///x/rust-worker.js"), notify: (k, p) => { notes.push(k); withParams.push([k, p]); } });
  b.start();
  return { b, notes, withParams };
}
const session = (b, n) => { b.noteUpload("a.mzML", blob); b.noteExplore({ samples: Array.from({ length: n }, () => ({ file: "a.mzML" })) }); };

const out = {};

// D1a: the worker dies while idxopen is pending; the stale answer must not open the mzML nor mark the slot bad
{
  const { b } = make();
  session(b, 1);
  const w1 = workers[0];
  await until(() => sent(w1, "idxopen").length === 1);
  w1.onerror({ message: "boom" });                                   // died(): restart -> respawn() -> new open on worker 2
  const w2 = workers[1];
  await until(() => sent(w2, "idxopen").length === 1);
  await sleep(20);
  const opens = sent(w2, "open").length;
  w2.auto = m => { if (m.op === "open") w2.reply({ id: m.id, error: JSON.stringify({ error_key: "error.memoryBudget" }) }); };
  w2.reply({ id: sent(w2, "idxopen")[0].id, info: JSON.stringify({ scans: 3 }) });
  assert.equal(await b.ready([0]), true, "D1: the new open finds the index, the slot must be usable");
  out.d1_opens = opens + sent(w2, "open").length;
  assert.equal(out.d1_opens, 0, "D1: no mzML open for a stale answer");

}

// D1b: the engine is switched off for good: the stale open keeps its fallback (a dead rpc marks the slot bad, the mzML open is still attempted)
{
  const { b, notes } = make();
  session(b, 1);
  const w1 = workers[0];
  await until(() => sent(w1, "idxopen").length === 1);
  w1.onerror({ message: "boom" });
  const w2 = workers[1];
  await until(() => sent(w2, "idxopen").length === 1);
  w2.onerror({ message: "boom again" });                             // second death within a minute: off
  await sleep(20);
  assert.ok(notes.includes("error.engineFallback"));
  assert.equal(b.stats.mzml, 1, "D1: the fallback of the open that survives is kept");
  out.d1_off_fallback = b.stats.mzml;
}

// M1: the mzML open is refused for memory: the notice gets the phase, the estimate and the budget, so its text can say by how much
{
  const { b, withParams } = make();
  session(b, 1);
  const w = workers[0];
  const params = { fase: "table", stima_mb: "900", budget_mb: "512", libero_mb: "400", eccesso_mb: "500" };
  w.auto = m => { if (m.op === "open") w.reply({ id: m.id, error: JSON.stringify({ error_key: "error.memoryBudget", params }) }); };
  await until(() => sent(w, "idxopen").length === 1);
  w.reply({ id: sent(w, "idxopen")[0].id, error: "no index" });
  await until(() => withParams.some(([k]) => k === "error.memoryBudget"));
  assert.deepEqual(withParams.find(([k]) => k === "error.memoryBudget")[1], params);
  out.m1_params = true;
}

// M2: the index is refused for memory beside the files open (routes_open.rs): the notice names them, no mzML open is tried, the slot is not usable
{
  const { b, withParams } = make();
  session(b, 1);
  const w = workers[0];
  const params = { fase: "openFiles", aperti: "8", scansioni: "1600000" };
  await until(() => sent(w, "idxopen").length === 1);
  w.reply({ id: sent(w, "idxopen")[0].id, error: JSON.stringify({ error_key: "error.memoryBudget", params }) });
  assert.equal(await b.ready([0]), false, "M2: the refused slot is not usable");
  assert.equal(sent(w, "open").length, 0, "M2: no fallback to the whole mzML");
  assert.deepEqual(withParams.find(([k]) => k === "error.memoryBudget")?.[1], params);
  out.m2_no_fallback = true;
}

// a new session names its files to the worker, which keeps their open indexes: once for the parts of a mixed file, without the part
{
  const { b } = make();
  session(b, 1);
  await until(() => sent(workers[0], "idxopen").length === 1);
  b.noteExplore({ samples: [{ file: "a.mzML#MS1" }, { file: "a.mzML#MS2" }, { file: "b.d" }] });
  b.noteExplore(null);
  const keep = sent(workers[0], "reset").slice(-2).map(m => m.keep);
  assert.deepEqual(keep.map(k => [...new Set(k)]), [["a.mzML", "b.d"], []]);
  out.reset_keeps = true;
}

// CLOSE-REREAD: the session is closed while an index opens, and the index is gone: the file nobody shows is not read whole. Files that leave one after
// the other (noteOrder) open the ones left once, at the next request
{
  const { b } = make();
  session(b, 3);
  const w = workers[0];
  await until(() => sent(w, "idxopen").length === 3);
  b.noteExplore(null);
  for (const m of sent(w, "idxopen")) w.reply({ id: m.id, error: "no index" });
  await sleep(20);
  assert.equal(sent(w, "open").length, 0, "CLOSE-REREAD: no whole file is read for a closed session");
  session(b, 3);
  const opened = sent(w, "idxopen").length, resets = sent(w, "reset").length;
  b.noteOrder({ samples: [{ file: "a.mzML" }, { file: "a.mzML" }] });
  b.noteOrder({ samples: [{ file: "a.mzML" }] });
  assert.equal(sent(w, "idxopen").length, opened, "CLOSE-REREAD: nothing opens between two removals");
  b.ready([0]);
  assert.equal(sent(w, "idxopen").length, opened + 1);
  assert.equal(sent(w, "reset").length, resets + 1);
  out.close_reread = true;
}

// V8: the requests of /api/xic and /api/mrm overlap, the parts keep the order of k, the first error gives null
for (const route of ["xic", "mrm"]) {
  const { b } = make();
  session(b, 4);
  const w = workers[0];
  const op = route === "xic" ? "idxxic" : "mrm";
  await until(() => sent(w, "idxopen").length === 4);
  for (const m of sent(w, "idxopen")) w.reply({ id: m.id, info: JSON.stringify({ scans: 1 }) });
  await b.ready([0, 1, 2, 3]);
  let inflight = 0, peak = 0;
  const held = [];
  w.auto = m => { if (m.op === op) { inflight++; peak = Math.max(peak, inflight); held.push(m); } };
  const url = route === "xic" ? "api/xic?k=3,0,2,1&mz=100&tol=0.35" : "api/mrm?k=3,0,2,1";
  const p = b.handle("GET", url, {});
  await until(() => held.length > 0);
  await sleep(30);
  out[route + "_peak_inflight"] = peak;
  assert.equal(peak, 4, `V8: all four ${op} requests must be in flight together`);
  for (const m of [...held].reverse()) { inflight--; w.reply({ id: m.id, info: route === "xic" ? `{"s":${m.slot}}` : `[${m.slot}]` }); }   // answers out of order
  const r = await p;
  const want = route === "xic"
    ? `{"mz":100,"tol":0.35,"traces":[{"k":3,"s":3},{"k":0,"s":0},{"k":2,"s":2},{"k":1,"s":1}]}`
    : `{"files":[{"k":3,"transitions":[3]},{"k":0,"transitions":[0]},{"k":2,"transitions":[2]},{"k":1,"transitions":[1]}]}`;
  assert.equal(r.text, want);
  // first error -> null
  held.length = 0;
  const p2 = b.handle("GET", url, {});
  await until(() => held.length === 4);
  held.forEach((m, i) => w.reply(i === 1 ? { id: m.id, error: "x" } : { id: m.id, info: "[1]" }));
  assert.equal(await p2, null);
}
// C1: Cancel of one conversion ends only that conversion; the read that shared the worker is asked again of the new one and still answers
globalThis.navigator ??= {}; Object.defineProperty(globalThis.navigator, "storage", { value: { getDirectory: () => Promise.reject(new Error("no opfs")) }, configurable: true });
{
  const { b } = make();
  session(b, 1);
  const w1 = workers[0];
  await until(() => sent(w1, "idxopen").length === 1);
  w1.reply({ id: sent(w1, "idxopen")[0].id, info: JSON.stringify({ scans: 1 }) });
  await b.ready([0]);
  const p = b.handle("GET", "api/xic?k=0&mz=100&tol=0.35", {});
  await until(() => sent(w1, "idxxic").length === 1);
  const ac = new AbortController();
  const conv = b.nativeToMzml("a.mzML", 1, undefined, ac.signal).then(() => "done", e => e && e.cancelled ? "cancelled" : "other");
  await until(() => sent(w1, "nat2mzml").length === 1);
  ac.abort();
  assert.equal(await conv, "cancelled");
  assert.ok(w1.terminated);
  const w2 = workers[1];
  await until(() => w2 && sent(w2, "idxxic").length === 1);
  for (const m of sent(w2, "idxopen")) w2.reply({ id: m.id, info: JSON.stringify({ scans: 1 }) });
  const m2 = sent(w2, "idxxic")[0];
  assert.equal(m2.id, sent(w1, "idxxic")[0].id);
  w2.reply({ id: m2.id, info: `{"s":0}` });
  assert.ok(await p, "the read survived the Cancel of the conversion");
}
console.log(JSON.stringify(out));
process.exit(0);
