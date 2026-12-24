// The file control of the Flow parent card on the site: open_file(bytes) of the molkit .wasm, then parent({"spec": "molfile:" + text}) of the
// same .wasm (wasm-bindgen --target nodejs); prints the card. See tests/test_parent_file_wasm.py.
// usage: node parent_file_wasm_node.js <pkg dir> <structure file>
const fs = require("fs");
const path = require("path");
const molkit = require(path.join(process.argv[2], "mzlab_mol_wasm.js"));
try {
  const opened = JSON.parse(molkit.open_file(fs.readFileSync(process.argv[3])));
  process.stdout.write(molkit.parent(JSON.stringify({ spec: "molfile:" + opened.text })) + "\n");
} catch (e) {
  process.stderr.write(String(e));
  process.exit(1);
}
