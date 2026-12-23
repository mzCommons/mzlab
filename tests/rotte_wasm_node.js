// Runs a plan of routes on the engine .wasm (mzlab-wasm, wasm-bindgen --target nodejs) and prints one answer per step as JSON; see tests/test_parita_rotte_app.py.
// usage: node rotte_wasm_node.js <pkg dir> <file.mzidx> <file.mzML> <plan.json>
// a step: {op, slot, ...}; an answer: {s: text} | {f64: [numbers]} | {b: hex} | {e: error text}
const fs = require("fs");
const path = require("path");
const wasm = require(path.join(process.argv[2], "mzlab_wasm.js"));
const { Engine } = wasm;
// the statistics, samples and Flow command routes live in the lazy module `rotte` (crates/mzlab-rotte-wasm), built into the same folder; loaded on first use
let rotteMod; const rotte = () => rotteMod || (rotteMod = require(path.join(process.argv[2], "mzlab_rotte_wasm.js")));
// api/tic_background lives in the lazy module `ticfondo` (crates/mzlab-ticfondo-wasm), which opens the index itself
let ticMod; const tic = () => ticMod || (ticMod = require(path.join(process.argv[2], "mzlab_ticfondo_wasm.js")));
// api/mobility lives in the lazy module `mobility` (crates/mzlab-mobility-wasm), which opens the index and the mzML itself
let mobMod; const mob = () => mobMod || (mobMod = require(path.join(process.argv[2], "mzlab_mobility_wasm.js")));
// api/rawinfo lives in the lazy module `raw` (crates/mzlab-raw-wasm), api/rawxic and api/xicions in `rawxic` (crates/mzlab-rawxic-wasm), api/rawscan in `rawscan` (crates/mzlab-rawscan-wasm), api/rawiso in `rawiso` (crates/mzlab-rawiso-wasm), api/rawms2 in `rawms2` (crates/mzlab-rawms2-wasm), api/rawcomp in `rawcomp` (crates/mzlab-rawcomp-wasm), api/specpeak in `specpeak` (crates/mzlab-specpeak-wasm): rust-worker.js sends each route to its module, so does this runner
let rawMod, xicMod, scanMod, ms2Mod, isoMod, checksMod, compMod, peakMod; const raw = () => rawMod || (rawMod = require(path.join(process.argv[2], "mzlab_raw_wasm.js")));
const xic = () => xicMod || (xicMod = require(path.join(process.argv[2], "mzlab_rawxic_wasm.js")));
const peak = () => peakMod || (peakMod = require(path.join(process.argv[2], "mzlab_specpeak_wasm.js")));   // api/specpeak: the lazy module `specpeak` (crates/mzlab-specpeak-wasm)
let ionsMod; const ions = () => ionsMod || (ionsMod = require(path.join(process.argv[2], "mzlab_specions_wasm.js")));   // api/specions: the lazy module `specions` (crates/mzlab-specions-wasm)
const checks = () => checksMod || (checksMod = require(path.join(process.argv[2], "mzlab_rawchecks_wasm.js")));
const iso = () => isoMod || (isoMod = require(path.join(process.argv[2], "mzlab_rawiso_wasm.js")));
const comp = () => compMod || (compMod = require(path.join(process.argv[2], "mzlab_rawcomp_wasm.js")));
const scan = () => scanMod || (scanMod = require(path.join(process.argv[2], "mzlab_rawscan_wasm.js")));
const ms2 = () => ms2Mod || (ms2Mod = require(path.join(process.argv[2], "mzlab_rawms2_wasm.js")));
// api/search (search/1) lives in the lazy module `search` (crates/mzlab-search-wasm)
let searchMod; const search = () => searchMod || (searchMod = require(path.join(process.argv[2], "mzlab_search_wasm.js")));
// api/cmd_fuzzy (cmd-fuzzy/1) lives in the lazy module `cmdfuzzy` (crates/mzlab-cmdfuzzy-wasm)
// the calculations of the search box live in the lazy module `calc` (crates/mzlab-calc-wasm); the light `search` module delegates to it
let calcMod; const calc = () => calcMod || (calcMod = require(path.join(process.argv[2], "mzlab_calc_wasm.js")));
// the SMILES and the free adducts live in the lazy module `ion` (crates/mzlab-ion-wasm)
let ionMod; const ion = () => ionMod || (ionMod = require(path.join(process.argv[2], "mzlab_ion_wasm.js")));
let figMod; const cascadefig = () => figMod || (figMod = require(path.join(process.argv[2], "mzlab_cascadefig_wasm.js")));   // the cascade figure (crates/mzlab-cascadefig-wasm)
let listMod; const lists = () => listMod || (listMod = require(path.join(process.argv[2], "mzlab_reflist_wasm.js")));   // the lists of reference ions (crates/mzlab-reflist-wasm)
let fuzzyMod; const cmdfuzzy = () => fuzzyMod || (fuzzyMod = require(path.join(process.argv[2], "mzlab_cmdfuzzy_wasm.js")));
let estMod; const estimate = () => estMod || (estMod = require(path.join(process.argv[2], "mzlab_estimate_wasm.js")));   // estimate/1 of several files (crates/mzlab-estimate-wasm)
let slotPol = 0;
// as rust-raw.js: a channel of `/api/specsum` is resolved by the engine (`/api/channel_scans`) before the lazy `rawxic`; "" = a channel with no scans
const specSum = s => {
  let q = s.query || "";
  if (new URLSearchParams(q).get("channel")) { const r = e.route(s.slot, "/api/channel_scans", q); if (!r) return ""; q = JSON.parse(r).query; }
  return xic().spec_sum(idx.length, rdIdx, slotPol, q);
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
    case "idxopen": { slotPol = s.pol || 0; const r = e.open_index(s.slot, idx.length, rdIdx); e.set_polarity(s.slot, slotPol); return { s: r }; }
    case "route": return { s: s.path === "/api/rawinfo" ? raw().raw_info(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/rawxic" ? xic().raw_xic(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/xicions" ? xic().xic_ions(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/mdf" ? xic().mdf_trace(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/specsum" ? specSum(s) : s.path === "/api/rawscan" ? scan().raw_scan(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/rawms2" ? ms2().raw_ms2(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/rawiso" ? iso().raw_isotopes(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/rawchecks" ? checks().raw_checks(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/rawcomp" ? comp().raw_companions(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/specpeak" ? peak().spec_peak(idx.length, rdIdx, slotPol, s.query || "") : s.path === "/api/specions" ? ions().spec_ions(idx.length, rdIdx, slotPol, s.query || "") : e.route(s.slot, s.path, s.query || "") };
    case "specbg": return { s: e.spectrum_bg(s.slot, s.query || "") };
    case "fileinfo": return { s: e.fileinfo(s.slot, s.name, mzml.length, rdMzml) };
    case "canali": return { s: e.canali(s.slot, s.name, mzml.length, rdMzml) };
    case "mrm": return { s: e.mrm(s.slot, mzml.length, rdMzml) };
    case "mrmchrom": return { s: e.mrm_chrom(s.slot, mzml.length, rdMzml, s.kind) };
    case "mzmlroute": return { s: e.mzml_route(s.slot, s.path, s.query || "", rdMzml) };
    case "scanbin": return { b: Buffer.from(e.scanbin(s.slot, s.query || "", rdMzml)).toString("hex") };
    case "specexact": return { s: e.spectrum_exact(s.slot, s.query || "", rdMzml) };
    case "ticbg": return { s: tic().tic_background(idx.length, rdIdx, 0, idx.length, s.blank >= 0 ? rdIdx : null, 0, s.query || "") };   // every slot holds the same index
    case "mobility": return { s: mob().mobility(idx.length, rdIdx, slotPol, rdMzml, false, s.query || "") };
    case "map": return { s: e.map_route(s.path, s.items, s.query || "") };
    case "origin": return { s: e.origin(s.items, s.k, s.query || "") };
    case "qaqc": return { s: e.qaqc_ion(s.query) };
    case "diff": return { s: e.diff_traces(s.path, s.query || "") };
    case "flow_command": return { s: rotte().flow_command(s.body) };
    case "flow_defaults": return { s: rotte().flow_defaults(s.body) };
    case "estimate_set": return { s: estimate().estimate_set(s.body) };
    case "union_tables": return { s: rotte().union_tables(s.body) };
    case "layout_check": return { s: rotte().layout_check(s.body) };
    case "lr_ricerca": return { s: search().search_number(s.body) };
    case "lr_cascade_figure": return { s: cascadefig().cascade_figure(s.body) };
    case "lr_cmd_fuzzy": return { s: cmdfuzzy().search_commands(s.body) };
    case "lr_search": { const r = search().search_box(s.body); return { s: r.startsWith('{"schema":"search/1","delegate":"calc"') ? calc().search_calc(s.body) : r.startsWith('{"schema":"search/1","delegate":"ion"') ? ion().search_ion(s.body) : r }; }
    case "lr_reflist": return { s: lists().reflist_parse(s.body) };
    case "lr_reflist_match": return { s: lists().reflist_match(s.body) };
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
