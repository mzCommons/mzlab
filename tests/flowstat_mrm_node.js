// Writes the .mzfeat the browser makes for features.mrm: flow_mrm of the flowstat .wasm over the mzML files read by blocks as the page reads them (wasm-bindgen --target nodejs);
// see tests/test_flowstat_mrm_wasm.py. Prints the warnings. usage: node flowstat_mrm_node.js <flowstat pkg dir> <params json> <out.mzfeat> <file.mzML>...
const fs = require("fs");
const path = require("path");
const tab = require(path.join(process.argv[2], "mzlab_feat_wasm.js"));
const files = process.argv.slice(5);
const bytes = files.map(f => fs.readFileSync(f));
const manifest = JSON.stringify(files.map((f, i) => ({ name: path.basename(f), len: bytes[i].length })));
try {
  const r = tab.flow_mrm(process.argv[3], manifest, (k, at, n) => new Uint8Array(bytes[k].subarray(at, at + n)), 0);
  fs.writeFileSync(process.argv[4], r.take_bytes());
  process.stdout.write(r.warnings());
  r.free();
} catch (e) {
  // the engine's error/1 text, so a test can compare its key with the CLI's
  process.stderr.write(String(e));
  process.exit(1);
}
