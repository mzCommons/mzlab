// Writes the mzTab-M of a table with `export_mztab_evidence` of the `import` .wasm, as the worker of the page does for a table without library hits.
// usage: node mztab_node.js <pkg dir> <out file> <table.mzfeat> <samples.json> <mztab|mztab_state> [file.mzidx...]
const fs = require("fs");
const path = require("path");
const crypto = require("crypto");
const [pkg, out, table, samples, kind, ...idx] = process.argv.slice(2);
const w = require(path.join(pkg, "mzlab_feat_import_wasm.js"));
const bytes = fs.readFileSync(table), sha = crypto.createHash("sha256").update(bytes).digest("hex");
const fds = idx.map(f => fs.openSync(f, "r"));
const read = (k, off, len) => { const b = new Uint8Array(len); fs.readSync(fds[k], b, 0, len, off); return b; };
const parts = [];
w.export_mztab_evidence(bytes, fs.readFileSync(samples, "utf8"), sha, kind, "", read, Float64Array.from(idx, f => fs.statSync(f).size), "[]", new Uint8Array(), (_, b) => { parts.push(Buffer.from(b)); });
fs.writeFileSync(out, Buffer.concat(parts));
