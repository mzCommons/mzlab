// Prints the bp4nta/1 text (or its CSV) the browser makes with `bp4nta_sheet` of the `flowtab` .wasm (wasm-bindgen --target nodejs); see tests/test_bp4nta_wasm.py.
// Prints `ERROR ...` when the engine refuses. usage: node bp4nta_wasm_node.js <flowtab pkg dir> <record> <pfas|-> <notes|-> <min_fragments> <json|csv>
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_feat_wasm.js"));
const bytes = p => (p === "-" ? new Uint8Array(0) : new Uint8Array(fs.readFileSync(p)));
try {
  process.stdout.write(w.bp4nta_sheet(bytes(process.argv[3]), bytes(process.argv[4]), bytes(process.argv[5]), Number(process.argv[6]), process.argv[7] === "csv"));
} catch (e) { process.stdout.write("ERROR " + String(e)); }
