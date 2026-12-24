// The fingerprints of a big member taken beside its copy (impronta.js `free`, rust-nativo.js `settle`), with fake hash workers and a fake OPFS archive; argv[2] = folder with the copied modules.
// Exit code 1 on the first failure.
import assert from "assert";
import { pathToFileURL } from "url";
const dir = pathToFileURL(process.argv[2]).href, nav = { hardwareConcurrency: 4, storage: { estimate: async () => ({ quota: 0, usage: 0 }) } };
Object.defineProperty(globalThis, "navigator", { configurable: true, value: nav });
globalThis.self = globalThis;
globalThis.FileReaderSync = class {};
const sent = [];
// a hash worker that is up at once; it answers `end`, and `upd` only when the test lets it (`acks`)
let acks = true;
globalThis.Worker = class {
  constructor() { this.jobs = new Map(); queueMicrotask(() => this.onmessage({ data: { op: "up" } })); }
  postMessage(m) {
    sent.push(m); const say = data => queueMicrotask(() => this.onmessage({ data }));
    if (m.op === "new") this.jobs.set(m.id, m);
    else if (m.op === "upd" && acks) say({ op: "ack", id: m.id });
    else if (m.op === "end") { const j = this.jobs.get(m.id); say({ op: "fine", id: m.id, out: [j.onlySha1 ? "" : "s256", j.noSha1 ? "" : "s1", j.onlySha1 ? "" : "probe"] }); }
  }
  terminate() {}
};
const { createImpronte } = await import(dir + "/impronta.js"), { createNativo, PREFIX, MAGIC } = await import(dir + "/rust-nativo.js");
const make = async cores => { nav.hardwareConcurrency = cores; const i = createImpronte({ Passata: null, workerUrl: new URL("file:///w.js"), module: () => null }); await new Promise(r => setTimeout(r, 0)); sent.length = 0; return i; };
const piece = () => new Uint8Array(8), source = new Blob([new Uint8Array(80)]);

// ---- two workers: the copy waits for neither, both read the file given, no piece is sent to them
{
  acks = false;
  const f = (await make(4)).free(80, source);
  for (let i = 0; i < 10; i++) assert.strictEqual(f.add(piece()), undefined, "the copy never waits");
  const r = f.end(new Blob([]));
  assert.strictEqual(r.beside, true);
  assert.deepStrictEqual(await r.all, ["s256", "s1", "probe"]);
  assert.deepStrictEqual(sent.filter(m => m.op === "upd"), []);
  const ends = sent.filter(m => m.op === "end");
  assert.strictEqual(ends.length, 2); assert.ok(ends.every(m => m.file === source));
}
// ---- one worker: the SHA-1 takes the pieces in step (the copy waits for it), the rest reads the copy once it ends
{
  acks = false;
  const f = (await make(2)).free(80, source), copy = new Blob([new Uint8Array(80)]), waits = [0, 1, 2, 3].map(() => f.add(piece()));
  assert.ok(waits[3] instanceof Promise && !waits.slice(0, 3).some(Boolean), "the copy waits at the fourth piece");
  acks = true;
  const r = f.end(copy);
  assert.ok(!r.beside);
  assert.strictEqual(await r.sha1, "s1");
  assert.deepStrictEqual(await r.all, ["s256", "s1", "probe"]);
  assert.strictEqual(sent.filter(m => m.op === "end" && m.file)[0].file, copy);
}
// ---- a stub without fingerprints: the hash is taken beside the build, then written in the stub once; the next session finds it there
{
  const files = new Map(), member = PREFIX + "k~a.raw", puts = [];
  const ARCH = { get: async (_k, n) => files.get(n) || null, list: async () => [...files.keys()].map(name => ({ name })), put: async (_k, n, data) => { puts.push(n); const f = new File([data], n); files.set(n, f); return f; } };
  files.set(member, new File([new Uint8Array(10)], member));
  files.set("a.mzML", new File([JSON.stringify({ mzlab: MAGIC, ds: "k", c: 0, id: 1, centroid: false, members: [{ name: "a.raw", store: member, size: 10, mtime: 7, sha256: "", sha1: "", probe: "" }], size: 10, dim: 10 })], "a.mzML"));
  let asked = 0, done;
  const all = new Promise(r => { done = r; }), impronte = { file: () => { asked++; return { sha1: all.then(o => o[1]), all }; } };
  const mk = () => createNativo({ ARCH, readerFor: null, fileOf: async n => files.get(n) || null, jerr: k => { throw k; }, native_samples: null, native_to_mzml: null, native_srm: null, native_external: null, impronte });
  const n = mk(), job = await n.indexJob("a.mzML");
  assert.strictEqual(asked, 1);
  assert.strictEqual(await n.settle("a.mzML"), null, "nothing to write while the hash goes on");
  let ready = false; const late = n.lateJob(job, false).then(j => { ready = true; return j; });
  await new Promise(r => setTimeout(r, 0)); assert.ok(!ready, "without shared memory the build waits for them");
  done(["s256", "s1", "probe"]);
  assert.strictEqual((await late).st.members[0].sha1, "s1");
  assert.ok(await n.settle("a.mzML") instanceof File);
  assert.strictEqual(await n.settle("a.mzML"), null, "written once");
  assert.deepStrictEqual(puts, ["a.mzML"]);
  const next = await mk().stubOf("a.mzML");
  assert.deepStrictEqual([next.members[0].sha256, next.members[0].sha1, next.members[0].probe], ["s256", "s1", "probe"]);
  await mk().indexJob("a.mzML"); assert.strictEqual(asked, 1, "a stub with its fingerprints is not hashed again");
}
console.log("ok");
process.exit(0);
