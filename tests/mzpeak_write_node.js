// Runs `write_mzpeak` of the `valida` module (wasm-bindgen --target nodejs) on each mzML and writes NAME.mzpeak in a folder: node mzpeak_write_node.js PKG OUT FILE...
// `--mgf` before them writes NAME.mgf with `write_mgf` instead, `--mzml` NAME.mzML with `write_mzml`. `--zstd PKG` before them installs the decoder of the module `zstd`, as lettori-worker.js does. An error of the module is printed as it is.
// Used by tests/test_mzpeak_write_wasm.py (the same bytes as `mzlab-cli file mzpeak`, `file mgf` and `file mzml`).
const fs = require("fs");
const path = require("path");
const args = process.argv.slice(2);
const ext = { "--mgf": "mgf", "--mzml": "mzML" }[args[0]] || "mzpeak";
if (ext !== "mzpeak") args.shift();
if (args[0] === "--zstd") {
  const z = require(path.resolve(args[1]));
  globalThis.mzlabZstd = (b, cap) => z.zstd_decode(b, cap);
  args.splice(0, 2);
}
const [pkg, out, ...files] = args;
const m = require(path.resolve(pkg));
for (const f of files) {
  const fd = fs.openSync(f, "r"), size = fs.fstatSync(fd).size, name = path.basename(f);
  const read = (i, off, n) => { const b = Buffer.alloc(n); return new Uint8Array(b.buffer, b.byteOffset, fs.readSync(fd, b, 0, n, off)); };
  const to = fs.openSync(path.join(out, name.replace(/\.mzML$/i, "") + "." + ext), "w");
  // as the sink of the page (rust-opfs.js): an empty piece starts the file again
  let at = 0;
  const put = b => {
    if (!b.length) { fs.ftruncateSync(to, 0); at = 0; return; }
    at += fs.writeSync(to, b, 0, b.length, at);
  };
  try { console.log(ext === "mzpeak" ? m.write_mzpeak(name, size, read, put, () => {}) : (ext === "mgf" ? m.write_mgf : m.write_mzml)(size, read, put, () => {})); }
  catch (e) { console.log(String(e)); }
  fs.closeSync(to); fs.closeSync(fd);
}
