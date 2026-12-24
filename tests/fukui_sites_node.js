// Prints the fukui-sites/1 (or its table) the browser makes: fukui_sites of the interp .wasm over a sites/1 and the reatt/1 of the same parent
// (wasm-bindgen --target nodejs); see tests/test_fukui_sites_wasm.py. usage: node fukui_sites_node.js <interp pkg dir> <sites.json> <reatt.json> [csv]
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_feat_wasm.js"));
const read = (p) => fs.readFileSync(p, "utf8");
try {
  process.stdout.write(w.fukui_sites(read(process.argv[3]), read(process.argv[4]), process.argv[5] === "csv"));
} catch (e) {
  process.stderr.write(typeof e === "string" ? e : JSON.stringify(e));
  process.exit(1);
}
