// The method/1 of one sample of a .wiff, as the page asks the `sciex` module for it: wiff_metodo (the .wiff alone) or the session over the .wiff and its .wiff.scan
// (read(member, offset, length)); see tests/test_wiff_metodo_sito.py.
// usage: node wiff_metodo_node.js <pkg dir> module|pair <file.wiff> <sample>
const fs = require("fs");
const path = require("path");
const [dir, mode, file, sample] = process.argv.slice(2);
const files = mode === "pair" ? [file, file + ".scan"] : [file], fds = files.map(f => fs.openSync(f, "r")), sizes = Float64Array.from(fds, fd => fs.fstatSync(fd).size);
const read = (i, off, n) => { const b = Buffer.alloc(n); fs.readSync(fds[i], b, 0, n, off); return new Uint8Array(b); };
const names = files.map(f => path.basename(f));
try {
  const w = require(path.join(dir, "mzlab_lettori_wasm.js"));
  if (mode === "pair") {
    const h = w.open(names, sizes, read), c = JSON.parse(w.samples(h)).campioni.findIndex(s => s.id === Number(sample));
    process.stdout.write(w.method(h, c));
    w.close(h);
  } else process.stdout.write(w.wiff_metodo(names[0], sizes[0], read, Number(sample), ""));
} catch (e) { console.error(String(e)); process.exit(1); }
