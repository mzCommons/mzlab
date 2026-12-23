// `flow_report_map` of the flowemerging .wasm (wasm-bindgen --target nodejs); see tests/test_flow_emerging_wasm.py.
// usage: node flow_emerging_node.js <flowemerging pkg dir> <request file> <out file>
const fs = require("fs");
const path = require("path");
const [dir, request, out] = process.argv.slice(2);
const mod = require(path.join(dir, "mzlab_feat_wasm.js"));
fs.writeFileSync(out, mod.flow_report_map(fs.readFileSync(request, "utf8")));
