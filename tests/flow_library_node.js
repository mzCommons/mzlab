// `flow_library_revision` of the attributio .wasm (wasm-bindgen --target nodejs) on a packed buffer; see tests/test_flow_library_wasm.py.
// usage: node flow_library_node.js <pkg dir> <body file> <out file>
const fs = require("fs");
const path = require("path");
const [dir, body, out] = process.argv.slice(2);
const wasm = require(path.join(dir, "mzlab_attributio_wasm.js"));
fs.writeFileSync(out, wasm.flow_library_revision(new Uint8Array(fs.readFileSync(body))));
let refused = null;
try { wasm.flow_library_revision(new Uint8Array([1, 2, 3])); } catch (e) { refused = JSON.parse(e.message || e); }
if (!refused || refused.error_key !== "err.flow.json") throw new Error("a damaged buffer must be refused");
