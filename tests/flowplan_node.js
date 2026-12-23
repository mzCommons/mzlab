// Prints flow_auto of the flowplan .wasm (wasm-bindgen --target nodejs); see tests/test_flowplan_wasm.py.
// usage: node flowplan_node.js <pkg dir> <job json: {"files":[{"path","info"}],"preset","libraries","sets","steps"}>
// a file with "role" has that role, as the user chooses it in the page
// with "tp": {query, candidates, adduct, max, confirmed} it prints flow_auto_tp (the module `flowtp`, built with --features tp)
// with "tp" and "batch" it is `FlowBatch.with_tp`; "batch": {"show": "groups"} prints the groups as they run (plan, samples, parent)
// "batch": {"own": [{"k", "plan": path, "samples": path?}]} gives those groups the plan of the user first, as the page does with a plan changed on the canvas
// with "batch": {"budget_mb","workers","passes": null | [pass, ...],"written"} it prints the document of FlowBatch: before the start, or after its groups took the passes in order
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_flowplan_wasm.js"));
const job = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
const facts = job.files.map(f => ({ ...JSON.parse(w.flow_facts(path.basename(f.path), /\.mzml$/i.test(f.path) ? "mzml" : "raw", fs.statSync(f.path).size, fs.readFileSync(f.info))), ...(f.role && { role: f.role }) }));
const inputs = [JSON.stringify(facts), job.preset, JSON.stringify(job.libraries || []), (job.sets || []).join("\n"), fs.readFileSync(job.steps, "utf8")];
const batch = () => {
  const q = job.batch, passes = [...(q.passes || [])];
  const b = job.tp ? w.FlowBatch.with_tp(...inputs, "[]", JSON.stringify(job.tp)) : new w.FlowBatch(...inputs, "[]");
  for (const o of q.own || []) b.use_plan(o.k, fs.readFileSync(o.plan, "utf8"), o.samples && fs.readFileSync(o.samples, "utf8"));
  if (q.show === "groups") return JSON.stringify(Array.from({ length: b.groups() }, (_, k) => JSON.parse(b.group(k))));
  for (let k = 0; q.passes && k < b.groups(); k++) if (b.begin(k)) while (b.report(k, JSON.stringify(passes.shift())));
  return b.document(q.budget_mb, q.workers, (q.written || []).join("\n"));
};
process.stdout.write(job.batch ? batch() : job.tp ? w.flow_auto_tp(...inputs, JSON.stringify(job.tp)) : w.flow_auto(...inputs));
