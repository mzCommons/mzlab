// mixesResolutions and endRemovals (lr-sessione.js): the entry of a plain file answers for its resolution, only a mixed file asks the engine for its items; argv[2] = folder with the copied module.
import assert from "assert";
import { pathToFileURL } from "url";
const { endRemovals, mixesResolutions } = await import(pathToFileURL(process.argv[2]).href + "/lr-sessione.js");

const mk = (entries, items = {}) => {
  const calls = [];
  const rpc = async m => { calls.push(m.name); return { info: JSON.stringify(items[m.name] || [{ hr: !!(entries[m.name] || {}).hr }]) }; };
  return { calls, rpc, entry: n => entries[n] || null };
};
const ok = () => true;

// 30 plain files: no items RPC at all
{
  const names = Array.from({ length: 30 }, (_, i) => `s${i}.mzML`), entries = Object.fromEntries(names.map(n => [n, { hr: false, mixed: [] }]));
  const t = mk(entries);
  assert.equal(await mixesResolutions(t.rpc, names, ok, t.entry), false);
  assert.equal(t.calls.length, 0);
}
// one LR and one HR plain file: still a mix, without RPC
{
  const t = mk({ "a.mzML": { hr: false, mixed: [] }, "b.mzML": { hr: true, mixed: [] } });
  assert.equal(await mixesResolutions(t.rpc, ["a.mzML", "b.mzML"], ok, t.entry), true);
  assert.equal(t.calls.length, 0);
}
// a mixed file asks the engine (its parts can differ from the whole); the plain ones do not
{
  const entries = { "m.mzML": { hr: false, mixed: [{ name: "Full Scan" }, { name: "MS2" }] }, "a.mzML": { hr: false, mixed: [] } };
  const t = mk(entries, { "m.mzML": [{ hr: false }, { hr: true }] });
  assert.equal(await mixesResolutions(t.rpc, ["m.mzML", "a.mzML"], ok, t.entry), true);
  assert.deepEqual(t.calls, ["m.mzML"]);
}
// no entry (or the old call without entries): the engine is asked as before
{
  const t = mk({});
  assert.equal(await mixesResolutions(t.rpc, ["a.mzML", "b.mzML"], ok), false);
  assert.deepEqual(t.calls, ["a.mzML", "b.mzML"]);
}
// names not accepted are skipped
{
  const t = mk({ "a.mzML": { hr: true, mixed: [] } });
  assert.equal(await mixesResolutions(t.rpc, ["a.mzML", "x.txt"], n => n.endsWith(".mzML"), t.entry), false);
  assert.equal(t.calls.length, 0);
}
// a removal that the page never ended (reload inside the 6 s of the undo) is ended at the next start: only files marked removed, with no part still in the session
{
  const freed = [], free = async n => { if (n === "stuck.mzML") throw Error("in use"); freed.push(n); };
  const nb = { session: [{ file: "a.mzML" }, { file: "m.mzML#MS1" }],
    ui: { files: [{ file: "a.mzML" }, { file: "b.mzML", gone: true }, { file: "m.mzML#MS2", gone: true }, { file: "stuck.mzML", gone: true }, { file: "old.mzML", gone: true }, null] } };
  const locks = Object.getOwnPropertyDescriptor(globalThis, "navigator");
  try {
    Object.defineProperty(globalThis, "navigator", { value: {}, configurable: true });      // no Web Locks
    assert.deepEqual(await endRemovals(nb, ["a.mzML", "b.mzML", "m.mzML", "stuck.mzML", "new.mzML"], free), ["b.mzML"]);
    assert.deepEqual(freed, ["b.mzML"]);
    // another tab still offers the undo of b: its copy stays
    const asked = [], held = { request: async (name, opt, fn) => { asked.push([name, opt.ifAvailable]); return fn(null); } };
    Object.defineProperty(globalThis, "navigator", { value: { locks: held }, configurable: true });
    assert.deepEqual(await endRemovals(nb, ["a.mzML", "b.mzML"], free), []);
    assert.deepEqual(asked, [["mzlab-undo:b.mzML", true]]);
    // a notebook with no list of files
    for (const none of [{}, { ui: null, session: null }, { ui: { files: "x" } }]) assert.deepEqual(await endRemovals(none, ["a.mzML"], free), []);
  } finally { if (locks) Object.defineProperty(globalThis, "navigator", locks); else delete globalThis.navigator; }
}
// a run with only detector traces has no resolution: it goes with a high-resolution file, and asks the engine nothing
{
  const e = { "fid.mzML": { kind: "analog", hr: false }, "uv.mzML": { kind: "pda", hr: false }, "high.mzML": { kind: "full", hr: true }, "low.mzML": { kind: "full", hr: false } };
  const mixes = (...names) => mixesResolutions(() => assert.fail("no request"), names, () => true, n => e[n]);
  assert.equal(await mixes("fid.mzML", "high.mzML", "uv.mzML"), false);
  assert.equal(await mixes("low.mzML", "fid.mzML", "high.mzML"), true);
}
console.log("ok");
