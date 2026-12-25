// Runs `iso_fit` of the isotope .wasm (mzlab-spectrum-wasm, wasm-bindgen --target nodejs) on one request and prints {s: text} or {e: error text}; see tests/test_iso_fit_wasm.py.
// With `"format":"xlsx"` it runs `iso_fit_bytes` and prints {b: the workbook in hex}.
// usage: node isofit_wasm_node.js <pkg dir> <request.json file>
const fs = require("fs");
const path = require("path");
const { iso_fit, iso_fit_bytes } = require(path.join(process.argv[2], "mzlab_spectrum_wasm.js"));
const req = fs.readFileSync(process.argv[3], "utf8");
let out;
try { out = /"format":"xlsx"/.test(req) ? { b: Buffer.from(iso_fit_bytes(req)).toString("hex") } : { s: iso_fit(req) }; } catch (x) { out = { e: String(x) }; }
process.stdout.write(JSON.stringify(out));
