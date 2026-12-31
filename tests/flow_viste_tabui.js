// The Tabui result views of Flow (flow/lazy/flow-views-tabui.js without the DOM): the readers of tptab/1, groups/1, interp/1 and reatt/1. Exit code 1 on the first failure.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const eq = (a, b) => assert.strictEqual(JSON.stringify(a), JSON.stringify(b));
const root = path.resolve(__dirname, "..");
const ctx = vm.createContext({});
for (const f of ["registry", "results", "views-attributio", "views-tabui", "views-tptab"]) vm.runInContext(fs.readFileSync(path.join(root, "flow/lazy/flow-" + f + ".js"), "utf8"), ctx);
const F = ctx.FLOW;
// the Tabui views: the product table words the status bytes, the conditions give a matrix per product, the reading of a row lists what it found
const background = F.readTptab({ rows: [{ row: 1, status: 3, via: 129 }] }).rows[0];
eq([background[4], background[6]], ["Not promoted: no local prominence", "rule"]);
const tp = F.readTptab({ rows: [{ row: 3, id: 7, mz: 200.1, rt: 4.5, status: 0, kinship: 3, via: 9, n_det: 4, max_area: 1500.4, tmax: 30, in_t0: false, in_blank: true, blank_ratio: 0.25 }] });
eq(tp.rows[0], ["3", "7", "200.1", "4.5", "Product", "Probable", "rule, MS2", "4", "1500", "30", "no", "yes (×0.25)"]);
// a control whose files all end before the product did not see it: neither "yes" nor "no"
eq(F.readTptab({ rows: [{ row: 4, in_t0: null, in_blank: null, t0_ratio: null, blank_ratio: null }] }).rows[0].slice(-2), ["not measured", "not measured"]);
const mod = rows => { const t = F.readTptab({ rows }), k = t.head.indexOf("Modification"); return k < 0 ? null : t.rows.map(r => r[k]); };
eq(mod([{ row: 3, change: { delta: "+O", neutral_formula: "C8H9NO", on: { mz: 152.0706, role: "isf" } } }, { row: 4, change: { delta: "-H2", neutral_formula: "C8H7NO", from: 3, rule: "dehydration" } }, { row: 5, change: null, why: { by: "ms2" } }, { row: 6, change: null, why: { by: "network", from: 3, rule: "loss" } }, { row: 7, change: null }]),
  ["+O, C8H9NO, found at m/z 152.0706 (in-source fragment)", "-H2, C8H7NO, through the network from row 3 by the rule dehydration", "No formula: linked by its MS2 only", "No formula: through the network from row 3 by the rule loss", ""]);
eq(mod([{ row: 3 }]), null);
// the maximum over the half-life of the parent: a column only when a row has it, the lower bounds marked, one series without a range
const hl = { n: 3, n_still_rising: 1, median: 1.234, min: 0.5, max: 2, at_least: ["max"] }, half = F.readTptab({ rows: [{ row: 3, tmax_over_half_life: hl }, { row: 4, tmax_over_half_life: { n: 1, median: 3.1, min: 3.1, max: 3.1, at_least: ["median", "min", "max"] } }, { row: 5, tmax_over_half_life: null }] });
const col = half.head.indexOf("Maximum (parent half-lives)");
eq(half.rows.map(r => r[col]), ["1.23 (0.5 to ≥ 2, n = 3)", "≥ 3.1", ""]);
eq(half.rows.map(r => r.length), [half.head.length, half.head.length, half.head.length]);
const gr = F.readGroups({ conditions: [{ id: "O2", parent: { k: 0.05, half_life: 13.9, remaining: 0.2 } }, { id: "N2", parent: {} }], rows: [{ tp_name: "TP 7", mz: 200.1, rt: 4.5, neutral_formula: "C8H9", cond: [{ present: true, area: 900, ratio_ref: 1 }, { present: false }] }], sets: [{ conditions: ["O2"], rows: [1] }] });
eq([gr.matrix.head.slice(4), gr.matrix.rows[0].slice(4), gr.sets.rows, gr.parent.rows[0]], [["O2", "N2"], ["present, area 900", "absent"], [["O2", "1"]], ["O2", "0.05", "13.9", "0.2"]]);
const ip = F.readInterp({ id: 5, change: { delta: "+O", ion_formula: "C8H10O", ppm: 1.234 }, ms2: { scans: [{ chimeric: true }, {}], files_with_ms2: 1 }, vs_parent: { cos_mod: 0.81234 }, site: { transform: "+O", classes: [{ id: 1, kind: "ring", status: "open", support: 0.6 }] } });
eq(ip.summary.rows.filter(r => ["Change", "MS2 scans", "Mixed spectra left out", "Modified cosine to the parent"].includes(r[0])), [["Change", "+O"], ["MS2 scans", "2"], ["Mixed spectra left out", "1"], ["Modified cosine to the parent", "0.812"]]);
eq(ip.classes.rows, [["1", "ring", "open", "", "0.6", "", ""]]);
// pooled and QC files: what they say of the row, apart from the series, and nothing when the run had none
const qcRows = j => F.readInterp({ id: 7, ...j }).summary.rows.filter(r => r[0].startsWith("Pooled and QC") || r[0].startsWith("MS2 scans in"));
eq(qcRows({ qc: { files: [{ file: 4, peak: true, scans: 3 }, { file: 5, peak: false, scans: 0 }], vs_parent: { cos_mod: 0.5 } } }), [["Pooled and QC files with a peak", "1 of 2"], ["MS2 scans in pooled and QC files", "3"], ["Pooled and QC: modified cosine to the parent", "0.5"]]);
eq(qcRows({}), []);
// #8984: a position the engine could not give says why, and a zone is named; the excluded class and the counts against stay in the table
const ipSite = site => F.readInterp({ id: 6, site }).summary.rows.filter(r => r[0].startsWith("Site:"));
eq(ipSite({ transform: "+O", confidence: "cannot_say", reasons: ["no_ms2", "no_reference"], classes: [] }).map(r => r.join("=")), ["Site: change=+O", "Site: confidence=cannot_say", "Site: reasons=no_ms2, no_reference"]);
eq(ipSite({ transform: "+O", confidence: "region", reasons: [], region: { name: "ring A", atoms: [2, 3] } }).map(r => r.join("=")), ["Site: change=+O", "Site: confidence=region", "Site: zone=ring A"]);
eq(F.readInterp({ id: 6, site: { classes: [{ id: 1, kind: "ring", status: "supported", n_support: 2, n_against: 1, support: 0.7 }, { id: 2, kind: "chain", status: "excluded", n_support: 0, n_against: 3, support: 0 }] } }).classes.rows,
  [["1", "ring", "supported", "", "0.7", "2", "1"], ["2", "chain", "excluded", "", "0", "0", "3"]]);
eq(F.readReatt({ atoms: [{ i: 0, el: 6, heavy_index: 0, q: -0.1234, f_minus: 0.3333 }] }).rows[0], ["0", "6", "0", "-0.123", "", "", "0.333", ""]);
// the detail: kinetics by time, the notes in words, the best formula candidates, the conditions where the product is present
const dt = F.readTptabDetail({ times: [5, 10], rows: [{ row: 3, series: [10.4, 200], notes: 17, fit_candidates: [{ neutral_formula: "C8H9NO", ppm: 1.234, total: 0.912 }] }], groups: { conditions: [{ id: "O2" }, { id: "N2" }], rows: [{ row: 3, cond: [{ present: true }, { present: false }] }] } });
eq(dt.rows[0], ["3", "5: 10; 10: 200", "in time 0, taken out by the blank", "C8H9NO (1.2 ppm, 0.91)", "O2"]);
// the loss of a conjugation group the engine saw in the MS2 of the best candidate is a note (evidence, no weight)
eq(F.readTptabDetail({ times: [5], rows: [{ row: 4, notes: 1, fit_candidates: [{ neutral_formula: "C20H26N2O9S", ppm: 0.5, total: 1, loss: "glucuronide" }] }] }).rows[0][2], "in time 0, glucuronide loss in the MS2");
// a file that ends before the product (null) is a gap in the course, never a zero; 0 stays a point (the file was read there and has no peak)
eq(F.readTptabDetail({ times: [5, 10, 20], rows: [{ row: 3, series: [0, 200, null] }] }).rows[0][1], "5: 0; 10: 200; 20: not measured");
eq(F.measuredRuns([5, 10, 20, 30, 40], [0, 200, null, 50, null]), [[[5, 0], [10, 200]], [[30, 50]]]);
eq([F.measuredRuns([5], [null]), F.measuredRuns([5, 10], [1, 2])], [[], [[[5, 1], [10, 2]]]]);
// the article and patent counts of the candidate list are columns only when the list has them
const counted = F.readCandidates({ hits: [{ query: "q1", name: "A", score: 0.5, pubmed: 0, patents: 12 }, { query: "q1", name: "B", score: 0.4 }] });
eq([counted.head.slice(6, 8), counted.rows.map(r => r.slice(6, 8))], [["PubMed articles", "Patents"], [["0", "12"], ["", ""]]]);
// the fragments of the in silico step are a second table, absent when no hit names them
const named = F.readCandidates({ hits: [{ query: "q1", name: "A", fragments: [{ mz: 105.0335, formula: "C7H5O", mz_th: 105.0335, ppm: 0.12, loss: "C2H6O" }] }, { query: "q1", name: "B" }] });
eq([named.fragments.rows, "fragments" in counted], [[["q1", "A", "105.0335", "C7H5O", "105.0335", "0.12", "C2H6O"]], false]);
eq([F.viewFor("tp", { label: "x.json" }).id, F.viewFor("tp", { label: "x.csv" }).id], ["tp", "table"]);
console.log("ok");
