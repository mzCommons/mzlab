// One operation of `flow_package` of the flowpkg .wasm (wasm-bindgen --target nodejs), its bytes in a file; see tests/test_flow_package_wasm.py.
// `save` takes the attribution table from the table .wasm, as the worker of the page does.
// usage: node flow_package_node.js <flowpkg pkg dir> <save|write|read|info|long> <params json> <body file> <out file> [table pkg dir]
const fs = require("fs");
const path = require("path");
const [dir, op, params, body, out, tables] = process.argv.slice(2);
const tab = require(path.join(dir, "mzlab_feat_wasm.js"));
const bytes = new Uint8Array(fs.readFileSync(body));
const attrib = (t, samples, request) => require(path.join(tables, "mzlab_feat_table_wasm.js")).table_attrib((_, off, len) => t.subarray(off, off + len), t.length, samples, request);
fs.writeFileSync(out, op === "save" ? tab.flow_package_save(bytes, attrib) : tab.flow_package(op, params, bytes));
