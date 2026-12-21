// Prints one series of the instrument log as the site reads it (`registroDi` of rust-nativo.js): `chromatogram(h, 0, id)` of a readers module
// (wasm-bindgen --target nodejs) over the bytes of a maker's file or folder; `--method` instead of the id prints `method(h, 0)`, the document of the Method window.
// See tests/test_raw_log_wasm.py. Prints `ERROR <text>` when the module refuses.
// usage: node raw_log_wasm_node.js <pkg dir> <file.raw | folder.d> <series id | --method>
const fs = require("fs");
const path = require("path");
const t = require(path.join(process.argv[2], "mzlab_lettori_wasm.js"));
const what = process.argv[3], top = path.basename(what);
const inside = fs.statSync(what).isDirectory() ? fs.readdirSync(what).sort() : null;
const names = inside ? inside.map(x => top + "/" + x) : [top];
const all = inside ? inside.map(x => fs.readFileSync(path.join(what, x))) : [fs.readFileSync(what)];
const read = (i, off, len) => new Uint8Array(all[i].buffer, all[i].byteOffset + off, len);
try {
  const h = t.open(names, new Float64Array(all.map(b => b.length)), read);
  process.stdout.write(process.argv[4] === "--method" ? t.method(h, 0) : t.chromatogram(h, 0, process.argv[4]));
} catch (e) { process.stdout.write("ERROR " + String(e)); }
