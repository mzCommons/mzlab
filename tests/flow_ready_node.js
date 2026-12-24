// The rule of the menu «Add step» (flow/lazy/flow-ready.js): why a step cannot be added, what it needs, and the plan made by adding steps together. Prints ok.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const root = path.join(__dirname, ".."), ctx = vm.createContext({});
for (const f of ["registry", "check", "plan", "inputs", "names", "fix", "ready"]) vm.runInContext(fs.readFileSync(path.join(root, `flow/lazy/flow-${f}.js`), "utf8"), ctx);
const F = ctx.FLOW, reg = F.registry(["steps-1", "steps-attributio-1", "steps-tabui-1", "steps-cli-1"].map(n => JSON.parse(fs.readFileSync(path.join(root, "docs/schemi", n + ".json"), "utf8"))));
const same = (a, b, m) => assert.deepStrictEqual(JSON.parse(JSON.stringify(a)), b, m);
const state = () => ({ plan: F.basePlan(reg), reg, samplesJson: {} }), file = (...names) => names.map(name => ({ name, text: "x", sha256: "ab" }));
const problems = S => F.check(F.normalize(F.exportPlan(S.plan)), reg, "native").map(F.problemLine), ports = (S, id) => F.findStep(S.plan, id).in;
const files = (...f) => { F.openFiles = f.length ? () => f : undefined; }, hr = { kind: "full", ms1: 9, ms2: 9, prof1: { hr: true } }, lr = { kind: "full", ms1: 9, ms2: 9, prof1: { hr: false } };
const libraries = [{ id: "f:1", name: "pack.mzlib", sha256: "cd" }], why = (id, opt) => F.ready(state(), id, opt).why;

// no file open: nothing is refused for the files; the missing files are said in words, the first one can be given
files();
assert.strictEqual(why("formula.ms1"), ""); assert.strictEqual(why("table.match"), "Needs a spectral library");
same(F.ready(state(), "annot.regulatory").give, { key: "library", type: "library", many: true });
assert.strictEqual(why("annot.regulatory"), "Needs a spectral library and a regulatory list");
assert.strictEqual(why("tp.network"), "Needs the parent molecule");
assert.strictEqual(why("structure.draw"), "Not available here");
// the open files
files(lr); assert.strictEqual(why("formula.ms1"), "Needs high-resolution files"); assert.strictEqual(why("annot.level", { libraries }), "Needs high-resolution files"); assert.strictEqual(why("features.companions"), "");
files({ ...hr, ms2: 0 }); for (const id of ["spectra.ms2", "formula.ms2", "table.match"]) assert.strictEqual(why(id, { libraries }), "No MS2 spectra in the open files", id);
files(hr); assert.strictEqual(why("features.companions"), "Needs unit-resolution files"); assert.strictEqual(why("features.mrm"), "No MRM transitions in the open files");
assert.strictEqual(F.ready(state(), "chrom.uv_peaks").give, null, "a file cannot give what the open files do not hold");
// the steps it needs, the shortest way, in the order they read each other
same(F.ready(state(), "formula.ms2").order, ["spectra.ms2", "formula.ms1", "formula.ms2"]);
same(F.ready(state(), "annot.regulatory", { libraries, given: { lists: file("l.mzsus") } }).order, ["table.match", "annot.level", "annot.regulatory"]);
// two tables of one step are two tables
assert.strictEqual(why("features.pair"), "Needs a table of the negative mode");

// each kind of list goes to its own port, whatever the order they are asked in
const given = { suspects: file("s.csv"), lists: file("l.mzsus"), snapshots: file("one.csv", "two.csv"), structure: file("p.json"), "rt.predict.standards": file("rt.csv") };
for (const flip of [false, true]) {
  const S = state(), ids = ["annot.level", "table.match", "annot.hazard", "annot.regulatory", "spectra.match", "spectra.insilico", "rt.predict", "tp.network", "formula.ms2", "table.kinetic_class"];
  const made = F.addMany(S, flip ? ids.reverse() : ids, { given, libraries });
  same(problems(S), []); assert.strictEqual(made.length, new Set(made.map(i => i.step)).size);
  same(ports(S, "table.match").library, ["file:pack.mzlib"]); same(ports(S, "spectra.match").library, ["file:pack.mzlib"]);
  same(ports(S, "screen.suspects").suspects, ["file:s.csv"]); assert.strictEqual(ports(S, "annot.regulatory").lists, "file:l.mzsus"); same(ports(S, "annot.hazard").snapshots, ["file:one.csv", "file:two.csv"]);
  assert.strictEqual(ports(S, "rt.predict").standards, "file:rt.csv"); assert.strictEqual(ports(S, "formula.ms1").features, "gapfill.table");
  same(ports(S, "annot.level").candidates.map(r => F.instanceOf(S.plan, r.split(".")[0]).step), ["table.match@1", "screen.suspects@1"], "library hits and suspects together");
  assert.strictEqual(S.samplesJson["pack.mzlib"], "installed:f:1"); assert.strictEqual(S.plan.inputs.filter(f => f.type === "library").length, 5, "no empty input is left");
}
// every step that says it can be added, together: a plan with nothing to fix
for (const col of ["find", "align", "identify", "export"]) {
  const S = state(), ids = reg.steps.filter(s => s.id !== "meta.compare" && F.stageOf(s.id) === col && !F.ready(S, s.id, { given, libraries }).why).map(s => s.id);
  F.addMany(S, ids, { given, libraries }); same(problems(S), [], col); for (const id of ids) assert(F.findStep(S.plan, id), id);
}
// a file given later takes the place of the empty input of a template
{
  const S = state(); F.addStep(S.plan, reg, "table.match"); same(ports(S, "table.match").library, ["file:input1.library"]);
  F.addMany(S, ["spectra.match"], { given: { library: file("mine.msp") } }); same([ports(S, "table.match").library, ports(S, "spectra.match").library], [["file:mine.msp"], ["file:mine.msp"]]);
  assert(!S.plan.inputs.some(f => f.name === "input1.library"));
}
// a step that is not ready adds nothing; the sample list of the open files is written with the steps
{
  const S = state(), n = S.plan.steps.length; same(F.addMany(S, ["formula.ms1", "table.match"], {}), []); assert.strictEqual(S.plan.steps.length, n);
  F.addMany(S, ["table.filter"], { samples: { doc: { a: 1 }, json: "{}", sha256: "ef" } }); same([S.plan.inputs.at(-1).sha256, S.samplesJson[S.plan.inputs.at(-1).name]], ["ef", "{}"]);
}
console.log("ok");
