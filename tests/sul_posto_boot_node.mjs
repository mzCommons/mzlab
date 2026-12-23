// The start after a reload removes the index of a file read in place, also while the worker of the page just left still holds it (rust-sul-posto.js boot).
import assert from "node:assert/strict";
import { createSulPosto } from "../mzlab/web/rust-sul-posto.js";

const boot = async (/** @type {number} */ held) => {
  const idx = new Map([["a.mzML.mzidx", 9], ["a.mzML.sul", 0], ["b.mzML.mzidx", 9]]), said = [];
  let left = held;
  const remove = async (_k, n) => !(n === "a.mzML.mzidx" && left-- > 0) && idx.delete(n);
  const ARCH = {
    BIG: 1, list: async () => [...idx.keys()].map(name => ({ name })), get: async (k, n) => (k === "idx" && idx.has(n) ? {} : null), remove,
    removeHeld: async (k, n) => { for (let i = 0; i < 10; i++) if (await remove(k, n) || !idx.has(n)) return; },
  };
  const safe = async f => { try { return await f(); } catch (_) { return undefined; } };
  await createSulPosto({ ARCH, tilesDrop: async () => {}, post: m => said.push(m.params.name), safe }).boot();
  return { left: [...idx.keys()], said };
};
for (const held of [0, 3]) assert.deepEqual(await boot(held), { left: ["b.mzML.mzidx"], said: ["a.mzML"] }, `held ${held} times`);
// held for longer: the marker stays with the index, so the next start removes both
assert.deepEqual((await boot(99)).left, ["a.mzML.mzidx", "a.mzML.sul", "b.mzML.mzidx"]);
console.log("ok");
