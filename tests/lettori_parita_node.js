// Runs `to_mzml` of one readers module (wasm-bindgen --target nodejs) over a dataset on the disk and writes the mzML it sends to its sink; see tests/test_lettori_parita.py.
// usage: node lettori_parita_node.js <pkg dir> <plan.json {members:[{name,path}], out, measured?}>
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_lettori_wasm.js"));
// optional 3rd argument: the package of the module `zstd`, the decoder that `aperti` calls through globalThis.mzlabZstd
if (process.argv[4]) { const z = require(path.join(process.argv[4], "mzlab_lettori_wasm.js")); globalThis.mzlabZstd = (b, cap) => z.zstd_decode(b, cap); }
const plan = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
const fds = plan.members.map(m => fs.openSync(m.path, "r"));
const sizes = Float64Array.from(plan.members.map(m => fs.fstatSync(fds[plan.members.indexOf(m)]).size));
// the page's `read(member, offset, length) -> Uint8Array`, over the files
const read = (i, off, n) => {
  const b = Buffer.alloc(n);
  fs.readSync(fds[i], b, 0, n, off);
  return new Uint8Array(b);
};
if (plan.measured) read.measured = true;      // the m/z without the lock mass correction, as the page asks for it (rust-nativo.js)
const parts = [];
try {
  w.to_mzml(plan.members.map(m => m.name), sizes, read, 0, p => {
    if (!p.length) { parts.length = 0; return; }   // an empty piece: the writer starts the file again (rust-opfs.js rawSink)
    if (p.length > 1024 * 1024) throw new Error("Invalid mzML block size: " + p.length);
    parts.push(Buffer.from(p));
  }, () => {});
} catch (e) {
  console.error(String(e));
  process.exit(1);
}
fs.writeFileSync(plan.out, Buffer.concat(parts));
