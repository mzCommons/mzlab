// Prints the answer of `quant dia` by the `pepdia` .wasm (wasm-bindgen --target nodejs), or the table `precursors`, `proteins`, `runs` or `library` made from it; see
// tests/test_pepdia_wasm.py. The runs are pairs NAME=INDEX. An error: its JSON on stderr, exit 1.
const fs = require("fs"), path = require("path");
const [dir, known, query, what, ...pairs] = process.argv.slice(2);
const w = require(path.join(dir, "mzlab_pepdia_wasm.js"));
const runs = pairs.map(p => { const at = p.indexOf("="); return { name: p.slice(0, at), file: fs.openSync(p.slice(at + 1)), size: fs.statSync(p.slice(at + 1)).size }; });
const reads = runs.map(r => (from, n) => { const b = new Uint8Array(n); return b.subarray(0, fs.readSync(r.file, b, 0, n, from)); });
let last = 0;
const step = done => { if (done < last || done > 1 + 1e-9) throw new Error(`step ${last} ${done}`); last = done; };
try {
  const text = w.quant_dia(runs.map(r => r.name), runs.map(r => r.size), reads, query, path.basename(known), new Uint8Array(fs.readFileSync(known)), step);
  if (runs.length && Math.abs(last - 1) > 1e-6) throw new Error("the last step is " + last);
  process.stdout.write(what === "json" ? text : w.dia_csv(text, what));
} catch (e) { process.stderr.write(String(e)); process.exit(1); }
