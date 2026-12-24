// The two exports of the flowmethods .wasm (wasm-bindgen --target nodejs); see tests/test_flow_methods_wasm.py.
// usage: node flow_methods_node.js <flowmethods pkg dir> <run-report/2 file> <samples/1 file or ""> <step/1 list file> <tptab/1 file or ""> <out .xlsx> <out .json>
const fs = require("fs");
const path = require("path");
const [dir, run, samples, registry, products, sheet, tables] = process.argv.slice(2);
const mod = require(path.join(dir, "mzlab_feat_wasm.js"));
const empty = new Uint8Array();
const of = [fs.readFileSync(run), samples ? fs.readFileSync(samples) : empty, fs.readFileSync(registry), products ? fs.readFileSync(products) : empty];
fs.writeFileSync(sheet, mod.flow_methods_sheet(...of));
fs.writeFileSync(tables, mod.flow_methods_tables(...of));
