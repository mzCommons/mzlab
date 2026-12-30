// Runs msn_graph of the msngrafo .wasm (wasm-bindgen --target nodejs) and prints the msn-graph/1; see tests/test_msngrafo_wasm.py.
// usage: node msngrafo_wasm_node.js <pkg dir> <file.mzidx> <file.mzML> <query string> [export|lib <library file>|search <library file>|completa|atoms|lossgroups]   (lossgroups: the query argument is a request for tp_loss_groups; atoms: the query argument is a fixture, its request goes to frag_atoms; completa: the query argument is a graph file, complete adds its `vista`; export: msn_graph_export, the spectra as text; lib: msnlib_add with the library file given, "-" = none; prints the JSON answer; search: msnlib_search in that library)
const fs = require("fs");
const path = require("path");
const w = require(path.join(process.argv[2], "mzlab_msngrafo_wasm.js"));
const reader = buf => (off, len) => new Uint8Array(buf.subarray(off, off + len));
const idx = fs.readFileSync(process.argv[3]);
const mzml = fs.readFileSync(process.argv[4]);
if (process.argv[6] === "lossgroups") process.stdout.write(w.tp_loss_groups(process.argv[5]));
else if (process.argv[6] === "atoms") process.stdout.write(w.frag_atoms(JSON.stringify(JSON.parse(fs.readFileSync(process.argv[5], "utf8")).request)));
else if (process.argv[6] === "completa") process.stdout.write(w.complete(fs.readFileSync(process.argv[5], "utf8")));
else if (process.argv[6] === "lib") {
  const lib = process.argv[7] === "-" ? "" : fs.readFileSync(process.argv[7], "utf8");
  process.stdout.write(w.msnlib_add(reader(idx), idx.length, reader(mzml), path.basename(process.argv[4]), process.argv[5], lib, "STD-0001"));
} else if (process.argv[6] === "search") {
  process.stdout.write(w.msnlib_search(reader(idx), idx.length, reader(mzml), path.basename(process.argv[4]), process.argv[5], fs.readFileSync(process.argv[7], "utf8")));
} else process.stdout.write((process.argv[6] === "export" ? w.msn_graph_export : w.msn_graph)(reader(idx), idx.length, reader(mzml), path.basename(process.argv[4]), process.argv[5]));
