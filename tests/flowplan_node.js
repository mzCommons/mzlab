// Prints flow_auto of the flowplan .wasm (wasm-bindgen --target nodejs); see tests/test_flowplan_wasm.py.
// usage: node flowplan_node.js <pkg dir> <job json: {"files":[{"path","info"}],"preset","libraries","sets","steps"}>
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_flowplan_wasm.js"));
const job = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
const facts = job.files.map(f => JSON.parse(w.flow_facts(path.basename(f.path), /\.mzml$/i.test(f.path) ? "mzml" : "raw", fs.statSync(f.path).size, fs.readFileSync(f.info))));
process.stdout.write(w.flow_auto(JSON.stringify(facts), job.preset, JSON.stringify(job.libraries || []), (job.sets || []).join("\n"), fs.readFileSync(job.steps, "utf8")));
