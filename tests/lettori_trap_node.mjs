// The readers worker (mzlab/web/lettori-worker.js) after a wasm trap, run by node on copies of the modules; argv[2] = folder with them, argv[3] = the stand-in module's glue.
// Stand-in `agilent` and `thermo` modules trap on demand: a trapped instance is never asked again (a fresh glue loads), a plain error keeps it; the same for the engine's sessions and `early_tic` (lettore-esterno.js). Prints "ok".
import assert from "assert";
import { pathToFileURL, fileURLToPath } from "url";
import { createHash } from "crypto";
import { mkdirSync, writeFileSync, readFileSync } from "fs";
const root = process.argv[2], wasm = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]), sha256 = createHash("sha256").update(wasm).digest("hex");
for (const fam of ["agilent", "thermo", "sciex"]) {
  const modDir = root + "/wasm-lettori/" + fam;
  mkdirSync(modDir, { recursive: true });
  writeFileSync(modDir + "/mzlab_lettori_wasm_bg.wasm", wasm);
  writeFileSync(modDir + "/mzlab_lettori_wasm.js", readFileSync(process.argv[3]));
}
writeFileSync(root + "/wasm-lettori/manifest.json", JSON.stringify({ agilent: { sha256 }, thermo: { sha256 }, sciex: { sha256 } }));
globalThis.self = globalThis;
globalThis.FileReaderSync = class { readAsArrayBuffer() { return new ArrayBuffer(0); } };
globalThis.fetch = async u => { const b = readFileSync(fileURLToPath(u)); return { json: async () => JSON.parse(b.toString()), arrayBuffer: async () => b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) }; };
const answers = [];
globalThis.postMessage = x => answers.push(x);
await import(pathToFileURL(root + "/lettori-worker.js").href);
let id = 0;
const probe = async mode => {
  globalThis.fakeMode = mode; const n = answers.length;
  self.onmessage({ data: { op: "probe", id: ++id, fam: "agilent", members: [{ name: "a.d", blob: new Blob([]) }] } });
  while (answers.length === n) await new Promise(r => setTimeout(r, 1));
  return answers[n];
};
assert.deepStrictEqual((await probe("ok")).info, { instance: 1 });
assert.ok((await probe("error")).error);                       // a plain error from the bridge: the instance stays
assert.deepStrictEqual((await probe("ok")).info, { instance: 1 });
const t = await probe("trap");
assert.ok(t.error && t.error.error_key, JSON.stringify(t));    // the trap is told to the page
assert.deepStrictEqual((await probe("ok")).info, { instance: 2 }); // and the next message runs on a fresh instance
assert.deepStrictEqual((await probe("ok")).info, { instance: 2 });

// the engine's sessions of a `.raw` (lettore-esterno.js): a trap in a call drops the module, the next `prepara` loads a fresh one
const { createEsterno } = await import(pathToFileURL(root + "/lettore-esterno.js").href);
let open = null;
const ext = createEsterno(o => { open = o; }), raw = ["a.raw"], sizes = Float64Array.from([1]), rd = () => new Uint8Array(0);
await ext.prepara(raw);
const before = JSON.parse(open(raw, sizes, rd).samples()).instance;
globalThis.fakeMode = "error";
assert.throws(() => open(raw, sizes, rd).samples());
await ext.prepara(raw); globalThis.fakeMode = "ok";
assert.strictEqual(JSON.parse(open(raw, sizes, rd).samples()).instance, before, "a plain error keeps the module");
globalThis.fakeMode = "trap";
assert.throws(() => open(raw, sizes, rd).samples(), WebAssembly.RuntimeError);
assert.deepStrictEqual(ext.loaded(), [], "the trapped module is dropped");
await ext.prepara(raw); globalThis.fakeMode = "ok";
assert.strictEqual(JSON.parse(open(raw, sizes, rd).samples()).instance, before + 1, "a fresh instance after the trap");
// `early_tic` of the module (the TIC of a .raw from its scan head, idx-worker.js `early`): through the same guard
assert.deepStrictEqual(Array.from(ext.earlyTic("thermo")(raw, sizes, rd)), [0, 1, 5, 6]);
assert.strictEqual(ext.earlyTic("agilent"), null, "a module not loaded has no early_tic");
globalThis.fakeMode = "trap";
assert.throws(() => ext.earlyTic("thermo")(raw, sizes, rd), WebAssembly.RuntimeError);
assert.deepStrictEqual(ext.loaded(), [], "a trap in early_tic drops the module too");
// a `.raw` opened ahead of the engine (`ahead`): its opening and its header are not done twice, the reads pass to the reader of the engine, and only the same bytes (SHA-1) take it
{
  globalThis.fakeMode = "ok"; await ext.prepara(raw, [{ name: "a.raw", size: 1, sha1: "aa" }]);
  const log = globalThis.fakeLog, mine = () => Uint8Array.of(1), engine = () => Uint8Array.of(2);
  log.length = 0;
  ext.ahead(raw, sizes, ["aa"], mine, 0);
  assert.deepStrictEqual(log, ["open aa", "header"]);
  const s = open(raw, sizes, engine);
  assert.strictEqual(s.file_header(0), "whole 1", "the header read ahead");
  assert.strictEqual(s.method(0), "method 2", "from now on the engine's reader, `into` too");
  assert.deepStrictEqual(log, ["open aa", "header"]);
  assert.strictEqual(s.file_header(1), "whole 2", "another sample is read");
  s.close();
  assert.strictEqual(open(raw, sizes, engine).file_header(0), "whole 2", "taken once: the next opening is its own");
  log.length = 0;
  const back = ext.ahead(raw, sizes, ["aa"], mine, 0); back(); back();
  assert.deepStrictEqual(log, ["open aa", "header", "close"], "given back when the index did not come");
  ext.ahead(raw, sizes, ["bb"], mine, 0);
  assert.strictEqual(open(raw, sizes, engine).file_header(0), "whole 2", "other bytes under the same name and size");
  ext.ahead(raw, sizes, [""], mine, 0); assert.strictEqual(log.filter(x => x === "open ").length, 0, "no SHA-1: nothing is opened ahead");
  globalThis.fakeMode = "trap"; ext.ahead(raw, sizes, ["cc"], mine, 0);
  assert.deepStrictEqual(ext.loaded(), [], "a trap ahead drops the module and is not thrown: the engine opens the file itself");
  globalThis.fakeMode = "ok"; await ext.prepara(raw); assert.strictEqual(open(raw, sizes, engine).method(0), "method 2");
  // the index builder asks the header of the scan table, which costs a fraction of the whole
  let build = null; const table = createEsterno(o => { build = o; }, true); await table.prepara(raw, [{ name: "a.raw", size: 1, sha1: "aa" }]);
  assert.strictEqual(build(raw, sizes, engine).file_header(0), "table 2");
}
// the traces the index builder asked go to the engine, whose session answers them without asking the module: the same text, for that sample of that dataset alone
{
  globalThis.fakeMode = "ok"; await ext.prepara(raw);
  let build = null; const table = createEsterno(o => { build = o; }, true); await table.prepara(raw);
  const log = globalThis.fakeLog, asked = () => log.splice(0).filter(x => x.startsWith("chrom")), of = told => open(raw, sizes, Object.assign(() => new Uint8Array(0), { told }));
  const fill = () => { const b = build(raw, sizes, rd); b.chromatograms(2); b.chromatogram(2, "TIC"); b.chromatogram(2, "BPC"); assert.throws(() => b.chromatogram(2, "refused")); return table.told.out(); };
  log.length = 0; const told = fill();
  assert.deepStrictEqual(told, { c: 2, list: "list 2", by: [["TIC", "2 TIC"], ["BPC", "2 BPC"]] }, "a refused trace is not kept");
  assert.strictEqual(table.told.out(), null, "given once");
  ext.told.give("k", 2, told); asked();
  assert.deepStrictEqual([of("k").chromatograms(2), of("k").chromatogram(2, "TIC"), of("k").chromatogram(2, "BPC")], ["list 2", "2 TIC", "2 BPC"]);
  assert.deepStrictEqual(asked(), [], "the module is not asked");
  of("k").chromatogram(2, "UV"); of("k").chromatogram(1, "TIC"); of("j").chromatogram(2, "TIC"); open(raw, sizes, rd).chromatogram(2, "TIC");
  assert.deepStrictEqual(asked(), ["chrom 2 UV", "chrom 1 TIC", "chrom 2 TIC", "chrom 2 TIC"], "another trace, sample or dataset, or a session without a key, is asked");
  assert.strictEqual(ext.told.out(), null, "the engine notes nothing");
  ext.told.give("k", 2, null); of("k").chromatogram(2, "TIC"); assert.deepStrictEqual(asked(), ["chrom 2 TIC"], "an index without traces takes the old ones away");
  const big = "x".repeat(6 << 20); for (const k of ["a", "b", "c"]) ext.told.give(k, 0, { c: 0, list: big, by: [] });
  of("a").chromatograms(0); of("b").chromatograms(0); of("c").chromatograms(0); assert.deepStrictEqual(asked(), ["chroms 0"], "past 16 MB the oldest goes");
  ext.told.clear(); of("c").chromatograms(0); assert.deepStrictEqual(asked(), ["chroms 0"]);
}
// a SCIEX pair (lettore-esterno.js): the engine has no .wiff reader, every pair opens on the module with the part the engine asks
const pair = ["v.wiff", "v.wiff.scan"], two = Float64Array.from([1, 1]);
globalThis.fakeMode = "ok";
assert.strictEqual(ext.direct(pair, "native_samples"), null, "the module is not loaded yet");
await ext.prepara(pair);
assert.ok(ext.loaded().includes("sciex"), "a pair loads the module whether or not the page marked it");
open(pair, two, rd, undefined, 3); assert.strictEqual(globalThis.fakePart, 3, "the blocks of injection 3 alone");
open(pair, two, rd, undefined, -2); assert.strictEqual(globalThis.fakePart, -2, "the listing");
await ext.prepara(pair, undefined, "sciex");      // the old mark of a variant changes nothing
assert.ok(JSON.parse(ext.direct(pair, "native_samples")()).instance > 0, "the listing comes from the module");
{ // a pair opens ahead too, whole; the engine tells which copies it already reads, so no other sample of them is opened ahead
  const log = globalThis.fakeLog, mine = Object.assign(() => Uint8Array.of(3), { told: "copies" }); await ext.prepara(pair); log.length = 0;
  ext.ahead(pair, two, ["aa", "bb"], rd, 0); assert.strictEqual(globalThis.fakePart, -1); assert.deepStrictEqual(log, ["header"]);
  assert.strictEqual(ext.has("copies"), false, "opened ahead is not yet the engine's");
  await ext.prepara(pair, [{ name: pair[0], size: 1, sha1: "aa" }, { name: pair[1], size: 1, sha1: "bb" }]);
  const s = open(pair, two, mine, undefined, -1); assert.strictEqual(ext.has("copies"), true); assert.strictEqual(ext.has("others"), false);
  s.file_header(0); assert.deepStrictEqual(log, ["header"], "the pair opened ahead is taken");
  s.close(); assert.strictEqual(ext.has("copies"), false);
  open(pair, two, mine, undefined, 2); assert.strictEqual(ext.has("copies"), false, "one injection alone (the index builder) is not the dataset");
}
console.log("ok");
