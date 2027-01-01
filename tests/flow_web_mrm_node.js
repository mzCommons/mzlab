// Runs features.mrm of flow/lazy/flow-web-transitions.js against a mock of the page and prints what it asked of the worker as JSON; see tests/test_flow_web_mrm_js.py.
// usage: node flow_web_mrm_node.js <repo root> <ERR<json> | table bytes as comma-separated numbers> <warnings json> <names of the files open in Data, comma-separated>
const fs = require("fs");
const path = require("path");
const [root, answer, warnings, open] = process.argv.slice(2);
const realPool = require("./real_pool.js");
const log = { asked: [], calls: [], written: [], held: null, freed: 0, converted: [], dropped: [] };
const flowtab = {
  flow_mrm: (params, manifest, read, budgetMb) => {
    log.asked.push({ params: JSON.parse(params), manifest: JSON.parse(manifest), blobs: read.map(b => b.size), budgetMb });
    if (answer.startsWith("ERR")) throw answer.slice(3);
    return { take_bytes: () => new Uint8Array(answer.split(",").map(Number)), warnings: () => warnings, free: () => { log.freed++; } };
  },
};
const pool = realPool(root, flowtab);   // the real `ident` and the real op of feat-worker.js over a mock of the .wasm
const opfs = new Map(), kept = new Map();
pool.fs = { write: async (k, b) => { opfs.set(k, b); log.written.push({ path: k, bytes: Array.from(b) }); } };
// a name of the list that starts with "*" is a sample of a vendor file: its mzML is written on request (7 bytes more, in `conv/NAME`), "!" refuses to be written
const names = open.split(",").map(n => n.replace(/^[*!]/, "")), vendor = n => open.split(",").find(o => /^[*!]/.test(o) && o.slice(1) === n);
globalThis.window = {
  MZLAB_RUST: {
    blobOf: name => (names.includes(name) ? { size: name.length } : null), isNative: name => !!vendor(name),
    nativeToMzml: async name => {
      if (vendor(name)[0] === "!") throw Object.assign(new Error("cut"), { json: { error_key: "err.file.truncated", params: { file: name } } });
      log.converted.push(name);
      return { size: name.length + 7, name: "conv/" + name };
    },
    nativeDrop: async mzml => { log.dropped.push(mzml.name); },
  },
};
globalThis.FLOW = {
  inData: name => name,      // flow-fix.js maps a name of the disk to the one in Data; here they are the same
  defaults: () => ({ snr: 10, fill: true }), stepOf: () => ({}), refs: () => ["file:a.mzML", "file:bb.mzML"], message: e => "[" + e.key + "]",
  runners: { web: { kit: { getPool: async () => pool } } },
  liveJobs: {
    job: () => "job", sha: async s => "sha:" + s, has: async (p, k) => opfs.has(k), DIR: "d/", LATEST: "latest", readBudget: () => 256,
    recall: async (p, k) => kept.get(k) || null, remember: async (p, k, r) => { kept.set(k, r); }, detached: async (x, spec, inst, fn) => fn(), holdRead: async (x, spec, e) => { log.held = { key: e.key, params: e.params }; },
  },
};
new Function(fs.readFileSync(path.join(root, "flow/lazy/flow-web-transitions.js"), "utf8")).call(globalThis);
const x = { notes: new Map(), S: { reg: {} }, call: async (n, a) => { log.calls.push([n, a.by || (a.result && a.result.warnings) || null]); } };
(async () => {
  const run = () => globalThis.FLOW.webTransitions.mrm(x, { key: "spec" }, { id: "m", params: { snr: 5 } });
  await run(); log.first = log.calls; log.note = x.notes.get("m") || null; log.calls = []; x.notes.clear();
  await run(); log.noteAgain = x.notes.get("m") || null;
  process.stdout.write(JSON.stringify(log));
})();
