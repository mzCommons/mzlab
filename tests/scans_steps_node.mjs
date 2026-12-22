// The spectrum with a background (`bgRoute` of rust-scans.js) with a fake worker: an empty answer (a high-resolution profile level whose spacing the
// index does not hold) makes the page read the steps of each file once, then ask again; an answer at once asks nothing more.
import assert from "node:assert/strict";
import { scanRoutes } from "../mzlab/web/rust-scans.js";

const slots = { 0: { idx: true, blob: "A" }, 1: { idx: true, blob: "B" } };
const ask = async (bgk, needs) => {
  const log = [], read = new Set();
  const rpc = async m => {
    log.push(m.op + ":" + m.slot + (m.blob || ""));
    if (m.op === "mzmlroute") { assert.equal(m.path, "steps"); read.add(m.slot); return { info: "" }; }
    return { info: needs.every(k => read.has(k)) ? "{}" : "" };
  };
  const r = await scanRoutes({ slots, rpc, stats: { rust: 0 } }, 0, "/api/spectrum", new URLSearchParams("bgk=" + bgk), "?bgk=" + bgk);
  return { r, log };
};

assert.deepEqual(await ask(1, []), { r: { text: "{}" }, log: ["specbg:0"] });
assert.deepEqual(await ask(1, [0, 1]), { r: { text: "{}" }, log: ["specbg:0", "mzmlroute:0A", "mzmlroute:1B", "specbg:0"] });
assert.deepEqual(await ask(0, [0]), { r: { text: "{}" }, log: ["specbg:0", "mzmlroute:0A", "specbg:0"] });
assert.deepEqual(await ask(1, [7]), { r: null, log: ["specbg:0", "mzmlroute:0A", "mzmlroute:1B", "specbg:0"] });
console.log("ok");
