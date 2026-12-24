// The two exports of the flowmethods .wasm (wasm-bindgen --target nodejs); see tests/test_flow_methods_wasm.py.
// usage: node flow_methods_node.js <flowmethods pkg dir> <run-report/2 file> <samples/1 file or ""> <step/1 list file> <out .xlsx> <out .json>
const fs = require("fs");
const path = require("path");
const [dir, run, samples, registry, sheet, tables] = process.argv.slice(2);
const mod = require(path.join(dir, "mzlab_feat_wasm.js"));
const of = [fs.readFileSync(run), samples ? fs.readFileSync(samples) : new Uint8Array(), fs.readFileSync(registry)];
fs.writeFileSync(sheet, mod.flow_methods_sheet(...of));
fs.writeFileSync(tables, mod.flow_methods_tables(...of));
