// @ts-check
// Flow (administrator mode): the plan as the page edits it (a plain mzflow/2 object): adding, wiring and removing steps, the canonical export, the import, and
// the goal check (can the chain reach the identification). No DOM. Rules of fit are those of flow-registry.js; the validity of the whole plan is flow-check.js.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  // v1 decision (docs/agenti/flow-ux.md, easy to change): the goal of a chain is the step that grades an identification
  F.GOAL_STEPS = ["annot.level"];

  F.newPlan = () => ({ format: "mzflow/2", program: { name: "mzLab", version: String(/** @type {any} */ (globalThis).MZLAB_VERSION || "") }, inputs: [], steps: [] });
  /** the instance of a plan with that id @param {any} plan @param {string} id */
  F.instanceOf = (plan, id) => plan.steps.find((/** @type {any} */ s) => s.id === id);
  /** `det`, `det2`... for a step id: short, unique in the plan @param {any} plan @param {string} stepId */
  F.freshId = (plan, stepId) => {
    const parts = stepId.split("."), last = parts[parts.length - 1];
    const base = (F.TYPES[last] ? parts[0] : last).replace(/[^a-z0-9]/gi, "").slice(0, 8) || "step";
    let id = base;
    for (let n = 2; F.instanceOf(plan, id) || plan.inputs.some((/** @type {any} */ f) => f.name === id); n++) id = base + n;
    return id;
  };
  /** the ids of the instances that read, directly or not, from `id` @param {any} plan @param {string} id */
  const downstream = (plan, id) => {
    const out = new Set([id]);
    for (let grew = true; grew;) {
      grew = false;
      for (const s of plan.steps) if (!out.has(s.id) && Object.values(s.in || {}).flat().some((/** @type {any} */ r) => out.has(String(r).split(".")[0]) && !String(r).startsWith("file:"))) { out.add(s.id); grew = true; }
    }
    return out;
  };
  /** the name of what a port needs: two ports with one name can read the same file. The type `library` holds three kinds of file (spectra, suspects, regulatory lists), so its ports go by
   * their own name @param {string} stepId @param {FlowPort} port */
  F.needKey = (stepId, port) => (port.type === "library" ? port.name : port.type === "structure" || port.type === "design" ? port.type : `${stepId}.${port.name}`);
  const HITS = ["table.match", "spectra.match", "spectra.insilico"];
  /** the steps that may feed a port by themselves, the first is preferred; [] = only a file of the user. The type alone does not say it: a report can hold anything. A port not listed takes any output that fits */
  F.SOURCES = /** @type {Record<string, string[]>} */ ({
    "annot.level.candidates": [...HITS, "screen.suspects"], "rt.predict.candidates": [...HITS, "screen.suspects"], "rt.predict.standards": [], "spectra.insilico.suspects": ["screen.suspects"], "structure.moiety.candidates": [],
    "annot.regulatory.annot": ["annot.level"], "features.pair.pos": ["features.gapfill"], "features.pair.neg": ["features.gapfill"], "features.union.table": ["features.gapfill", "tp.suspects"], "tp.chains.union": ["features.union"], "tp.chains.areas": ["quant.targets"],
    "msn.library_export.graph": ["spectra.msn_graph"], "msn.table_export.graph": ["spectra.msn_graph"], "msn.figure.graph": ["spectra.msn_graph"], "report.methods.run": [],
    "quant.calibrate.curves": [], "quant.curve.responses": [], "quant.curve.standards": [], "quant.semi_estimate.standards": [], "quant.kinetics.areas": ["quant.targets"], "quant.competition.runs": [], "quant.competition.areas": ["quant.targets"], "quant.targets.targets": ["features.union"],
  });
  // outputs made beside the main one: chosen by hand, never guessed
  const ASIDE = ["table.kinetic_class.features", "qc.mass_accuracy.table", "quant.targets.log"];
  /** may the page wire the output `out` of the step `from` to a port of the step `to` by itself? @param {string} from @param {FlowPort} out @param {string} to @param {FlowPort} port */
  F.feeds = (from, out, to, port) => {
    const only = F.SOURCES[F.needKey(to, port)];
    return F.wireable(out, port) && !ASIDE.includes(`${from}.${out.name}`) && (only ? only.includes(from) : port.type !== "table" || out.type !== "report");
  };
  const baseOf = (/** @type {any} */ inst) => String(inst.step).split("@")[0];
  /** what the steps that read an input file take it for (F.needKey) @param {any} plan @param {any} reg @param {string} name @returns {string[]} */
  F.usesOf = (plan, reg, name) => plan.steps.flatMap((/** @type {any} */ s) => { const step = stepOfInstance(reg, s); return step ? F.ports(step.in).filter((/** @type {FlowPort} */ p) => F.refs(s, p.name).includes("file:" + name)).map((/** @type {FlowPort} */ p) => F.needKey(step.id, p)) : []; });
  /** what can feed a port: the input files and the outputs of the other instances (not those that read from this one), each with how it fits
   * @param {any} plan @param {any} reg @param {string} id the instance @param {FlowPort} port @returns {{ref: string, label: string, type: string, many: boolean, fit: string, sure: boolean}[]} `sure`: the page may choose it by itself (F.wireable) */
  F.candidates = (plan, reg, id, port) => {
    const out = [], after = downstream(plan, id), reader = F.instanceOf(plan, id), to = reader ? baseOf(reader) : "", key = to && F.needKey(to, port), own = port.type === "library" || !!F.SOURCES[key];
    // a file read as something else (a spectral library, for a port that wants a regulatory list) can be chosen, not guessed
    const kin = (/** @type {string} */ name) => { const uses = to && own ? F.usesOf(plan, reg, name) : []; return !uses.length || uses.includes(key); };
    for (const f of plan.inputs) if (f.type && F.TYPES[f.type] && (port.name === "imported" || !F.importedList(plan, f.name))) out.push({ ref: "file:" + f.name, label: f.name, type: f.type, many: false, fit: F.fit(reg, f.type, port), sure: kin(f.name) });
    for (const s of plan.steps) {
      const step = reg.byId.get(s.step.split("@")[0]);
      if (!step || after.has(s.id)) continue;
      for (const p of F.ports(step.out)) out.push({ ref: s.id + "." + p.name, label: `${s.id}.${p.name}`, type: p.type, many: p.many, fit: F.fit(reg, p.type, port), sure: to ? F.feeds(step.id, p, to, port) : F.wireable(p, port) });
    }
    return out.filter(c => c.fit !== "no");
  };
  /** the step an instance means @param {any} reg @param {any} inst */
  const stepOfInstance = (reg, inst) => reg.byId.get(inst.step.split("@")[0]);
  F.stepOfInstance = stepOfInstance;
  /** the output of a step that takes the MS2 spectra of the scan files of the plan, added before `inst`; "" when the plan has no scan files @param {any} plan @param {any} reg @param {any} inst */
  const ms2Of = (plan, reg, inst) => {
    const step = reg.byId.get("spectra.ms2"), source = step && F.ports(step.in).find((/** @type {FlowPort} */ p) => p.name === "source");
    if (!source || inst.step.startsWith("spectra.ms2@") || !F.candidates(plan, reg, "", source).some((/** @type {any} */ c) => c.fit === "ok")) return "";
    const made = F.addStep(plan, reg, "spectra.ms2");
    plan.steps.splice(plan.steps.indexOf(made), 1);
    plan.steps.splice(plan.steps.indexOf(inst), 0, made);
    return made.id + ".spectra";
  };
  /** the GNPS files need spectra that know their row (FEATURE_ID): `spectra.ms2` of the plan reads the CSV of the same table, added when the plan has none; what the user wired stays @param {any} plan @param {any} reg @param {any} inst */
  const rowsOfMs2 = (plan, reg, inst) => {
    const at = (/** @type {string} */ port) => String(F.refs(inst, port)[0] || ""), ms2 = F.instanceOf(plan, at("spectra").split(".")[0]), table = at("table");
    if (!ms2 || baseOf(ms2) !== "spectra.ms2" || F.refs(ms2, "features").length || !table) return;
    const csv = plan.steps.find((/** @type {any} */ s) => baseOf(s) === "export.table_csv" && F.refs(s, "table")[0] === table) || F.addStep(plan, reg, "export.table_csv");
    csv.in.table = table;
    ms2.in.features = csv.id + ".report";
    // a step stands after the ones it reads
    if (plan.steps.indexOf(csv) > plan.steps.indexOf(ms2)) { plan.steps.splice(plan.steps.indexOf(csv), 1); plan.steps.splice(plan.steps.indexOf(ms2), 0, csv); }
  };
  /** the candidate to wire: the step F.SOURCES names first, else the latest @param {any} plan @param {string} key @param {any[]} list */
  const preferred = (plan, key, list) => {
    const from = (/** @type {any} */ c) => { const i = F.instanceOf(plan, c.ref.split(".")[0]); return i ? baseOf(i) : ""; };
    for (const id of F.SOURCES[key] || []) { const hit = list.filter(c => from(c) === id).pop(); if (hit) return hit; }
    return list[list.length - 1];
  };
  /** wires each required input to the latest output that fits (a direct fit before a conversion); optional ports stay empty. `reader`: an instance that will read this one, so nothing made from it can feed this one
   * `given`: the files the user gave, by what they are for (F.needKey), as lists of references
   * @param {any} plan @param {any} reg @param {any} inst @param {string} [reader] @param {Record<string, string[]>} [given] */
  F.autoWire = (plan, reg, inst, reader, given = {}) => {
    const step = stepOfInstance(reg, inst), late = reader ? downstream(plan, reader) : new Set(), took = /** @type {Map<string, string>} */ (new Map());
    inst.in = inst.in || {};
    for (const port of F.ports(step.in).filter((/** @type {FlowPort} */ p) => !p.optional)) {
      const key = F.needKey(step.id, port), mine = given[key];
      if (mine && mine.length) { F.setPort(inst, port, mine); continue; }
      // two ports of one type want two things (the table of each polarity): the second does not repeat the first
      const c = F.candidates(plan, reg, inst.id, port).filter((/** @type {any} */ x) => x.sure && !(x.many && !port.many) && !late.has(x.ref.split(".")[0]) && took.get(x.ref) !== port.type);
      const best = preferred(plan, key, c.filter((/** @type {any} */ x) => x.fit === "ok")) || c.pop();
      // spectra come from the MS2 scans of the files of the plan; without files, from a file of spectra like the other inputs
      const ms2 = !best && port.type === "spectra" ? ms2Of(plan, reg, inst) : "";
      // nothing in the plan can feed a file-like port: the plan gets the input it needs, so a first step is one click
      const made = ms2 ? ms2 : !best && F.INPUT_TYPES.includes(port.type) ? "file:" + F.addInput(plan, port.type).name : null;
      if (best || made) { const ref = best ? best.ref : /** @type {string} */ (made); inst.in[port.name] = port.many ? [ref] : ref; took.set(ref, port.type); }
    }
  };
  /** the formulas of the plan feed its level step, whichever of the two is added first: the port is optional (a library match needs none), but only they give Level 4 @param {any} plan @param {any} reg */
  const feedLevel = (plan, reg) => {
    const level = plan.steps.find((/** @type {any} */ s) => s.step.split("@")[0] === "annot.level"), port = level && F.ports(stepOfInstance(reg, level).in).find((/** @type {FlowPort} */ p) => p.name === "formulas");
    if (!port || level.in.formulas) return;
    const from = F.candidates(plan, reg, level.id, port).filter((/** @type {any} */ c) => c.fit === "ok").pop();
    if (from) level.in.formulas = from.ref;
  };
  /** the level step reads library hits and suspects together: the step `inst` just added joins what the level has, whichever came first; the wiring of the user stays @param {any} plan @param {any} reg @param {any} inst */
  const joinLevel = (plan, reg, inst) => {
    const find = (/** @type {string} */ id) => plan.steps.find((/** @type {any} */ s) => baseOf(s) === id), level = find("annot.level"), screen = find("screen.suspects");
    if (!level) return;
    const port = F.ports(stepOfInstance(reg, level).in).find((/** @type {FlowPort} */ p) => p.name === "candidates"), refs = F.refs(level, "candidates");
    const reads = (/** @type {string} */ r) => { const i = F.instanceOf(plan, r.split(".")[0]); return r.startsWith("file:") || !i ? "" : baseOf(i); };
    const late = downstream(plan, level.id), out = (/** @type {any} */ i) => `${i.id}.${F.ports(stepOfInstance(reg, i).out).find((/** @type {FlowPort} */ p) => p.type === "candidates").name}`;
    if (HITS.includes(baseOf(inst)) && refs.length && refs.every((/** @type {string} */ r) => reads(r) === "screen.suspects") && !late.has(inst.id)) F.setPort(level, port, [out(inst), ...refs]);
    else if (screen && [level, screen].includes(inst) && !refs.includes(out(screen)) && !late.has(screen.id)) F.setPort(level, port, [...refs, out(screen)]);
  };
  /** adds a step at the end, wired; returns its instance @param {any} plan @param {any} reg @param {string} stepId @param {string} [reader] the instance it is added for (F.autoWire) @param {Record<string, string[]>} [given] files of the user (F.autoWire) */
  F.addStep = (plan, reg, stepId, reader, given) => {
    const step = reg.byId.get(stepId), inst = { id: F.freshId(plan, stepId), step: `${stepId}@${step.version}`, in: {} };
    plan.steps.push(inst);
    F.autoWire(plan, reg, inst, reader, given);
    feedLevel(plan, reg); joinLevel(plan, reg, inst);
    if (stepId === "export.fbmn_bundle") rowsOfMs2(plan, reg, inst);
    // a node made after the files are open starts with what they say (preset; the polarity and the unit resolution come through F.defaults); the form shows it and changes it
    if (F.inheritPreset) F.inheritPreset(inst, step);
    return inst;
  };
  /** features.union per polarity from one table list: a `+` node and a `-` node read the same sources and keep every other parameter; an `any` node becomes the `+` one.
   * Returns the id of the added node, or "" when the instance is no union @param {any} plan @param {any} inst */
  F.splitPolarity = (plan, inst) => {
    if (!inst.step.startsWith("features.union@")) return "";
    const own = (inst.params || {}).polarity, from = own === "-" ? "-" : "+", to = from === "+" ? "-" : "+", id = F.freshId(plan, "features.union");
    inst.params = { ...(inst.params || {}), polarity: from };
    plan.steps.splice(plan.steps.indexOf(inst) + 1, 0, { id, step: inst.step, in: JSON.parse(JSON.stringify(inst.in || {})), params: { ...inst.params, polarity: to }, ...(inst.user ? { user: [...inst.user] } : {}) });
    return id;
  };
  /** removes an instance and every reference to it @param {any} plan @param {string} id */
  F.removeStep = (plan, id) => {
    plan.steps = plan.steps.filter((/** @type {any} */ s) => s.id !== id);
    if (plan.final_table === id) delete plan.final_table;
    for (const s of plan.steps) for (const [port, v] of Object.entries(s.in || {})) {
      const keep = [].concat(/** @type {any} */ (v)).filter((/** @type {any} */ r) => r.startsWith("file:") || r.split(".")[0] !== id);
      if (keep.length) s.in[port] = Array.isArray(v) ? keep : keep[0]; else delete s.in[port];
    }
  };
  /** moves an instance one place up (-1) or down (+1) in the list @param {any} plan @param {string} id @param {number} by */
  F.moveStep = (plan, id, by) => {
    const k = plan.steps.findIndex((/** @type {any} */ s) => s.id === id), j = k + by;
    if (k < 0 || j < 0 || j >= plan.steps.length) return false;
    [plan.steps[k], plan.steps[j]] = [plan.steps[j], plan.steps[k]];
    return true;
  };
})();
