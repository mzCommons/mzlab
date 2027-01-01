// What flow/lazy/flow-web-fragscan.js asks the engine for and writes. usage: node flow_fragscan_node.js <case>
// `run` runs the step on two open files with a fetch that answers like the route `api/rawms2?op=parent` and prints {asked, calls, doc}; `reference`, `otherstep` and `closed` print what a plan with a
// reference run, a reference that another step makes or an unopened file does; `card` draws the document into a stub of the page and prints the text of every node. See tests/test_flow_fragscan_web.py.
const fs = require("fs"), path = require("path");
const ANSWER = (n) => JSON.stringify({ op: "parent", parent: 236.12812, ions: [171.1, 193.0, 211.1], control: { offsets: [0.0123], groups_found: [0, 1], groups: [[], [[250.1, 5.0]]], mean: 0.5, max: 1 }, summary: { n_scans: 40 + n, n_groups_found: 1 }, rows: [{ scan: 7, rt: 5.1, precursor_mz: 250.1234, delta: 13.9953, n_scans: 6, n_found: 4, n_kept: 2, n_shifted: 1, log10_p: -9.3 }] });
const node = (tag, props = {}, ...kids) => ({ tag, ...props, kids: kids.flat(), append(...k) { this.kids.push(...k); }, querySelector(t) { return this.kids.find(k => k.tag === t) ? Object.assign(this.kids.find(k => k.tag === t), { style: {} }) : null; }, replaceChildren(...k) { this.kids = k; }, dataset: {} });
globalThis.window = globalThis;
globalThis.document = { addEventListener() {}, querySelectorAll: () => [] };
const calls = [], asked = [];
const F = globalThis.FLOW = {
  refs: (inst, port) => [].concat((inst.in || {})[port] || []),
  defaults: () => ({ alpha: 1e-6, min_rel: 2 }), stepOf: () => ({}), fileOf: f => f.name, diskOf: n => n,
  instanceOf: (plan, id) => plan.steps.find(i => i.id === id),
  runners: { web: { kit: { getPool: async () => ({}) } } }, webMsn: { keep: async () => {} }, webTp: { parentIon: async () => 236.12812, tableOf: async () => (process.argv[2] === "notable" ? null : { bytes: new Uint8Array([1]), key: "k1" }), msnIons: async () => "100.5,120.25,130.75" },
  liveJobs: { job: s => s.job, sha: async s => s, recall: async () => null, remember: async () => {}, detached: async (x, spec, inst, fn) => { await fn(); return {}; } },
  el: node, drawTable: (host, t) => host.append(node("table", { head: t.head, rows: t.rows })),
};
globalThis.E = { files: [{ name: "a.mzML" }, { name: "b.mzML" }] };
globalThis.fetch = async url => { asked.push(String(url)); if (/op=union/.test(String(url))) return new Response(JSON.stringify({ op: "union", n_files: 2, min_files: 2, control: { offsets: [0.0123], groups_found: [0, 1], in_files: [0, 1], mean: 0.5, max: 1 }, summary: { n_groups: 1, n_in_files: 1 }, rows: [{ rt: 5.1, precursor_mz: 250.1234, delta: 13.9953, n_files: 2, files: [0, 1], log10_p: -9.3 }] }));
  if (/op=seen/.test(String(url))) return new Response(JSON.stringify({ op: "seen", rows: [[200.1234, 5.1], [300.5, 7.25]], summary: { n_seen: 2 } }));
  return new Response(process.argv[2] === "refused" ? '{"error_key":"err.raw.ms2.param","params":{"name":"ions","value":""}}' : ANSWER(asked.length)); };
new Function(fs.readFileSync(path.join(__dirname, "..", "flow/lazy/flow-web-fragscan.js"), "utf8")).call(globalThis);
const M = F.webFragscan, text = n => [n.text, ...(n.kids || []).map(k => (typeof k === "string" ? k : text(k)))].filter(Boolean).join(" | ");
const step = (inst) => ({ S: { reg: {} }, plan: { steps: [inst] }, files: new Map(), errors: new Map(), call: async (name, a) => { calls.push([name, a.by || ""]); return {}; } });
const inst = (ins, ions = "171.1,193.0,211.1") => ({ id: "fs", step: "tp.fragscan@1", in: ins, params: { ions } });
(async () => {
  const which = process.argv[2];
  if (which === "run") {
    const x = step(inst({ source: ["file:a.mzML", "file:b.mzML"], parent: "file:p.json" }));
    await M.run(x, { job: { instance: "fs", item: "" }, key: "k" }, inst({ source: ["file:a.mzML", "file:b.mzML"], parent: "file:p.json" }));
    process.stdout.write(JSON.stringify({ asked, calls, doc: JSON.parse(x.files.get("fs").text), name: x.files.get("fs").name }));
  } else if (which === "reference") {
    const i = inst({ source: ["file:a.mzML"], parent: "file:p.json", reference: "file:b.mzML" });
    await M.run(step(i), { job: { instance: "fs", item: "" }, key: "k" }, i);
    process.stdout.write(JSON.stringify({ asked, calls }));
  } else if (which === "table" || which === "notable" || which === "tablewritten") {
    const i = inst({ source: ["file:a.mzML"], parent: "file:p.json", table: "lnk.tp" }, which === "tablewritten" ? "171.1,193.0,211.1" : "");
    await M.run(step(i), { job: { instance: "fs", item: "" }, key: "k" }, i);
    process.stdout.write(JSON.stringify({ asked, calls }));
  } else if (which === "otherstep") {
    const i = inst({ source: ["file:a.mzML"], parent: "file:p.json", reference: "idx.index" });
    await M.run(step(i), { job: { instance: "fs", item: "" }, key: "k" }, i);
    process.stdout.write(JSON.stringify({ asked, calls }));
  } else if (which === "refused") {
    const i = inst({ source: ["file:a.mzML"], parent: "file:p.json" });
    try { await M.run(step(i), { job: { instance: "fs", item: "" }, key: "k" }, i); process.stdout.write(JSON.stringify({ error: null })); } catch (e) { process.stdout.write(JSON.stringify({ error: e.key, params: e.params })); }
  } else if (which === "closed") {
    const i = inst({ source: ["file:z.mzML"], parent: "file:p.json" });
    try { await M.run(step(i), { job: { instance: "fs", item: "" }, key: "k" }, i); process.stdout.write(JSON.stringify({ error: null })); } catch (e) { process.stdout.write(JSON.stringify({ error: e.key, params: e.params, asked })); }
  } else {
    const host = node("div"), union = { op: "union", n_files: 2, min_files: 2, control: { mean: 0.5, max: 1 }, summary: { n_groups: 1, n_in_files: 1 }, rows: [{ rt: 5.1, precursor_mz: 250.1234, delta: 13.9953, n_files: 2, files: [0, 1], log10_p: -9.3 }] };
    const doc = JSON.parse(M.documentOf(236.12812, "171.1,193.0,211.1", {}, [{ name: "a.mzML", answer: JSON.parse(ANSWER(1)) }, { name: "b.mzML", answer: JSON.parse(ANSWER(2)) }], union));
    M.draw(doc, host);
    process.stdout.write(JSON.stringify({ text: text(host), table: host.kids.find(k => k.tag === "table"), tables: host.kids.filter(k => k.tag === "table") }));
  }
})();
