// SITE-CANCEL-REST: the leftovers of the Cancel work of the site, each against a fake page.
//  1. a cancelled conversion leaves no partial mzML in OPFS conv/ although the stopped worker still holds the file for a moment (rust-nativo-pagina.js, rust-centroidi.js);
//  2. two first calls of getPool (flow-web-run.js) make one pool;
//  3. two alignments raised to the high memory budget at once put the budget back only when the last one ends (flow-live-jobs.js raiseBudget);
//  4. a Flow session whose plan was replaced stops its jobs of the pool and never speaks to the scheduler again (flow-live.js);
//  5. an alignment still waiting for the big-memory lock when its session is replaced submits nothing to the pool (flow-live-jobs.js);
//  6. a late event of a step of the plan just replaced is not reported as a step of the plan on the screen (flow-live.js).
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import { fileURLToPath, pathToFileURL } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const sleep = ms => new Promise(r => setTimeout(r, ms));
const until = async f => { for (let i = 0; i < 600 && !f(); i++) await sleep(5); assert.ok(f(), "timeout"); };
const load = file => new Function(fs.readFileSync(path.join(root, file), "utf8")).call(globalThis);

// ---- a fake OPFS: mzlab/<kind>/ folders of named files; the first `busy` removals of a file fail as a worker that still holds it does
const kinds = new Map();
const files = kind => kinds.get(kind) || kinds.set(kind, new Set()).get(kind);
const busy = new Map();
const dirHandle = kind => ({
  getFileHandle: async name => { if (!files(kind).has(name)) throw Object.assign(new Error("gone"), { name: "NotFoundError" }); return { getFile: async () => new File(["x"], name) }; },
  removeEntry: async name => {
    if (!files(kind).has(name)) throw Object.assign(new Error("gone"), { name: "NotFoundError" });
    const n = busy.get(name) || 0;
    if (n > 0) { busy.set(name, n - 1); throw Object.assign(new Error("held"), { name: "NoModificationAllowedError" }); }
    files(kind).delete(name);
  },
  entries: async function* () { for (const n of files(kind)) yield [n, { kind: "file", getFile: async () => new File(["x"], n) }]; },
});
const opfs = { getDirectory: async () => ({ getDirectoryHandle: async () => ({ getDirectoryHandle: async kind => dirHandle(kind) }) }) };
Object.assign(globalThis, { window: globalThis, self: globalThis, MZLAB_DESKTOP: false });
Object.defineProperty(globalThis, "navigator", { value: { storage: opfs, hardwareConcurrency: 4 }, configurable: true });

// ---- 1. the cancelled conversions
{
  const { makeNativo } = await import(pathToFileURL(path.join(root, "mzlab/web/rust-nativo-pagina.js")).href);
  const { makeConvertCentroids } = await import(pathToFileURL(path.join(root, "mzlab/web/rust-centroidi.js")).href);
  for (const which of ["nativeToMzml", "centroids"]) {
    const ac = new AbortController();
    let dest = "";
    const h = {
      base: n => n, current: () => ({}), abort: () => {},
      rpc: m => new Promise(res => { dest = m.dest; files("conv").add(m.dest); busy.set(m.dest, 3); setTimeout(() => ac.abort(), 5); ac.signal.addEventListener("abort", () => res({ cancelled: true, dead: true })); }),
    };
    const run = which === "centroids" ? makeConvertCentroids(h)("a.mzML", 10, undefined, ac.signal) : makeNativo(h).nativeToMzml("a", 10, undefined, ac.signal);
    await assert.rejects(run, e => e && e.cancelled === true);
    await until(() => dest && !files("conv").has(dest));
    assert.equal(busy.get(dest), 0, which + ": the removal was tried again while the worker held the file");
  }
}

// ---- 2. one pool for two first calls of getPool
{
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "mzlab-pool-"));
  fs.writeFileSync(path.join(dir, "feat-worker.js"), "export const poolSize = () => 2; export const createFeatPool = o => { globalThis.__pools.push(o); return { cancelJob() {} }; };\n");
  globalThis.__pools = [];
  globalThis.FLOW = { runners: {} };
  const base = pathToFileURL(dir + path.sep).href;
  globalThis.QTOOLS = { ctx: { files: { "feat-worker.js": 1 }, base } };
  // the page resolves "mzfinder/feat-worker.js" against the base: serve the module from there
  fs.mkdirSync(path.join(dir, "mzfinder"));
  fs.renameSync(path.join(dir, "feat-worker.js"), path.join(dir, "mzfinder", "feat-worker.js"));
  globalThis.fetch = async () => { await sleep(20); return { json: async () => ({ feat: { js: "f.js", wasm: "f.wasm", sha256: "s" }, proofs: { js: "p.js", wasm: "p.wasm", sha256: "s" } }) }; };
  load("flow/lazy/flow-web-run.js");
  const kit = globalThis.FLOW.runners.web.kit;
  const [a, b] = await Promise.all([kit.getPool(), kit.getPool()]);
  assert.equal(globalThis.__pools.length, 1, "two first calls made two pools");
  assert.equal(a, b);
  assert.equal(await kit.getPool(), a);
  assert.equal(kit.poolIfAny(), a);
  fs.rmSync(dir, { recursive: true, force: true });
}

// ---- 3. the memory budget of two alignments raised together
{
  globalThis.FLOW = { runners: { web: { kit: {} } } };
  load("flow/lazy/flow-live-jobs.js");
  const { raiseBudget } = globalThis.FLOW.liveJobs;
  let budget = 1000;
  const pool = { setBudget(mb) { const was = budget; budget = mb; return was; } };
  const a = raiseBudget(pool, 4000), b = raiseBudget(pool, 4000);
  assert.equal(budget, 4000);
  a(); a();                                  // a release counts once
  assert.equal(budget, 4000, "the first alignment to end must leave the high budget to the other");
  b();
  assert.equal(budget, 1000, "the last release puts the budget back");
  const c = raiseBudget(pool, 3000);         // a later raise starts from the real budget again
  c();
  assert.equal(budget, 1000);
}

// ---- 4. a replaced Flow session
{
  const cancelled = [];
  globalThis.FLOW = { runners: { web: { available: () => true, small: () => false, kit: { poolIfAny: () => ({ cancelJob: k => cancelled.push(k) }), getPool: async () => ({}), KNOWN: [] } } }, exportPlan: p => p, defaults: () => ({}) };
  globalThis.document = { addEventListener() {}, querySelector: () => null };
  globalThis.addEventListener = () => {};
  globalThis.fetch = async () => { throw new Error("no scheduler"); };
  globalThis.localStorage = { getItem: () => "0", setItem() {} };
  load("flow/lazy/flow-live.js");
  const live = globalThis.FLOW.live;
  const S1 = { plan: { steps: [], inputs: [] }, reg: { steps: {} } }, S2 = { plan: { steps: [], inputs: [] }, reg: { steps: {} } };
  await live.attach(S1, true).catch(() => {});      // the session exists before its first plan is sent
  const old = live.state();
  assert.ok(old && old.S === S1, "the first session was made");
  old.running.set("detect1|a.mzidx", Promise.resolve());
  // a call already waiting behind another one when the session is retired never reaches the scheduler
  const sentOps = [];
  let unblock;
  globalThis.fetch = async (url) => { sentOps.push(String(url).split("/").pop()); await new Promise(r => { unblock = r; }); return { text: async () => "null" }; };
  const first = old.call("rev"), waiting = old.call("pause");
  await until(() => sentOps.length === 1);
  await live.attach(S2, true).catch(() => {});
  unblock();
  await first.catch(() => {});
  await assert.rejects(waiting, e => e && e.key === "err.flow.cancelled");
  assert.deepEqual(sentOps, ["rev"], "the pause queued before the retirement was sent after it");
  globalThis.fetch = async () => { throw new Error("no scheduler"); };
  assert.deepEqual(cancelled, ["detect1|a.mzidx"], "the job of the replaced session was stopped in the pool");
  assert.equal(old.retired, true);
  assert.equal(old.ok, false);
  await assert.rejects(old.call("jobs"), e => e && e.key === "err.flow.cancelled");
  assert.ok(live.state() !== old && live.state().S === S2);
  await live.attach(S2, true).catch(() => {});
  assert.deepEqual(cancelled, ["detect1|a.mzidx"], "the same plan again retires nothing");
}
// ---- 5. an alignment that waits for the big-memory lock while its session is replaced
{
  globalThis.FLOW = { runners: { web: { kit: {} } } };
  load("flow/lazy/flow-live-jobs.js");
  const aligned = [], finished = [];
  let openGate; const gate = new Promise(r => { openGate = r; });
  // the run lock (taken without waiting) is granted at once; the big-memory lock waits for the gate
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { locks: { request: async (name, a, b) => {
    if (typeof a === "object") return b({ name }); await gate; return (b || a)();
  } } } });
  const pool = { fs: { exists: async () => false, read: async () => new Uint8Array(1), write: async () => {}, remove: async () => {} }, align: async () => { aligned.push(1); return new Uint8Array(1); }, setBudget: () => 0 };
  const inst = { id: "a1", step: "align" }, spec = { instance: "a1", item: null, key: "k1" };
  globalThis.FLOW.runners.web.kit = { getPool: async () => pool, recipeOf: async () => "r", stima: async () => ({ mb: 2000, via: "whole" }), highMb: () => 4000 };
  const x = { retired: false, errors: new Map(), info: new Map(), allowed: new Set(), keys: new Map(), plan: {}, registry: {},
    alignOf: () => ({}), onlyFilled: () => false, fillers: () => [], upstream: () => [{ key: "u1", path: "u1.mzidx" }], jk: () => "jk",
    call: async (what, body) => { if (what === "finished") finished.push(body.result.error_key); return {}; } };
  const r = await globalThis.FLOW.liveJobs["features.align"](x, spec, inst);
  x.retired = true;                          // the session is replaced while the alignment waits for the lock
  openGate();
  await r.done;
  assert.deepEqual(aligned, [], "a retired session must not start the alignment");
  assert.deepEqual(finished, ["err.flow.cancelled"]);
}
// ---- 6. the late events of the plan a template has just replaced (the state S stays, its plan changes)
{
  const step = id => ({ id, step: id === "centroid" ? "spectra.centroid@1" : "spectra.msn_graph@1", in: {}, params: {} });
  globalThis.FLOW = { runners: { web: { available: () => true, small: () => false, kit: { poolIfAny: () => null, getPool: async () => ({}), KNOWN: ["spectra.centroid", "spectra.msn_graph"] } } }, exportPlan: p => p, defaults: () => ({}) };
  globalThis.fetch = async () => { throw new Error("no scheduler"); };
  const heard = [];
  globalThis.CustomEvent ||= class { constructor(type, o) { this.type = type; this.detail = o.detail; } };
  globalThis.document = { addEventListener() {}, querySelector: () => null, dispatchEvent: e => heard.push(e.detail.passo) };
  load("flow/lazy/flow-live.js");
  const live = globalThis.FLOW.live, S = { plan: { steps: [step("centroid")], inputs: [] }, reg: { steps: {} } };
  await live.attach(S, true).catch(() => {});
  const x = live.state();
  S.plan = { steps: [step("graph")], inputs: [] };          // the session follows at its next `replan`
  const node = (seq, instance, state) => ({ seq, kind: "node", instance, state });
  let events = [node(1, "centroid", "reused")];
  globalThis.fetch = async url => { const op = String(url).split("/").pop(), out = op === "events" ? events.splice(0) : null; return { text: async () => JSON.stringify(out) }; };
  await x.call("pause");
  await until(() => x.seq === 1);
  assert.deepEqual(heard, [], "a step of the replaced plan was reported");
  x.plan = S.plan; events = [node(2, "graph", "running")];
  await x.call("pause");
  await until(() => x.seq === 2);
  assert.deepEqual(heard, ["graph"], "the steps of the plan on the screen are reported");
}
console.log("ok");
process.exit(0);
