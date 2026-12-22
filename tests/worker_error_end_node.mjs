// Every page module that keeps one worker, with a fake Worker: after `onerror` the worker is terminated, the requests that waited are answered, and the next request starts a new one.
import assert from "node:assert/strict";
import { fileURLToPath, pathToFileURL } from "node:url";
import path from "node:path";

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../mzlab/web");
const load = f => import(pathToFileURL(path.join(web, f)).href);
let workers = [], refuse = false;
class FakeWorker {
  constructor() { this.log = []; this.ended = 0; workers.push(this); }
  postMessage(m) { if (this.ended) return; if (refuse) throw new Error("DataCloneError"); this.log.push(m); }
  terminate() { this.ended++; }
}
process.on("unhandledRejection", e => { console.error("unhandled rejection", e); process.exit(2); });
Object.assign(globalThis, {
  Worker: FakeWorker, window: globalThis, I18N: { t: k => k, num: String, err: m => new Error(m.key) }, addEventListener() {}, dispatchEvent() {},
  document: { getElementById: () => null, createElement: () => ({}), head: { appendChild() {} } }, fetch: async () => { throw new Error("no .wasm"); },
});
Object.defineProperty(globalThis, "navigator", { value: { userAgent: "", storage: { getDirectory: () => Promise.reject(new Error("no opfs")) } }, configurable: true });
const until = async (f, what) => { for (let i = 0; i < 400 && !f(); i++) await new Promise(r => setTimeout(r, 5)); assert.ok(f(), what); };
const settled = p => p.then(v => ({ v }), e => ({ e: e.message }));

// `ask()` starts a request; `want` checks the answer it gets when the worker fails; `again` = a new worker serves the next request
async function check(name, ask, want, again = true) {
  workers = [];
  const answer = settled(ask());
  await until(() => workers[0]?.log.length, name + ": no request");
  const w = workers[0];
  w.onerror({ message: "boom" });
  want(await Promise.race([answer, new Promise(r => setTimeout(() => r("hangs"), 2000))]));
  assert.equal(w.ended, 1, name + ": the worker is still alive");
  settled(ask());
  await until(() => !again || workers[1]?.log.length, name + ": no new worker");
  assert.equal(workers.length, again ? 2 : 1, name);
  w.onerror({ message: "late" });                                   // of the old worker: the new one is not touched
  if (again) assert.equal(workers[1].ended, 0, name + ": the new worker was ended");
}

const { default: MOD } = await load("lettori-modulo.js");
await check("lettori-modulo", () => MOD.probe("agilent", [{ name: "a.d", blob: new Blob(["x"]) }]), r => assert.equal(r.e, "err.file.wiffLoad"));

const pieces = await load("export-pezzi.js");
await check("export-pezzi", () => pieces.write("text"), r => assert.equal(r.e, "export worker"));

const fukui = await load("reactivity.js");
await check("reactivity", () => fukui.fukuiView({ molfile: "m" }), r => assert.equal(r.v.key, "error.featWorker"));

await load("qualita.js");
const Q = globalThis.QUALITA, measure = () => Q.detect([0, 1], [0, 1], 0);
await check("qualita", measure, r => assert.equal(r.v, null), false);

// the message with the engine is refused: the request is answered, and the worker ends
workers = []; refuse = true;
await import(pathToFileURL(path.join(web, "qualita.js")).href + "?again");
assert.equal(await Promise.race([globalThis.QUALITA.detect([0, 1], [0, 1], 0), new Promise(r => setTimeout(() => r("hangs"), 2000))]), null);
assert.equal(workers[0].ended, 1);
refuse = false;

// the supervisor of the libraries asks once more of a new worker by itself, and gives up at the second failure
await load("libreria-corpo.js");
const LIB = globalThis.LIBCORE({});
workers = [];
const info = settled(LIB.engine.info());
await until(() => workers[0]?.log.some(m => m.cmd === "engine"), "libreria-corpo: no request");
workers[0].onerror({ message: "boom" });
assert.match((await info).e, /lib\.err\.worker/);
assert.equal(workers[0].ended, 1, "libreria-corpo: the worker is still alive");
const call = settled(LIB.call("list"));
await until(() => workers[1]?.log.some(m => m.cmd === "list"), "libreria-corpo: no new worker");
workers[0].onerror({ message: "late" });
assert.equal(workers[1].ended, 0);
workers[1].onerror({ message: "boom" });
await until(() => workers[2]?.log.some(m => m.cmd === "list"), "libreria-corpo: not asked again");
workers[2].onmessage({ data: { reqId: workers[2].log.find(m => m.cmd === "list").reqId, type: "ok", list: [] } });
assert.deepEqual((await call).v.list, []);
assert.deepEqual(workers.map(w => w.ended), [1, 1, 0]);
console.log("ok");
process.exit(0);
