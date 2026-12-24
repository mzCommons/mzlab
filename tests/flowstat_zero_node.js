// Prints the stat/1 text the browser makes for table.stats: flow_stats of the flowtab .wasm (wasm-bindgen --target nodejs); see tests/test_flowstat_zero_wasm.py.
// usage: node flowstat_zero_node.js <flowtab pkg dir> <params json> <table.mzfeat> <samples.json> <design.json>
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_feat_wasm.js"));
const bytes = f => new Uint8Array(fs.readFileSync(f));
process.stdout.write(w.flow_stats(process.argv[3], bytes(process.argv[4]), bytes(process.argv[5]), bytes(process.argv[6])));
