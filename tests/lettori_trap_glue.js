// Stand-in glue of a readers module for tests/lettori_trap_node.mjs: every evaluation is a new instance; probe and samples trap, fail or answer as globalThis.fakeMode says.
globalThis.fakeInstances = (globalThis.fakeInstances || 0) + 1;
const instance = globalThis.fakeInstances;
const answer = () => {
  if (globalThis.fakeMode === "trap") throw new WebAssembly.RuntimeError("unreachable");
  if (globalThis.fakeMode === "error") throw JSON.stringify({ error_key: "err.file.wiffLoad", params: {} });
  return JSON.stringify({ instance });
};
const reads = new Map();
export default async () => {};
export const probe = answer;
export const open = (names, sizes, read) => { reads.set(7, read); return 7; };
// the opening of a part of a pair, of the `sciex` module alone (lettore-esterno.js): the part asked is kept for the test
export const open_part = import.meta.url.includes("/sciex/") ? (names, sizes, read, sha1, part) => { globalThis.fakePart = part; reads.set(8, read); return 8; } : undefined;
export const native_samples = () => answer();
export const samples = () => answer();
// a `.raw` opened with the SHA-1 of its member: the sessions opened and closed and the headers read are counted, and every session reads through the `read` it was opened with
globalThis.fakeLog = globalThis.fakeLog || [];
let last = 100;
export const open_with_sha1 = (names, sizes, read, sha1) => { answer(); reads.set(++last, read); globalThis.fakeLog.push("open " + sha1.join()); return last; };
export const file_header = h => { answer(); globalThis.fakeLog.push("header"); return "whole " + reads.get(h)(0, 0, 1)[0]; };
export const table_header = h => { globalThis.fakeLog.push("table"); return "table " + reads.get(h)(0, 0, 1)[0]; };
export const method = h => { const v = new Uint8Array(1); const r = reads.get(h); if (r.into) r.into(0, 0, v); else v.set(r(0, 0, 1)); return "method " + v[0]; };
export const close = h => { if (reads.delete(h)) globalThis.fakeLog.push("close"); };
export const early_tic = () => { answer(); return Float64Array.from([0, 1, 5, 6]); };
// the traces of a sample: every question asked of the module is counted, "refused" is a plain error
export const chromatograms = (h, c) => { globalThis.fakeLog.push("chroms " + c); return "list " + c; };
export const chromatogram = (h, c, id) => { globalThis.fakeLog.push("chrom " + c + " " + id); if (id === "refused") throw JSON.stringify({ error_key: "err.scan.notFound", params: {} }); return c + " " + id; };
