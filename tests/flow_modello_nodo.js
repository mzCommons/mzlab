// Model of the Flow page (flow/lazy/flow-*.js without the DOM): wiring, parameters, canonical export, import, goal. Exit code 1 and a message on the first failure.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
// the arrays come from another realm (vm): compare as JSON
const eq = (a, b) => assert.strictEqual(JSON.stringify(a), JSON.stringify(b));
const root = path.resolve(__dirname, "..");
const ctx = vm.createContext({});
for (const f of ["registry", "check", "plan", "inputs", "names", "fix", "results", "views-attributio"]) vm.runInContext(fs.readFileSync(path.join(root, "flow/lazy/flow-" + f + ".js"), "utf8"), ctx);
const F = ctx.FLOW;
const reg = F.registry(["steps-1", "steps-attributio-1", "steps-tabui-1"].map(n => JSON.parse(fs.readFileSync(path.join(root, "docs/schemi", n + ".json"), "utf8"))));
// the registry of the page also lists the command-line steps (the MSn template uses them)
const regAll = F.registry(["steps-1", "steps-attributio-1", "steps-tabui-1", "steps-cli-1"].map(n => JSON.parse(fs.readFileSync(path.join(root, "docs/schemi", n + ".json"), "utf8"))));
const problems = plan => F.check(F.normalize(F.exportPlan(plan)), reg, "native").map(F.problemLine);

// a first step brings its own input; the chain wires itself and is valid
let plan = F.newPlan();
for (const s of ["convert.mzml", "index.mzidx", "features.detect", "features.align"]) F.addStep(plan, reg, s);
eq(plan.inputs.map(f => f.type), ["raw"]);
eq(plan.steps.map(s => s.id), ["convert", "index", "detect", "align"]);
eq(problems(plan), []);

// only the differences from the default are written; a value equal to the default disappears
const detect = F.instanceOf(plan, "detect"), step = reg.byId.get("features.detect");
F.setParam(detect, step, "floor", 5000);
eq(detect.params, { floor: 5000 });
F.setParam(detect, step, "floor", 20000);
assert.strictEqual(detect.params, undefined);
// a planned algorithm is a problem; changing the algorithm drops the parameters it does not declare
F.setAlgorithm(detect, step, "threshold"); F.setParam(detect, step, "smooth", 7);
assert.ok(problems(plan).some(l => l.includes("err.flow.algorithm.unavailable")));
F.setAlgorithm(detect, step, "masstrace");
assert.strictEqual(detect.params, undefined);

// reordering the list does not change the exported order (the order of the run), and the export reads back to the same plan
const before = F.exportText(plan);
F.moveStep(plan, "align", -3);
assert.strictEqual(F.exportText(plan), before);
const again = F.importText(before);
assert.ok(again.plan);
assert.strictEqual(F.exportText(again.plan), before);
eq(F.importText("{").error.key, "err.flow.json");
eq(F.importText('{"format":"mzflow/9"}').error.key, "err.flow.format");

// removing a step removes the references to it; removing an input too
F.removeStep(plan, "index");
assert.ok(problems(plan).some(l => l.startsWith("detect|index|err.flow.port.missing")));
F.removeInput(plan, "input1.raw");
assert.ok(problems(plan).some(l => l.startsWith("convert|raw|err.flow.port.missing")));

// a port that takes several sources keeps a list; a candidate is offered only when it fits
plan = F.newPlan(); F.addStep(plan, reg, "convert.mzml"); F.addStep(plan, reg, "index.mzidx");
const port = F.ports(reg.byId.get("index.mzidx").in)[0];
const c = F.candidates(plan, reg, "index", port);
eq(c.map(x => [x.ref, x.fit]), [["file:input1.raw", "ok"], ["convert.mzml", "ok"]]);
assert.ok(F.candidates(plan, reg, "convert", F.ports(reg.byId.get("convert.mzml").in)[0]).every(x => x.ref !== "index.mzidx"));

// the goal: from raw files alone the identification cannot be reached (the library is always the user's; the query could come from an MSn graph); with spectra and a library it can
plan = F.newPlan(); F.addStep(plan, reg, "convert.mzml");
let g = F.goal(plan, reg);
eq([g.reached, g.canReach, g.missing], [false, false, ["library"]]);
F.addInput(plan, "spectra"); F.addInput(plan, "library");
g = F.goal(plan, reg);
eq([g.reached, g.canReach], [false, true]);
for (const s of ["index.mzidx", "features.detect", "features.align", "formula.ms1", "spectra.match", "annot.level"]) F.addStep(plan, reg, s);
assert.strictEqual(F.goal(plan, reg).reached, true);
// the canvas: the base alone is complete and valid; every template is valid, and each of its steps is a card in one of the five columns
eq(F.check(F.normalize(F.exportPlan(F.basePlan(regAll))), regAll, "native").map(F.problemLine), []);
eq(F.basePlan(regAll).steps.map(s => s.id), ["centroid", "index", "detect", "align", "gapfill"]);
for (const t of F.TEMPLATES) {
  const p = F.templatePlan(regAll, t);
  eq(F.check(F.normalize(F.exportPlan(p)), regAll, "native").map(F.problemLine), []);
  const { nodes } = F.canvasModel({ plan: p, reg: regAll }), cards = nodes.filter(n => n.kind === "step");
  eq(cards.flatMap(n => n.ids).sort(), p.steps.map(s => s.id).sort());
  for (const n of nodes) assert.ok(F.COLUMNS.some(([key]) => key === n.col), `${t.id} ${n.key} ${n.col}`);
}
// the CSV of a result: quotes, doubled quotes, CRLF, a tab-separated file, a missing last newline
eq(F.parseCsv('a,b\r\n"x,1","say ""hi"""\r\n3,4'), [["a", "b"], ["x,1", 'say "hi"'], ["3", "4"]]);
eq(F.parseCsv("a\tb\n1\t2\n"), [["a", "b"], ["1", "2"]]);
eq(F.tableSummary([["id", "mz", "name"], ["1", "100.5", "a"], ["2", "", ""], ["3", "99", "b"]]),
  [{ name: "id", filled: 3, empty: 0, min: 1, max: 3 }, { name: "mz", filled: 2, empty: 1, min: 99, max: 100.5 }, { name: "name", filled: 2, empty: 1 }]);
// every add-on names steps of the registry, and the Attributio steps are all reachable from «Add analysis»
for (const a of F.ADDONS) for (const id of a.steps) assert.ok(F.NAMES[id], a.id + " " + id);
for (const id of ["spectra.chimeric", "formula.ms1", "formula.ms2", "table.match", "spectra.insilico", "rt.predict", "annot.level", "annot.regulatory"]) assert.ok(F.ADDONS.some(a => a.steps.includes(id)), id);
assert.ok(F.viewFor("table") && F.viewFor("annot") && !F.viewFor("raw"));
// the identification views: JSON shapes become tables, the MGF reader keeps title, precursor, RT and peaks; a file is routed to the view that accepts it
eq(F.readCandidates({ hits: [{ query: "q1", name: "A", formula: "C2H6O", score: 0.91234, shared: 3, mass_ppm: 1.234, source: "lib", algorithm: "cosine" }] }).rows, [["q1", "A", "C2H6O", "0.9123", "3", "1.23", "lib", "cosine"]]);
eq(F.readAnnot({ rows: [{ id: "q1", level: "2a", why: "2a", name: "A", gates: [{ id: "score", ok: false, value: 0.5, threshold: 0.7 }] }] }).rows, [["q1", "2a", "2a", "A", "", "score 0.5 / 0.7 (not met)"]]);
function checkStandardIsomers() {
  const isomers = [{ name: "Other A", inchikey: "KEY-A", rt: 0 }, { name: "Other B", inchikey: "KEY-B", rt: 5.1234 }];
  const chosen = { id: "q2", level: "1", why: "standard", name: "Chosen", standard: { isomers } };
  const empty = { ...chosen, id: "q3", standard: { isomers: [] } }, lower = { ...chosen, id: "q4", level: "2a" };
  const table = F.readAnnot({ rows: [empty, chosen, lower] });
  eq(table.head, ["Query", "Level", "Why", "Name", "Analogue", "Gates (value / threshold)", "Isomers that retention time does not exclude"]);
  eq(table.rows[1], ["q2", "1", "standard", "Chosen", "", "", "Other A · KEY-A · 0 min; Other B · KEY-B · 5.1234 min"]);
  for (const i of [0, 2]) eq(table.rows[i][6], "");
  eq(F.readAnnot({ rows: [empty, lower] }).head, table.head.slice(0, 6));
}
checkStandardIsomers();
eq(F.readFormulas({ features: [{ id: "f1", mz: 100, rt: 2, file: "a", scan: 5, result: { chosen: "C5H8", candidates: [{ formula: "C6H10", error_ppm: 1 }, { formula: "C5H8", error_ppm: 0.5, score: 0.8, confidence: "high" }] } }, { id: "f2", mz: 1, rt: 1, error: "err.x" }, { id: "f3", mz: 300, rt: 1, error: "err.comp.many", grid: 3442951, max_grid: 3000000 }] }).rows.map(r => [r[0], r[5], r[9]]), [["f1", "C5H8", ""], ["f2", "", "err.x"], ["f3", "", "Not searched: these elements give 3442951 combinations, over the limit of 3000000. Give fewer elements or lower maxima (the heavy ones count most)."]]);
const fs2 = F.readFormulas({ spectra: [{ query: "s1", precursor: 150.1, peaks: 4, candidates: [{ formula: "C9H10", adduct: "[M+H]+", ppm_ion: 1, n_explained: 1, frac_explained: 0.5, decoy_frac: 0.1, fit: 0.45, ms1_score: 0.7, score: 0.4, fragments: [{ mz: 91.05, intensity: 10, formula: "C7H7", mz_th: 91.054, ppm: 2, loss: "C2H3" }], fragments_without_metal: [{ mz: 61.03, intensity: 5, formula: "C2H5O2", mz_th: 61.028, ppm: 2, loss: "HNaO" }] }] }] });
eq([fs2.head.slice(-5), fs2.rows[0].slice(-5)], [["Share explained", "Share by chance", "Fit with mass errors", "MS1 score", "Score"], ["0.5", "0.1", "0.45", "0.7", "0.4"]]);
eq([fs2.rows.length, fs2.fragments.rows.map(r => r.at(-1))], [1, ["yes", "no, lost the metal"]]);
const mgf = F.readMgf("BEGIN IONS\nTITLE=s1\nPEPMASS=150.1 1000\nCHARGE=1+\nRTINSECONDS=12.5\n91.05 10\n120 5.5\nEND IONS\nBEGIN IONS\nTITLE=s2\nEND IONS\n");
eq([mgf.length, mgf[0].title, mgf[0].pepmass, mgf[0].rt, mgf[0].peaks], [2, "s1", 150.1, 12.5, [[91.05, 10], [120, 5.5]]]);
eq([F.viewFor("candidates", { label: "x.json" }).id, F.viewFor("spectra", { label: "x.mgf" }).id, F.viewFor("annot", { label: "x.csv" }).id], ["candidates", "spectra", "table"]);
console.log("ok");
