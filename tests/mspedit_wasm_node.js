// Runs `MspEditor` of the library .wasm (mzlab-lib-wasm, wasm-bindgen --target nodejs) on an MSP file; prints {s: document, msp: file} or {e: error text}; see tests/test_mspedit_wasm.py.
// usage: node mspedit_wasm_node.js <pkg dir> <plan.json file> <library file>
const fs = require("fs");
const path = require("path");
const { MspEditor } = require(path.join(process.argv[2], "mzlab_lib_wasm.js"));
let out;
try {
  const f = new MspEditor(process.argv[4], fs.readFileSync(process.argv[4]));
  out = { s: f.run(fs.readFileSync(process.argv[3], "utf8")), msp: f.text() };
} catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));
