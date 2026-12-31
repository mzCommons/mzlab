// The browser calls of tp.generate, tp.link@2 and tp.filter@2 (flow-live-jobs.js: tp_generate and tp_link_evidence of the hr .wasm, tp_link_interp and tp_refilter of the
// interp .wasm, both mzlab-feat-wasm, and tp_hypotheses of the molkit .wasm, wasm-bindgen --target nodejs) on the work folder a `mzlab-cli flow run` of the same plan left: writes gen.json, lnk.mzfeat,
// lnk.pairing.json, flt.json and, when the parent has a structure, tp-hypotheses.json to OUT.
// PARENT_RT, MASS_UNC: the `parent_rt` (minutes) and `mass_unc` (ppm) parameters of the tp.link step (unset: none).
// The page hands the reference list of the calibration check to the call only when the step gives no `mass_unc` (the CLI always has it).
// usage: node link_biot_wasm_node.js <hr pkg> <interp pkg> <molkit pkg> <rules json> <run dir> <out dir> <recipe text> <name>... (see tests/test_link_biot_wasm.py)
const fs = require("fs");
const path = require("path");
const [hrPkg, interpPkg, molPkg, rules, dir, out, recipe, ...names] = process.argv.slice(2);
const w = require(path.join(hrPkg, "mzlab_feat_wasm.js"));
const ip = require(path.join(interpPkg, "mzlab_feat_wasm.js"));
const mol = require(path.join(molPkg, "mzlab_mol_wasm.js"));
const read = (f) => fs.readFileSync(path.join(dir, f));
const text = (f) => read(f).toString("utf8");
const parent = text("parent.json");
const smiles = JSON.parse(parent).smiles, structure = smiles ? mol.analyse(smiles) : "";   // the structure text the page gives for a SMILES
const registry = w.tp_generate(fs.readFileSync(rules), parent, structure, "{}", [text("out.csv"), text("mine.csv")], []);
const idx = names.map((n) => read(path.join("work", "idx-" + n + ".mzidx")));
const peaks = names.map((n) => new Uint8Array(read(path.join("work", "det-" + n + ".mzfeatf"))));
const indexRead = (k, off, len) => new Uint8Array(idx[k].subarray(off, off + len));
const sizes = idx.map((b) => b.length);
const ev = w.tp_link_evidence(fs.readFileSync(rules), parent, structure, registry, read(path.join("work", "gap.mzfeat")), text("samples.json"), recipe, NaN, NaN, Number(process.env.PARENT_RT || NaN), Number(process.env.MASS_UNC || NaN), process.env.MASS_UNC ? new Uint8Array(0) : fs.readFileSync(path.join(__dirname, "..", "mzlab", "web", "contaminanti.json")), 0, peaks, indexRead, sizes);
let tp = Buffer.alloc(0);
const write = (off, bytes) => {
  const end = off + bytes.length;
  if (end > tp.length) { const b = Buffer.alloc(end); tp.copy(b); tp = b; }
  Buffer.from(bytes).copy(tp, off);
};
const products = ip.tp_link_interp(ev.table(), ev.parent(), ev.registry(), ev.polarity(), "{}", indexRead, sizes, ev.infusion(), ev.qc(), write);
fs.writeFileSync(path.join(out, "gen.json"), registry);
fs.writeFileSync(path.join(out, "lnk.mzfeat"), tp);
fs.writeFileSync(path.join(out, "lnk.pairing.json"), ev.pairing());
fs.writeFileSync(path.join(out, "flt.json"), ip.tp_refilter(tp, registry, "{}"));
if (products) fs.writeFileSync(path.join(out, "lnk.tp-hypotheses.json"), mol.tp_hypotheses(products));
