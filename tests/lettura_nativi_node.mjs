// Reads of the members of a maker's dataset in the worker of the engine (rust-nativo.js, lettura-sync.js) with a fake OPFS of read-only handles and a FileReaderSync that counts; argv[2] = folder with the copied modules.
import assert from "assert";
import { pathToFileURL } from "url";
import { createHash } from "crypto";
const dir = pathToFileURL(process.argv[2]).href;
const bytes = new Map();                       // store name -> Uint8Array in the fake OPFS `files/`
let fileReads = 0, handleReads = 0, handleOpens = 0, modes = [];
globalThis.self = globalThis;
globalThis.FileReaderSync = class { readAsArrayBuffer(b) { fileReads++; return b.__bytes.buffer.slice(b.__bytes.byteOffset, b.__bytes.byteOffset + b.__bytes.byteLength); } };
const mkBlob = (u, name) => { const f = new File([u], name); f.__bytes = u; f.slice = (a, b) => { const x = new Blob([u.slice(a, b)]); x.__bytes = u.slice(a, b); return x; }; return f; };
const filesDir = { getFileHandle: async n => { if (!bytes.has(n)) throw new Error("NotFound"); return { createSyncAccessHandle: async o => { handleOpens++; modes.push(o && o.mode); const u = bytes.get(n); let closed = false; return { getSize: () => u.length, read: (buf, { at }) => { if (closed) throw new Error("closed"); handleReads++; const k = Math.min(buf.length, u.length - at); buf.set(u.subarray(at, at + k)); return k; }, close: () => { closed = true; } }; } }; } };
Object.defineProperty(globalThis, "navigator", { configurable: true, value: { storage: { getDirectory: async () => ({ getDirectoryHandle: async n => { if (n === "mzlab") return { getDirectoryHandle: async k => { if (k === "files") return filesDir; throw new Error("no " + k); } }; throw new Error("no " + n); } }) } } });
// a .wiff sample is written by the `sciex-cold` readers module (carica-modulo.js): a stand-in module in wasm-lettori/ whose to_mzml_with is the fake engine below, served by a file fetch
const { mkdirSync, writeFileSync, readFileSync } = await import("fs");
const { fileURLToPath } = await import("url");
const modWasm = new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0]), man = {};
for (const fam of ["sciex", "sciex-cold"]) {      // `sciex` reads the session (SRM), `sciex-cold` writes the mzML with the text of the method document
  const modDir = process.argv[2] + "/wasm-lettori/" + fam;
  mkdirSync(modDir, { recursive: true });
  writeFileSync(modDir + "/mzlab_lettori_wasm_bg.wasm", modWasm);
  man[fam] = { sha256: createHash("sha256").update(modWasm).digest("hex") };
  writeFileSync(modDir + "/mzlab_lettori_wasm.js", "globalThis.sciexLoads = (globalThis.sciexLoads || 0) + 1;\nexport default async () => {};\nexport const to_mzml_with = (...a) => globalThis.fakeModule(...a);\n");
}
writeFileSync(process.argv[2] + "/wasm-lettori/manifest.json", JSON.stringify(man));
globalThis.fetch = async u => { const b = readFileSync(fileURLToPath(u)); return { json: async () => JSON.parse(b.toString()), arrayBuffer: async () => b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) }; };
let dads = [];
globalThis.fakeModule = (names, sizes, rd, c, dad, _comp, _delay, sink) => { dads.push(dad); return run(names, sizes, rd, c, false, sink); };
const { createNativo, reader, PREFIX, MAGIC } = await import(dir + "/rust-nativo.js");
const { openSource } = await import(dir + "/lettura-sync.js");

// a synthetic 2-member dataset in OPFS: the members as Blobs (the Files of the archive) and as handle-readable bytes
const mem = (name, n, seed) => { const u = new Uint8Array(n); for (let i = 0; i < n; i++) u[i] = (i * 31 + seed) & 255; const store = PREFIX + "k~" + name; bytes.set(store, u); return { name, store, size: n, blob: mkBlob(u, store) }; };
const M = [mem("a.wiff", 5000, 1), mem("a.wiff.scan", 12000, 7)];
const stub = new File([JSON.stringify({ mzlab: MAGIC, ds: "k", c: 0, id: 0, centroid: false, members: M.map(({ name, store, size }) => ({ name, store, size })), size: 17000, dim: null })], "s.mzML");
const ARCH = { get: async (_k, n) => bytes.has(n) ? M.find(m => m.store === n).blob : null, list: async () => [], put: async () => null, remove: async () => {}, release: () => {} };
// the engine reads every member in blocks of 1000 bytes and the "mzML" is what it read (the sink gets one piece per block)
const run = (names, sizes, rd, _c, _cen, ...rest) => { const sink = rest.find(x => typeof x === "function"); let n = 0; sizes.forEach((sz, i) => { for (let o = 0; o < sz; o += 1000) { const b = rd(i, o, Math.min(1000, sz - o)); sink(Uint8Array.from(b)); n++; } }); return n; };
const nat = createNativo({ ARCH, readerFor: null, fileOf: async () => stub, jerr: k => { throw k; }, native_samples: null, native_to_mzml: () => { throw new Error("a .wiff is not written by the engine"); }, native_srm: (names, sizes, rd, c, cen, sink) => run(names, sizes, rd, c, cen, sink), native_external: () => {}, impronte: undefined });
const want = createHash("sha256").update(Buffer.concat(M.map(m => Buffer.from(bytes.get(m.store))))).digest("hex");
const sha = parts => createHash("sha256").update(Buffer.concat(parts.map(p => Buffer.from(p)))).digest("hex");

// ---- C04: «Download .mzML» of a native sample reads through read-only handles (no FileReaderSync), closed afterwards, the same bytes
{
  fileReads = handleReads = handleOpens = 0; modes = [];
  const sink = await nat.toMzml({ name: "s.mzML", dest: "d.mzML", numpress: false }, () => {});
  assert.strictEqual(sha(sink.parts), want, "same bytes as reading the members as they are");
  assert.strictEqual(fileReads, 0, "no FileReaderSync read");
  assert.strictEqual(handleReads, 5 + 12);
  assert.strictEqual(handleOpens, 2); assert.deepStrictEqual(modes, ["read-only", "read-only"]);
  assert.deepStrictEqual(dads, [false], "the sciex module writes it, without DAD (the bytes of convert)");
}
// ---- a sciex module that traps while it writes is not used for the next sample: a fresh instance writes it
{
  const loads = globalThis.sciexLoads, keep = globalThis.fakeModule;
  globalThis.fakeModule = () => { throw new WebAssembly.RuntimeError("unreachable"); };
  await assert.rejects(nat.toMzml({ name: "s.mzML", dest: "t.mzML", numpress: false }, () => {}));
  globalThis.fakeModule = keep;
  const sink = await nat.toMzml({ name: "s.mzML", dest: "u.mzML", numpress: false }, () => {});
  assert.strictEqual(sha(sink.parts), want);
  assert.strictEqual(globalThis.sciexLoads, loads + 1, "the glue loaded afresh after the trap");
}
// ---- C04: the SRM traces the same way
{
  fileReads = handleReads = 0;
  let got = []; const n2 = createNativo({ ARCH, readerFor: null, fileOf: async () => stub, jerr: k => { throw k; }, native_samples: null, native_to_mzml: null, native_srm: (names, sizes, rd, c, cen, sink) => { let t = 0; sizes.forEach((sz, i) => { for (let o = 0; o < sz; o += 1000) t += rd(i, o, Math.min(1000, sz - o)).length; }); sink(new Uint8Array([t & 255])); }, native_external: () => {}, impronte: undefined });
  const out = await n2.srm("s.mzML");
  assert.deepStrictEqual([...out], [17000 & 255]);
  assert.strictEqual(fileReads, 0); assert.strictEqual(handleReads, 17);
}
// ---- a reader kept after its call (a session of the engine) goes on through the Blob: a closed handle never throws at the engine
{
  fileReads = handleReads = 0;
  const f = await openSource("files", M[0].store, M[0].blob);
  assert.strictEqual(f.hand, true);
  assert.deepStrictEqual([...f.read(10, 4)], [...bytes.get(M[0].store).subarray(10, 14)]); assert.strictEqual(handleReads, 1);
  f.close(); f.close();
  assert.deepStrictEqual([...f.read(10, 4)], [...bytes.get(M[0].store).subarray(10, 14)]); assert.strictEqual(fileReads, 1);
}
// ---- `into`: over handles the bytes go straight into a view of a WebAssembly.Memory (the engine's or a module's), `seen` told; through Blobs there is no `into`
{
  fileReads = handleReads = 0;
  const fonti = await Promise.all(M.map(m => openSource("files", m.store, m.blob)));
  const seen = []; const rd = reader(M.map(m => m.blob), (i, end) => seen.push([i, end]), fonti);
  const mem = new WebAssembly.Memory({ initial: 1 }), v = new Uint8Array(mem.buffer, 100, 3000);
  assert.strictEqual(rd.into(1, 5000, v), 3000);
  assert.deepStrictEqual([...v], [...bytes.get(M[1].store).subarray(5000, 8000)]);
  assert.strictEqual(handleReads, 1); assert.strictEqual(fileReads, 0); assert.deepStrictEqual(seen, [[1, 8000]]);
  fonti.forEach(f => f.close());
  v.fill(0); assert.strictEqual(rd.into(1, 5000, v), 3000, "a closed handle: the Blob, into the same view");
  assert.deepStrictEqual([...v], [...bytes.get(M[1].store).subarray(5000, 8000)]); assert.strictEqual(fileReads, 1);
  assert.strictEqual(reader(M.map(m => m.blob), undefined).into, undefined);
}
// ---- the reader of an attached slot (attachStub) goes through the read leases of the copies; a parked lease or a member read in place answers through the Blob, the same bytes
{
  const { leaseSource } = await import(dir + "/lettura-sync.js");
  let parked = false, leased = [], reads = 0;
  const arch = { leaseRead: (k, n, buf, at) => { const u = bytes.get(n); if (parked || !u) return -1; reads++; const part = u.subarray(at, at + buf.length); buf.set(part); return part.length; } };
  fileReads = reads = 0;
  const s = leaseSource(arch, "files", M[0].store, M[0].blob);
  assert.deepStrictEqual([...s.read(10, 4)], [...bytes.get(M[0].store).subarray(10, 14)]); assert.strictEqual(reads, 1); assert.strictEqual(fileReads, 0);
  const mem = new WebAssembly.Memory({ initial: 1 }), v = new Uint8Array(mem.buffer, 100, 300);
  assert.strictEqual(s.into(40, v), 300); assert.deepStrictEqual([...v], [...bytes.get(M[0].store).subarray(40, 340)]); assert.strictEqual(fileReads, 0);
  assert.strictEqual(s.read(4990, 100).length, 10, "a short read at the end of the file: the Blob answers what is there"); assert.strictEqual(fileReads, 1);
  parked = true; fileReads = 0;
  assert.deepStrictEqual([...s.read(10, 4)], [...bytes.get(M[0].store).subarray(10, 14)]); assert.strictEqual(fileReads, 1, "parked: the Blob");
  v.fill(0); assert.strictEqual(s.into(40, v), 300); assert.deepStrictEqual([...v], [...bytes.get(M[0].store).subarray(40, 340)]); assert.strictEqual(fileReads, 2);
  // attachStub: the engine's reader reads the leased copies, and the stores of the sample are the ones `stores` wakes
  parked = false; reads = fileReads = 0;
  const arch2 = { ...ARCH, lease: async (k, n) => { leased.push(k + "/" + n); return true; }, leaseRead: arch.leaseRead };
  let rd = null;
  const n3 = createNativo({ ARCH: arch2, readerFor: null, fileOf: async () => stub, jerr: k => { throw k; }, native_samples: null, native_to_mzml: null, native_srm: null, native_external: () => {}, parent_ms2_native: null, impronte: null, pool: () => null, post: () => {}, slots: null });
  await n3.attachStub({ native_attach: (slot, ds, names, sizes, read) => { rd = read; } }, JSON.parse(await stub.text()), 7);
  assert.deepStrictEqual(leased, M.map(m => "files/" + m.store));
  assert.deepStrictEqual([...rd(1, 100, 8)], [...bytes.get(M[1].store).subarray(100, 108)]); assert.strictEqual(reads, 1); assert.strictEqual(fileReads, 0);
}
console.log("ok");
