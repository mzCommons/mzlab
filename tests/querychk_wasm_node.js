// `node tests/querychk_wasm_node.js PKG REQUEST_JSON`: the answer of the lazy .wasm `querychk` on stdout (exit 0), or its error JSON on stderr (exit 1).
const [dir, request] = process.argv.slice(2);
const { query_checks } = require(dir + '/mzlab_spectrum_wasm.js');
try { process.stdout.write(query_checks(request)); } catch (x) { process.stderr.write(String(x)); process.exit(1); }
