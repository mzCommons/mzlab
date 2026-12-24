// Prints the warn.* keys the browser records for a stat/1 text: flow_stats_warnings of the flowtab .wasm; see tests/test_flowstat_zero_wasm.py.
// usage: node flowstat_warnings_node.js <flowtab pkg dir> <stat/1 text file>
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_feat_wasm.js"));
process.stdout.write(w.flow_stats_warnings(fs.readFileSync(process.argv[3], "utf8")));
