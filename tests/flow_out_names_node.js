// The file names of the Flow runners of the page on a cache hit: the text was kept by a step of another name, or by a page that named the file otherwise. Runs the real flow-live-jobs.js,
// flow-web-fbmn.js and flow-web-semi.js over a mock of the page and prints {step: [names given to the page], kept: [names written in OPFS]}; see tests/test_flow_out_names.py.
// usage: node flow_out_names_node.js <repo root>
const fs = require("fs");
const path = require("path");
const root = process.argv[2], disk = new Map(), written = [];
const enc = s => new TextEncoder().encode(s);
const pool = { fs: { exists: async p => disk.has(p) || p.endsWith(".mzfeat"), read: async p => disk.get(p), write: async (p, b) => { disk.set(p, b); }, remove: async p => { disk.delete(p); } } };
globalThis.window = globalThis;
globalThis.FLOW = {
  defaults: () => ({}), stepOf: () => ({}), refs: (i, port) => (i.in[port] ? [i.in[port]] : []), message: m => m.key,
  runners: { web: { kit: { getPool: async () => pool } } },
  webMsn: { keep: async name => { written.push(name); } },
  webIdent: { textOf: async () => ({ name: "in", text: "x" }) },
};
for (const f of ["flow-web-tp.js", "flow-live-jobs.js", "flow-web-fbmn.js", "flow-web-semi.js"]) new Function(fs.readFileSync(path.join(root, "flow/lazy", f), "utf8")).call(globalThis);
const F = globalThis.FLOW, J = F.liveJobs;
const session = steps => ({ files: new Map(), notes: new Map(), S: { reg: {} }, inst: id => steps.find(s => s.id === id), tableKey: () => "table", call: async () => {} });
const spec = { instance: "", item: null, key: "plan" };
/** what `run` gives the page when `kept` is what the cache holds under every key it asks @param {any} inst @param {any} run @param {any} kept */
const hit = async (inst, run, kept) => {
  const x = session([inst, { id: "al", step: "features.align@1", in: {} }]), read = pool.fs.read, exists = pool.fs.exists;
  pool.fs.exists = async () => true; pool.fs.read = async () => enc(JSON.stringify(kept));
  try { await run(x, { ...spec, instance: inst.id }, inst); } finally { pool.fs.read = read; pool.fs.exists = exists; }
  return Object.fromEntries([...x.files].map(([k, f]) => [k, f.name]));
};
(async () => {
  const out = {};
  const scheme = { id: "sch", step: "tp.scheme@1", in: {} };
  const arc = { name: "other.csv", text: "a", bundle: { figure: "<svg/>" } };
  F.webTp.post = async () => null;
  out.partial = await hit(scheme, J["tp.scheme"], arc);
  arc.bundle.evidence = "{}";
  out.scheme = await hit(scheme, J["tp.scheme"], arc);
  out.filter = await hit({ id: "flt", step: "tp.filter@2", in: {} }, J["tp.filter"], { name: "other.filtri.json", text: "{}" });
  out.dig = await hit({ id: "lr", step: "tp.dig_lr@1", in: {} }, J["tp.dig_lr"], { name: "lr.dig.json", text: "{}" });
  J.tableOf = async () => ({ key: "table", read: async () => new Uint8Array() });
  out.fbmn = await hit({ id: "fb", step: "export.fbmn_bundle@1", in: { table: "al.table", spectra: "ms2.spectra" } }, F.webFbmn.run, { name: "old.quant.csv", text: "q", bundle: { quant: "q", mgf: "m", pairs: "p" } });
  out.semi = await hit({ id: "est", step: "quant.semi_estimate@1", in: { table: "al.table", standards: "file:s.csv" } }, F.webSemi.run, { name: "old.semi.csv", text: "c", bundle: { csv: "c", model: "{}" } });
  await J.remember(pool, "k", { name: "first.union.json", text: "{}" });
  out.second = (await J.recall(pool, "k", "two.union")).name;
  out.asKept = (await J.recall(pool, "k")).name;
  process.stdout.write(JSON.stringify({ ...out, kept: written }));
})().catch(e => { process.stderr.write(String(e && e.stack || e)); process.exit(1); });
