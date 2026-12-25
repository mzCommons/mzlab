// Prints the why-missing/1 text the browser makes: flow_why of the hr .wasm (wasm-bindgen --target nodejs), with the .mzidx of each file and, after `--`, the .mzfeatf of each;
// see tests/test_flow_why_wasm.py. usage: node flow_why_node.js <hr pkg dir> <table.mzfeat> <samples.json> <request json> [file.mzidx...] [-- file.mzfeatf...]
const fs = require("fs");
const path = require("path");
const [pkg, table, samples, request, ...files] = process.argv.slice(2);
const w = require(path.join(pkg, "mzlab_feat_wasm.js"));
const cut = files.includes("--") ? files.indexOf("--") : files.length;
const open = list => {
  const fds = list.map(f => fs.openSync(f, "r"));
  return [(k, off, len) => { const b = new Uint8Array(len); fs.readSync(fds[k], b, 0, len, off); return b; }, Float64Array.from(list, f => fs.statSync(f).size)];
};
process.stdout.write(w.flow_why(new Uint8Array(fs.readFileSync(table)), fs.readFileSync(samples, "utf8"), request, ...open(files.slice(0, cut)), ...open(files.slice(cut + 1))));
