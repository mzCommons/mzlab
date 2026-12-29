// The assistant's `flow_set_param` on the real registry: a value that does not fit is refused with what the parameter takes and the plan stays as it was; every parameter of every step can still be set.
// Prints {steps, set, refused}: tests/test_llm_set_param.py.
const fs = require("fs"), vm = require("vm"), path = require("path"), assert = require("assert");
const root = path.join(__dirname, ".."), ctx = vm.createContext({ console });
for (const f of ["registry", "check", "plan", "inputs", "names", "fix", "ready", "llm-ui", "llm-libraries", "llm-tools"]) vm.runInContext(fs.readFileSync(path.join(root, `flow/lazy/flow-${f}.js`), "utf8"), ctx);
const F = ctx.FLOW, reg = F.registry(["steps-1", "steps-attributio-1", "steps-tabui-1", "steps-cli-1"].map(n => JSON.parse(fs.readFileSync(path.join(root, "docs/schemi", n + ".json"), "utf8"))));
if (!F.validate) F.validate = (/** @type {any} */ plan, /** @type {any} */ r) => F.check(F.normalize(F.exportPlan(plan)), r, "native");

const page = () => {
  const S = { plan: F.basePlan(reg), reg, history: [], refresh() {} };
  return { S, T: F.llmTools({ S, runs: { running: false, states: {} }, edited() {}, results: { tools: {} } }) };
};
/** a value each kind of parameter takes and one it does not */
const fits = p => {
  if (p.enum) return p.enum[p.enum.length - 1];
  if (p.type === "boolean") return !p.default;
  if (p.type === "string") return p["x-liste"] === "unit" ? "C4H8O2" : "x";
  if (p.type === "array") return [1000, 2000];
  return p.maximum != null ? p.maximum : p.minimum != null ? p.minimum + 1 : 1;
};
const wrong = p => p.enum ? ["not one of them"] : p.type === "boolean" ? ["yes please"] : p.type === "string" ? [{ a: 1 }, ...(p["x-liste"] === "unit" ? ["x"] : [])] : p.type === "array" ? [[5]]
  : ["ten", ...(p.maximum != null ? [p.maximum + 1] : []), ...(p.minimum != null ? [p.minimum - 1] : [])];

(async () => {
  const n = { steps: 0, set: 0, refused: 0 };
  for (const step of reg.steps) {
    const { S, T } = page(), added = await T.call("flow_add_step", { step: step.id });
    assert(added.ok, step.id + " " + JSON.stringify(added));
    const id = added.content.instance; n.steps++;
    for (const [name, p] of F.declared(step, F.effective(F.instanceOf(S.plan, id), step).algorithm)) {
      const at = `${step.id} ${name}`;
      for (const v of wrong(p)) {
        const before = JSON.stringify(S.plan), r = await T.call("flow_set_param", { instance: id, step: step.id, name, value: v });
        assert(!r.ok && r.content.error_key.startsWith("err.flow.param."), at + " " + JSON.stringify([v, r]));
        assert(r.content.params.takes, at + ": the model must read what it takes");
        if (p["x-liste"] === "unit") assert(r.content.params.takes.examples.length, at + ": the model must read the known units");
        assert.strictEqual(JSON.stringify(S.plan), before, at + ": a refused value changed the plan"); n.refused++;
      }
      const v = fits(p), r = await T.call("flow_set_param", { instance: id, step: step.id, name, value: v });
      assert(r.ok, at + " " + JSON.stringify([v, r])); n.set++;
    }
    const before = JSON.stringify(S.plan);
    const no = await T.call("flow_set_param", { instance: id, step: step.id, name: "no_such_name", value: 1 });
    assert(!no.ok && no.content.error_key === "err.flow.param.unknown" && Array.isArray(JSON.parse(JSON.stringify(no.content.params.names))), step.id + " " + JSON.stringify(no));
    for (const name of ["algorithm", "preset"]) {
      const r = await T.call("flow_set_param", { instance: id, step: step.id, name, value: "no_such_name" });
      assert(!r.ok, `${step.id}: an unknown ${name} must be refused ${JSON.stringify(r)}`);
    }
    assert.strictEqual(JSON.stringify(S.plan), before, step.id + ": a refused edit changed the plan");
  }
  console.log(JSON.stringify(n));
})().catch(e => { console.error(e); process.exit(1); });
