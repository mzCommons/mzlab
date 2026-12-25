// `node tests/ms2annot_wasm_node.js PKG REQUEST_JSON`: the answer of the lazy .wasm `ms2annot` on stdout (exit 0), or its error JSON on stderr (exit 1).
const [dir, request] = process.argv.slice(2);
const { ms2_annotate } = require(dir + '/mzlab_spectrum_wasm.js');
try { process.stdout.write(ms2_annotate(request)); } catch (x) { process.stderr.write(String(x)); process.exit(1); }
