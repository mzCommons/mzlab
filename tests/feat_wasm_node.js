// Runs the pipeline of the mzFinder .wasm (wasm-bindgen --target nodejs, both features) on .mzidx files and prints what the native example `native` prints:
// the SHA-256 of every .mzfeatf and of the .mzfeat (see tests/test_feat_wasm.py). The reads come from files, as the worker's come from OPFS.
// usage: node feat_wasm_node.js <pkg dir> <out dir> <file.mzidx>... [--recipe JSON] [--notes 1] [--budget-mb N [--spill 1|fail]] [--parent FORMULA --rules regole_tp_3.json [--structure grafo.json] --parent-mz M --parent-rt R]
// With --budget-mb the steps run on the sink API (outputs written at offsets, the series read by offsets, slabs and streams under that budget).
const fs = require("fs");
const path = require("path");
const crypto = require("crypto");
const [pkg, out, ...rest] = process.argv.slice(2);
const w = require(path.join(pkg, "mzlab_feat_wasm.js"));

const files = [];
const opt = { recipe: "", parent: "", rules: "", structure: "", "parent-mz": NaN, "parent-rt": NaN, "budget-mb": "", spill: "", weak: "", notes: "", split: "" };
for (let i = 0; i < rest.length; i++) {
  if (rest[i].startsWith("--")) opt[rest[i].slice(2)] = rest[++i]; else files.push(rest[i]);
}
const sha = b => crypto.createHash("sha256").update(b).digest("hex");
const fds = files.map(f => fs.openSync(f, "r"));
const sizes = Float64Array.from(files, f => fs.statSync(f).size);
let reads = 0;
const read = (k, off, len) => { reads++; const b = new Uint8Array(len); fs.readSync(fds[k], b, 0, len, off); return b; };
const base = f => path.basename(f);

// a sink: write(offset, bytes) into a file of the out directory; the step returns {bytes, sha256}
const sink = name => { const fd = fs.openSync(path.join(out, name), "w"); return { fd, write: (off, b) => fs.writeSync(fd, b, 0, b.length, off) }; };
const budget = opt["budget-mb"] === "" ? null : Number(opt["budget-mb"]);
const stored = budget !== null ? [] : files.map((f, k) => {
  const b = w.detect_file((_, off, len) => read(k, off, len), sizes[k], base(f), opt.recipe);
  fs.writeFileSync(path.join(out, base(f) + ".mzfeatf"), b);
  console.log(`${base(f)}.mzfeatf ${sha(b)}`);
  // --notes 1: the notices of the file (the label check among them), printed as the native example prints them
  if (opt.notes) console.log(`${base(f)}.notes ${w.detect_notes((_, off, len) => read(k, off, len), sizes[k], opt.recipe)}`);
  return b;
});
let table = null;
if (budget !== null) {
  files.forEach((f, k) => {
    const s = sink(base(f) + ".mzfeatf");
    const done = JSON.parse(w.detect_file_to((_, off, len) => read(k, off, len), sizes[k], base(f), opt.recipe, s.write));
    fs.closeSync(s.fd);
    console.log(`${base(f)}.mzfeatf ${done.sha256}`);
    stored.push(new Uint8Array(fs.readFileSync(path.join(out, base(f) + ".mzfeatf"))));
  });
  const s = sink("series.mzfeat");
  // --spill 1: the weak tables go to an array of this process (like the one of the worker), counted on stderr; --spill fail: the `get` throws
  const held = [];
  let puts = 0, gets = 0;
  const spill = opt.spill ? { put: (k, b) => { held[k] = b.slice(); puts++; }, get: k => { gets++; if (opt.spill === "fail") throw new Error("get"); return held[k]; } } : undefined;
  // --weak 1: the weak candidates of every file from its detection (`detect_weak_file_to`, as the worker keeps them), handed to the alignment
  const weak = opt.weak ? files.map((_, k) => { const b = []; w.detect_weak_file_to((_, off, len) => read(k, off, len), sizes[k], opt.recipe, (_, x) => b.push(x.slice())); return Buffer.concat(b); }) : undefined;
  reads = 0;
  let steps = 0, last = [0, 0];
  const told = (d, t) => { steps++; last = [d, t]; };
  let done;
  if (opt.split) {
    // --split 1: the gap filling as the workers of the page share it, each file from the context alone, in reverse order
    const heldAlign = w.align_series_begin(stored, read, sizes, opt.recipe, s.write, budget, spill, weak, told);
    console.error(`align split ${heldAlign ? 1 : 0}`);
    if (heldAlign) {
      const context = heldAlign.context(), cells = [];
      for (let k = files.length - 1; k >= 0; k--) cells[k] = w.align_fill_cells(context, k, (_, off, len) => read(k, off, len), sizes[k]);
      done = JSON.parse(heldAlign.finish(cells, s.write));
    } else done = { sha256: sha(fs.readFileSync(path.join(out, "series.mzfeat"))) };
  } else done = JSON.parse(w.align_series_to(stored, read, sizes, opt.recipe, s.write, budget, spill, weak, told));
  console.error(`align reads ${reads}`);
  console.error(`align steps ${steps} last ${last[0]} of ${last[1]}`);       // the steps the worker posts to the page
  if (spill) console.error(`spill puts ${puts} gets ${gets}`);
  fs.closeSync(s.fd);
  console.log(`series.mzfeat ${done.sha256}`);
} else {
  table = w.align_series(stored, read, sizes, opt.recipe);
  fs.writeFileSync(path.join(out, "series.mzfeat"), table);
  console.log(`series.mzfeat ${sha(table)}`);
}
if (opt.parent) {
  const prt = Number(opt["parent-rt"]);
  const h = w.run_hypotheses(stored, read, sizes, fs.readFileSync(opt.rules), opt.structure || "", opt.parent, prt, opt.recipe);
  console.log(`hypotheses ${h.tried()} tried, ${h.found()} found`);
  const minutes = Float64Array.from(files, f => { const m = /_t(\d+)min/.exec(base(f)); return m ? Number(m[1]) : NaN; });
  if (budget !== null) {
    const fd = fs.openSync(path.join(out, "series.mzfeat"), "r");
    const tsize = fs.fstatSync(fd).size;
    const s = sink("series_evid.mzfeat");
    const done = JSON.parse(w.build_evidence_to((_, off, len) => { const b = new Uint8Array(len); fs.readSync(fd, b, 0, len, off); return b; },
      tsize, w.load_hypotheses(h.state()), minutes, Number(opt["parent-mz"]), prt, opt.recipe, s.write, budget));
    fs.closeSync(s.fd);
    console.log(`series_evid.mzfeat ${done.sha256}`);
  } else {
    const ev = w.build_evidence(table, h, minutes, Number(opt["parent-mz"]), prt, opt.recipe);
    fs.writeFileSync(path.join(out, "series_evid.mzfeat"), ev);
    console.log(`series_evid.mzfeat ${sha(ev)}`);
  }
}
