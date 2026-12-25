// Prints the why-missing/1 text the browser makes: flow_why of the hr .wasm (wasm-bindgen --target nodejs), with the .mzidx of each file and no detections;
// see tests/test_flow_why_wasm.py. usage: node flow_why_node.js <hr pkg dir> <table.mzfeat> <samples.json> <request json> [file.mzidx...]
const fs = require("fs");
const path = require("path");
const [pkg, table, samples, request, ...idx] = process.argv.slice(2);
const w = require(path.join(pkg, "mzlab_feat_wasm.js"));
const fds = idx.map(f => fs.openSync(f, "r"));
const sizes = Float64Array.from(idx, f => fs.statSync(f).size);
const read = (k, off, len) => { const b = new Uint8Array(len); fs.readSync(fds[k], b, 0, len, off); return b; };
process.stdout.write(w.flow_why(new Uint8Array(fs.readFileSync(table)), fs.readFileSync(samples, "utf8"), request, read, sizes, () => new Uint8Array(0), new Float64Array([])));
