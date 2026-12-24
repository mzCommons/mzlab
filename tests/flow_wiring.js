// How the page wires a step by itself (flow/lazy/flow-plan.js `autoWire`, flow-fix.js): only what a port reads, never a circle. Exit code 1 on the first failure.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const eq = (a, b) => assert.strictEqual(JSON.stringify(a), JSON.stringify(b));
const root = path.resolve(__dirname, "..");
const ctx = vm.createContext({});
for (const f of ["registry", "check", "plan", "inputs", "names", "fix"]) vm.runInContext(fs.readFileSync(path.join(root, "flow/lazy/flow-" + f + ".js"), "utf8"), ctx);
const F = ctx.FLOW;
const reg = F.registry(["steps-1", "steps-attributio-1", "steps-tabui-1", "steps-cli-1"].map(n => JSON.parse(fs.readFileSync(path.join(root, "docs/schemi", n + ".json"), "utf8"))));

// the page wires by itself only what the port reads: not a report that holds something else (the ion groups are a report, like the CSV of a table)
{
  const by = id => F.templatePlan(reg, F.TEMPLATES.find(t => t.id === id));
  for (const id of ["identify", "targeted"]) {
    // the formulas and the names are of the rows of the same table, so the level step can join them
    const p = by(id), match = F.findStep(p, "table.match");
    eq(F.findStep(p, "formula.ms1").in, { features: "gapfill.table", index: ["index.index"] });
    eq([match.in.table, match.in.index], ["gapfill.table", ["index.index"]]);
    eq(F.findStep(p, "annot.level").in.candidates, [match.id + ".hits"]);
    assert.ok(!p.inputs.some(f => f.type === "spectra"), id);
  }
  // spectra are the MS2 scans of the files of the plan, taken before the step that reads them
  const p = F.basePlan(reg); F.addStep(p, reg, "spectra.match");
  const at = s => p.steps.indexOf(F.findStep(p, s));
  eq([F.findStep(p, "spectra.match").in.query, F.findStep(p, "spectra.ms2").in.source], ["ms2.spectra", ["centroid.mzml"]]);
  assert.ok(at("spectra.ms2") < at("spectra.match"));
  // a plan with no scan file still asks for a file of spectra
  const alone = F.newPlan(); F.addStep(alone, reg, "spectra.match");
  eq(F.findStep(alone, "spectra.match").in.query, "file:input1.spectra");
}
// a value set in the form is the person's (`user`), one a template writes is the plan's; taking a value away takes its name away, and the reader keeps the rest
{
  const plan = F.basePlan(reg), detect = F.findStep(plan, "features.detect"), step = reg.byId.get("features.detect");
  F.setParam(detect, step, "floor", 5000); F.setParam(detect, step, "min_points", 9, false);
  eq(F.exportPlan(plan).steps.find(s => s.id === "detect").user, ["floor"]);
  eq(F.importText(F.exportText(plan)).plan.steps.find(s => s.id === "detect").user, ["floor"]);
  F.setParam(detect, step, "floor", 6000, false);
  eq(detect.user, undefined);
  F.setParam(detect, step, "floor", 5000); F.setParam(detect, step, "floor", null); F.setParam(detect, step, "min_points", null);
  eq([detect.user, detect.params], [undefined, undefined]);
  for (const wrong of ['"floor"', "[1]"]) eq(F.importText(`{"format":"mzflow/2","inputs":[],"steps":[{"id":"a","step":"index.mzidx@1","in":{},"user":${wrong}}]}`).error.key, "err.flow.shape");
}
// the fix buttons, pressed until nothing is left to fix, never close a circle nor add a step twice
{
  F.message = p => p.key;
  for (const a of F.ADDONS) {
    const S = { plan: F.basePlan(reg), reg }; F.addAddon(S, a);
    let left = [];
    for (let k = 0; k < 8; k++) {
      left = F.check(F.normalize(F.exportPlan(S.plan)), reg, "native");
      const fix = left.map(p => F.friendly(S, p).fix).find(Boolean);
      if (!fix) break;
      fix.run();
    }
    eq([a.id, left.map(F.problemLine)], [a.id, []]);
    const names = S.plan.steps.map(s => s.step); eq([a.id, names.length], [a.id, new Set(names).size]);
  }
  const S = { plan: F.basePlan(reg), reg }; F.addAddon(S, F.ADDONS.find(a => a.id === "tpfilter"));
  for (let k = 0; k < 3; k++) F.friendly(S, F.check(F.normalize(F.exportPlan(S.plan)), reg, "native")[0]).fix.run();
  // the filter and the link read the hypotheses of the one prediction step
  eq([F.findStep(S.plan, "tp.link").in.hypotheses, F.findStep(S.plan, "tp.filter").in.hypotheses], ["generate.hypotheses", "generate.hypotheses"]);
}
console.log("ok");
