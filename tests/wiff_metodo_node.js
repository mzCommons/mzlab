// The method/1 of one sample of a .wiff, as the page asks for it: wiff_metodo (the .wiff alone) or wiff_metodo_pair (the .wiff with its .wiff.scan, the arguments of the
// `{"defer":"sciexmetodo"}` answer of the `sciex` module) of the `sciexmetodo` module (read(member, offset, length)); see tests/test_wiff_metodo_sito.py.
// usage: node wiff_metodo_node.js <pkg dir> module|pair <file.wiff> <sample> [guessed]
const fs = require("fs");
const path = require("path");
const [dir, mode, file, sample, guessed] = process.argv.slice(2);
const fd = fs.openSync(file, "r"), size = fs.fstatSync(fd).size;
const read = (off, n) => { const b = Buffer.alloc(n); fs.readSync(fd, b, 0, n, off); return new Uint8Array(b); };
const name = path.basename(file);
try {
  const w = require(path.join(dir, "mzlab_lettori_wasm.js"));
  const rd = (_i, off, n) => read(off, n);
  if (mode === "pair") process.stdout.write(w.wiff_metodo_pair(name, size, rd, 0, Number(sample), "", fs.statSync(file + ".scan").size, Number(guessed || 0)));
  else process.stdout.write(w.wiff_metodo(name, size, rd, Number(sample), ""));
} catch (e) { console.error(String(e)); process.exit(1); }
