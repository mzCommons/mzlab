// Runs flow/lazy/flow-web-tptable.js (the page runner of tp.suspects) against a mock of the page and prints what it asked of the worker as JSON;
// see tests/test_flow_web_tptable_js.py. usage: node flow_web_tptable_node.js <repo root> <ERR<json> | table bytes as comma-separated numbers>
const fs = require("fs");
const path = require("path");
const root = process.argv[2], answer = process.argv[3];
const realPool = require("./real_pool.js");
const log = { ident: [], files: {}, calls: [], written: [], tableOf: null };
const interp = { flow_suspects: (params, hyp) => { log.ident.push({ params: JSON.parse(params), hypotheses: new TextDecoder().decode(hyp) }); if (answer.startsWith("ERR")) throw answer.slice(3); return new Uint8Array(answer.split(",").map(Number)); } };
const pool = realPool(root, null, interp);   // the real `ident` and the real op of feat-worker.js over a mock of the .wasm
const opfs = new Map();
pool.fs = { exists: async k => opfs.has(k), write: async (k, b) => { opfs.set(k, b); log.written.push({ path: k, bytes: Array.from(b) }); }, read: async k => opfs.get(k) };
globalThis.FLOW = {
  defaults: () => ({ rt_win: 1 }), stepOf: () => ({}), refs: () => ["gen.hypotheses"],
  runners: { web: { kit: { getPool: async () => pool } } },
  liveJobs: { job: () => "job", sha: async s => "sha:" + s, has: (p, k) => p.fs.exists(k), DIR: "d/", detached: async (x, spec, inst, fn) => fn() },
};
new Function(fs.readFileSync(path.join(root, "flow/lazy/flow-web-tptable.js"), "utf8")).call(globalThis);
const x = { files: new Map([["gen", { id: "gen", name: "gen.json", text: "{HYP}" }]]), S: { reg: {} }, call: async n => { log.calls.push(n); } };
(async () => {
  let error = null;
  const run = () => globalThis.FLOW.webTpTable.run(x, { key: "spec" }, { id: "sus", params: { rt: 4.5 } });
  try { await run(); log.first = [...log.calls]; log.calls = []; await run(); } catch (e) { error = { key: e.key || null, message: String(e.message || e), params: e.params || null }; }
  log.files = Object.fromEntries([...x.files].map(([k, v]) => [k, v]));
  process.stdout.write(JSON.stringify({ ...log, error }));
})();
