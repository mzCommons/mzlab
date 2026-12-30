// Prints the answer of flow_kinetics of the flowcal .wasm (wasm-bindgen --target nodejs) from fits made in shares, as the page makes them (F.webQuant.shares); see tests/test_flowkin_wasm.py.
// usage: node flowkin_node.js <pkg dir> <params json> <parts> <areas.csv> <samples.json> [<uv.csv>]
const fs = require("fs");
const path = require("path");
const [pkg, params, parts, ...files] = process.argv.slice(2);
const w = require(path.join(pkg, "mzlab_flowcal_wasm.js"));
globalThis.FLOW = {};
require(path.join(__dirname, "..", "flow", "lazy", "flow-web-quant.js"));
const [areas, samples, uv] = [0, 1, 2].map(k => (files[k] ? fs.readFileSync(files[k]) : new Uint8Array(0)));
const cut = globalThis.FLOW.webQuant.shares(w.flow_kinetics_needed(params, areas, samples, uv), Number(parts));
if (cut.length > Number(parts)) throw new Error(cut.length + " shares");
process.stdout.write(w.flow_kinetics(params, areas, samples, uv, cut.map(share => w.flow_kinetics_fit(params, share))));
