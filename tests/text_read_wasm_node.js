// Prints read(request) of the textread .wasm (wasm-bindgen --target nodejs); see tests/test_text_read_wasm.py. An error: its JSON on stderr, exit 1.
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_search_wasm.js"));
try { process.stdout.write(w.read(process.argv[3])); } catch (e) { process.stderr.write(String(e)); process.exit(1); }
