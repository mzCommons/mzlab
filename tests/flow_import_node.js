// One operation of `flow_import` of the import .wasm (wasm-bindgen --target nodejs), its bytes in a file; see tests/test_flow_import_wasm.py.
// usage: node flow_import_node.js <import pkg dir> <report|folder> <polarity> <body file> <out file>
const fs = require("fs");
const path = require("path");
const [dir, op, polarity, body, out] = process.argv.slice(2);
const lib = require(path.join(dir, "mzlab_feat_import_wasm.js"));
fs.writeFileSync(out, lib.flow_import(op, polarity, new Uint8Array(fs.readFileSync(body))));
