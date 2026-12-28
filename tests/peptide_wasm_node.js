// Prints peptide(request) of the `peptide` .wasm (wasm-bindgen --target nodejs); see tests/test_peptide_wasm.py. An error: its JSON on stderr, exit 1.
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_peptide_wasm.js"));
try { process.stdout.write(w.peptide(process.argv[3])); } catch (e) { process.stderr.write(String(e)); process.exit(1); }
