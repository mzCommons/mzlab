// Runs a plan of routes on the engine .wasm (mzlab-wasm, wasm-bindgen --target nodejs) and prints one answer per step as JSON; see tests/test_parita_rotte_app.py.
// usage: node rotte_wasm_node.js <pkg dir> <file.mzidx> <file.mzML> <plan.json>
// a step: {op, slot, ...}; an answer: {s: text} | {f64: [numbers]} | {b: hex} | {e: error text}
const fs = require("fs");
const path = require("path");
const wasm = require(path.join(process.argv[2], "mzlab_wasm.js"));
const { Engine } = wasm;
// the statistics, samples and Flow command routes live in the lazy module `rotte` (crates/mzlab-rotte-wasm), built into the same folder; loaded on first use
let rotteMod; const rotte = () => rotteMod || (rotteMod = require(path.join(process.argv[2], "mzlab_rotte_wasm.js")));
// the reads of a raw file (api/rawinfo, api/rawxic, ... api/specions, api/tic_background, api/mobility) live in the lazy module `raw` (crates/mzlab-raw-wasm), which opens the index itself: rust-raw.js sends each route
// to its function, so does this runner
let rawMod; const raw = () => rawMod || (rawMod = require(path.join(process.argv[2], "mzlab_raw_wasm.js")));
const RAW = { "/api/rawinfo": "raw_info", "/api/rawxic": "raw_xic", "/api/xicions": "xic_ions", "/api/mdf": "mdf_trace", "/api/rawscan": "raw_scan", "/api/rawms2": "raw_ms2", "/api/rawiso": "raw_isotopes",
  "/api/rawchecks": "raw_checks", "/api/rawcomp": "raw_companions", "/api/specpeak": "spec_peak", "/api/specions": "spec_ions", "/api/injections": "injections", "/api/ionimage": "ion_image" };
// the routes that read a short text (search/1, mz-match/1, cmd-fuzzy/1, reflist/1) live in the lazy module `search` (crates/mzlab-search-wasm)
let searchMod; const search = () => searchMod || (searchMod = require(path.join(process.argv[2], "mzlab_search_wasm.js")));
let figMod; const cascadefig = () => figMod || (figMod = require(path.join(process.argv[2], "mzlab_figure_wasm.js")));   // the cascade figure (crates/mzlab-figure-wasm)
let estMod; const estimate = () => estMod || (estMod = require(path.join(process.argv[2], "mzlab_filemethod_wasm.js")));   // estimate/1 of several files (crates/mzlab-filemethod-wasm)
let pepMod; const peptide = () => pepMod || (pepMod = require(path.join(process.argv[2], "mzlab_peppanel_wasm.js")));   // the peptide panel (crates/mzlab-peppanel-wasm)
let slotPol = 0;
// api/origin lives in the lazy module `origin` (crates/mzlab-origin-wasm), which opens the indexes of the slots itself, as rust-raw.js gives them to it
let originMod; const originWasm = () => originMod || (originMod = require(path.join(process.argv[2], "mzlab_origin_wasm.js")));
const opened = [];   // by slot: {read, size, pol}, as `idxopen` left them
const origin = s => originWasm().origin(s.items, s.k, s.query || "", opened.map(o => o && o.read), Float64Array.from(opened, o => (o ? o.size : -1)), Int32Array.from(opened, o => (o ? o.pol : 0)), Array.from(opened, () => ""));
// as rust-raw.js: a channel of `/api/specsum` is resolved by the engine (`/api/channel_scans`) before the lazy `raw`; "" = a channel with no scans
const ionImage = s => raw().trace_image(e.trace_places(s.slot, mzml.length, rdMzml, s.query), s.query);      // `tr`: a transition, whose traces are in the file
const specSum = s => {
  let q = s.query || "";
  if (new URLSearchParams(q).get("channel")) { const r = e.route(s.slot, "/api/channel_scans", q); if (!r) return ""; q = JSON.parse(r).query; }
  return raw().spec_sum(idx.length, rdIdx, slotPol, q);
};
const idx = fs.readFileSync(process.argv[3]), mzml = fs.readFileSync(process.argv[4]);
const plan = JSON.parse(fs.readFileSync(process.argv[5], "utf8"));
const reader = buf => (off, len) => new Uint8Array(buf.subarray(off, off + len));
const rdIdx = reader(idx), rdMzml = reader(mzml);
const e = new Engine();
// as rust-worker.js: count and spectra_len answer 0xFFFFFFFF for a slot with no run open, and the worker turns it into err.file.raw
const NO_RUN = 0xFFFFFFFF, noRun = () => JSON.stringify({ error_key: "err.file.raw", params: {} });
const runCount = s => { const n = e.count(s.slot, s.level); if (n === NO_RUN) throw noRun(); return n; };
const trace = (n, out) => ({ f64: Array.from(out.subarray(0, n)) });
const run = s => {
  switch (s.op) {
    // the polarity of the slot (0 = every section) is the step's `pol`, as the app's `idxopen`: the engine and the raw modules read the same section
    // `idx`: the index of another file for this slot (the questions of several files, `flowpreview`); without it every slot holds the index of the command line
    case "idxopen": { slotPol = s.pol || 0; const other = s.idx ? fs.readFileSync(s.idx) : idx; const read = s.idx ? reader(other) : rdIdx, r = e.open_index(s.slot, other.length, read); e.set_polarity(s.slot, slotPol); opened[s.slot] = { read, size: other.length, pol: slotPol }; return { s: r }; }
    case "route": return { s: s.path === "/api/ionimage" && /\btr=/.test(s.query || "") ? ionImage(s) : RAW[s.path] ? raw()[RAW[s.path]](idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/specsum" ? specSum(s) : e.route(s.slot, s.path, s.query || "") };
    case "specbg": return { s: e.spectrum_bg(s.slot, s.query || "") };
    case "fileinfo": return { s: e.fileinfo(s.slot, s.name, mzml.length, rdMzml) };
    case "canali": return { s: e.canali(s.slot, s.name, mzml.length, rdMzml) };
    case "mrm": return { s: e.mrm(s.slot, mzml.length, rdMzml) };
    case "mrmchrom": return { s: e.mrm_chrom(s.slot, mzml.length, rdMzml, s.kind) };
    case "mzmlroute": return { s: e.mzml_route(s.slot, s.path, s.query || "", rdMzml) };
    case "scanbin": return { b: Buffer.from(e.scanbin(s.slot, s.query || "", rdMzml)).toString("hex") };
    case "specexact": return { s: e.spectrum_exact(s.slot, s.query || "", rdMzml) };
    case "ticbg": return { s: raw().tic_background(idx.length, rdIdx, 0, idx.length, s.blank >= 0 ? rdIdx : null, 0, s.query || "") };   // every slot holds the same index
    case "mobility": return { s: raw().mobility(idx.length, rdIdx, slotPol, rdMzml, false, s.query || "") };
    case "map": return { s: e.map_route(s.path, s.items, s.query || "") };
    case "origin": return { s: origin(s) };
    case "qaqc": return { s: e.qaqc_ion(s.query) };
    case "flowpreview": return { s: e.flow_preview(s.query) };
    case "diff": return { s: e.diff_traces(s.path, s.query || "") };
    case "flow_command": return { s: rotte().flow_command(s.body) };
    case "flow_defaults": return { s: rotte().flow_defaults(s.body) };
    case "estimate_set": return { s: estimate().estimate_set(s.body) };
    case "union_tables": return { s: rotte().union_tables(s.body) };
    case "layout_check": return { s: rotte().layout_check(s.body) };
    case "lr_ricerca": return { s: search().search_number(s.body) };
    case "lr_cascade_figure": return { s: cascadefig().cascade_figure(s.body) };
    case "lr_cmd_fuzzy": return { s: search().search_commands(s.body) };
    case "lr_search": return { s: search().search_box(s.body) };
    case "lr_reflist": return { s: search().reflist_parse(s.body) };
    case "lr_reflist_match": return { s: search().reflist_match(s.body) };
    // as rust-peptide-panel.js: the engine reads the traces, the module `peptide` measures them
    case "peptide_panel": { const p = new (peptide().PeptidePanel)(s.body); p.add(s.name, e.target_traces(s.slot, mzml.length, rdMzml, p.request())); return { s: p.answer() }; }
    case "lr_elements": return { s: wasm.elements() };
    case "lr_oplog": return { s: wasm.oplog_entry(s.body) };
    case "lr_formula": return { s: wasm.formula_mz(s.f, s.adduct) };
    case "lr_molecules": return { s: rotte().molecules(s.mop, s.body) };
    case "lr_stat": return { s: rotte().stat_post(s.path, s.body) };
    case "lr_samples": return { s: rotte().samples(s.cop, s.body) };
    case "open": return { s: e.open(s.slot, mzml.length, rdMzml) };
    case "tic": { const out = new Float64Array(2 * runCount(s)); return trace(2 * e.tic(s.slot, s.level, s.px || 0, out), out); }
    case "xic": { const out = new Float64Array(2 * runCount(s)); return trace(2 * e.xic(s.slot, s.level, s.mz, s.tol, s.px || 0, out), out); }
    case "spectra": { const n = e.spectra_len(s.slot, s.level, s.i0, s.i1); if (n === NO_RUN) throw noRun(); const out = new Float64Array(n); return trace(e.spectra(s.slot, s.level, s.i0, s.i1, s.bin, out), out); }
    default: throw new Error("unknown step " + s.op);
  }
};
const answers = plan.map(s => { try { return run(s); } catch (x) { return { e: typeof x === "string" ? x : String(x && x.message || x) }; } });
process.stdout.write(JSON.stringify(answers));
