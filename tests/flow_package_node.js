// One operation of `flow_package` of the flowpkg .wasm (wasm-bindgen --target nodejs), its bytes in a file; see tests/test_flow_package_wasm.py.
// usage: node flow_package_node.js <flowpkg pkg dir> <write|read|info|long> <params json> <body file> <out file>
const fs = require("fs");
const path = require("path");
const [dir, op, params, body, out] = process.argv.slice(2);
const tab = require(path.join(dir, "mzlab_feat_wasm.js"));
fs.writeFileSync(out, tab.flow_package(op, params, new Uint8Array(fs.readFileSync(body))));
