// Prints the pfas/1 text the browser makes: flow_pfas_features, flow_pfas_ms2 for each file (read by blocks) and flow_pfas_join of the `formula` .wasm (what rust-pfas.js does;
// wasm-bindgen --target nodejs); see tests/test_pfas_wasm.py. Prints `ERROR ...` when the engine refuses.
// usage: node pfas_wasm_node.js <formula pkg dir> <params json> <table.csv> <file.mzML>...
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_feat_wasm.js"));
const [params, csv, files] = [process.argv[3], new Uint8Array(fs.readFileSync(process.argv[4])), process.argv.slice(5)];
try {
  const feats = w.flow_pfas_features(params, csv);
  const rows = files.map(f => {
    const file = fs.readFileSync(f);
    return w.flow_pfas_ms2(params, csv, path.basename(f), (k, at, n) => new Uint8Array(file.subarray(at, at + n)), file.length, 0);
  });
  process.stdout.write(w.flow_pfas_join(params, csv, feats, rows.join("\n"), rows.length));
} catch (e) { process.stdout.write("ERROR " + String(e)); }
