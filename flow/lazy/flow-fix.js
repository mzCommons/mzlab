// @ts-check
// Flow (administrator mode): the plan model of the canvas. The base chain, add-on analyses, templates, the cards of the canvas and their columns, friendly texts for the
// problems of a node and the one-click fixes that go with them. No DOM here.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const last = (/** @type {any} */ a) => a[a.length - 1];

  /** the plan with the base chain connected, default settings @param {any} reg */
  F.basePlan = reg => {
    const plan = F.newPlan();
    for (const g of F.BASE) for (const id of g.steps) F.addStep(plan, reg, id);
    return plan;
  };
  /** @param {any} plan @param {string} stepId the instance of a step, if the plan has one */
  F.findStep = (plan, stepId) => plan.steps.find((/** @type {any} */ s) => s.step.split("@")[0] === stepId);

  /** adds an add-on: the steps it lacks, each wired to what fits; returns the last instance added @param {any} S @param {any} addon */
  F.addAddon = (S, addon) => {
    let made = null;
    for (const id of addon.steps) if (!F.findStep(S.plan, id)) made = F.addStep(S.plan, S.reg, id);
    return made;
  };
  /** the filter of the rows reads the table of the alignment, not the registry of the filters of the TP chain (the last table the add-ons made) @param {any} plan @param {any} reg */
  const wireReliable = (plan, reg) => {
    const rel = F.findStep(plan, "table.filter"), gap = F.findStep(plan, "features.gapfill"), rstep = rel && reg.byId.get("table.filter");
    const tport = rstep && F.ports(rstep.in).find((/** @type {FlowPort} */ x) => x.name === "table");
    if (rel && gap && tport) F.setPort(rel, tport, [`${gap.id}.table`]);
  };
  /** explicit wiring of a template, by step id: {"features.union": {table: ["features.gapfill.table"]}}, "file:samples" is the first input of that type; a reference to a step the plan lacks leaves the port as it was
   * @param {any} plan @param {any} reg @param {Record<string, Record<string, string[]>>} wire */
  const wireTemplate = (plan, reg, wire) => {
    for (const [stepId, ports] of Object.entries(wire)) {
      const inst = F.findStep(plan, stepId), step = inst && reg.byId.get(stepId);
      if (!inst || !step) continue;
      for (const [name, refs] of Object.entries(ports)) {
        const port = F.ports(step.in).find((/** @type {FlowPort} */ x) => x.name === name);
        const made = refs.map(r => {
          if (r.startsWith("file:")) { const f = plan.inputs.find((/** @type {any} */ x) => x.type === r.slice(5)); return f ? "file:" + f.name : ""; }
          const at = r.lastIndexOf("."), from = F.findStep(plan, r.slice(0, at));
          return from ? `${from.id}.${r.slice(at + 1)}` : "";
        });
        if (port && made.every(Boolean)) F.setPort(inst, port, made);
      }
    }
  };
  /** a plan for a template: the base, then its add-ons @param {any} reg @param {any} tpl */
  F.templatePlan = (reg, tpl) => {
    // a template with its own steps (the MSn infusion) does not start from the feature-table base
    const S = { plan: tpl.steps ? F.newPlan() : F.basePlan(reg), reg };
    for (const id of tpl.steps || []) F.addStep(S.plan, reg, id);
    for (const a of tpl.addons) F.addAddon(S, F.ADDONS.find((/** @type {any} */ x) => x.id === a));
    // the hypotheses read the polarity and the resolution of the files unless the plan writes them: the index goes in
    const gen = F.findStep(S.plan, "tp.generate"), idx = F.findStep(S.plan, "index.mzidx"), gstep = gen && reg.byId.get("tp.generate");
    const iport = gstep && F.ports(gstep.in).find((/** @type {FlowPort} */ x) => x.name === "index");
    if (gen && idx && iport && !gen.in.index) F.setPort(gen, iport, [`${idx.id}.index`]);
    // the network reads the rows of the link (a filter keeps a view, not a table) and the same sample list, for the time course
    const net = F.findStep(S.plan, "tp.network"), link = F.findStep(S.plan, "tp.link"), nstep = net && reg.byId.get("tp.network");
    if (net && link && nstep) for (const [name, ref] of [["table", link.id + ".tp"], ["samples", link.in.samples]]) {
      const port = F.ports(nstep.in).find((/** @type {FlowPort} */ x) => x.name === name);
      if (port && ref) F.setPort(net, port, [].concat(ref));
    }
    wireReliable(S.plan, reg);
    for (const id of tpl.tail || []) if (!F.findStep(S.plan, id)) F.addStep(S.plan, reg, id);
    wireTemplate(S.plan, reg, tpl.wire || {});
    for (const [stepId, preset] of Object.entries(tpl.presets || {})) { const inst = F.findStep(S.plan, stepId); if (inst) F.setPreset(inst, preset); }
    // the settings a template starts with, by step id: {"table.filter": {blank_ratio: 3}}
    for (const [stepId, values] of Object.entries(tpl.params || {})) {
      const inst = F.findStep(S.plan, stepId), step = inst && reg.byId.get(stepId);
      if (inst && step) for (const [name, v] of Object.entries(values)) F.setParam(inst, step, name, v, false);
    }
    return S.plan;
  };
  /** has the plan anything beyond the base? (a plan without the base chain has its own steps) @param {any} plan */
  F.hasAddons = plan => !F.findStep(plan, "index.mzidx") || plan.steps.some((/** @type {any} */ s) => !F.BASE.some((/** @type {any} */ g) => g.steps.includes(s.step.split("@")[0])));

  /** steps that could take the output of `inst` as a required input: the proposals of «Add next step» @param {any} S @param {any} inst */
  F.nextSteps = (S, inst) => {
    const step = F.stepOf ? F.stepOf(S.reg, inst) : S.reg.byId.get(inst.step.split("@")[0]), outs = F.ports(step.out), res = [];
    for (const cand of S.reg.steps) {
      if (cand.id === "meta.compare") continue;
      for (const port of F.ports(cand.in)) {
        const o = outs.find((/** @type {FlowPort} */ p) => F.fit(S.reg, p.type, port) === "ok" && F.feeds(step.id, p, cand.id, port));
        if (o && !port.optional) { res.push({ step: cand, port, out: o }); break; }
      }
    }
    return res;
  };
  /** adds the step and connects the port to `inst`'s output @param {any} S @param {any} inst @param {any} next one of nextSteps */
  F.addNext = (S, inst, next) => {
    const made = F.addStep(S.plan, S.reg, next.step.id);
    F.setPort(made, next.port, next.port.many ? [`${inst.id}.${next.out.name}`] : [`${inst.id}.${next.out.name}`]);
    return made;
  };

  /** the friendly text of a problem of a node and, when there is one, the fix @param {any} S @param {any} p problem {instance, port, key, params} */
  F.friendly = (S, p) => {
    const inst = F.instanceOf(S.plan, p.instance), step = inst && (F.stepOf ? F.stepOf(S.reg, inst) : S.reg.byId.get(inst.step.split("@")[0]));
    if (p.key === "err.flow.port.missing" && step) {
      const port = F.ports(step.in).find((/** @type {FlowPort} */ x) => x.name === p.port);
      if (port) {
        const need = F.NEEDS[F.needKey(step.id, port)], what = need ? need.words : F.INPUT_NAMES[port.type] ? F.INPUT_NAMES[port.type].toLowerCase() : port.title.toLowerCase(), fix = fixFor(S, inst, port), prod = F.INPUT_TYPES.includes(port.type) || (fix && fix.label.startsWith("Connect")) ? null : producerOf(S, port, step.id);
        return { text: prod ? `Needs ${what}: it comes from “${F.nameOf(prod.id)[0]}”, which this plan does not have yet.` : `Needs ${what}.`, fix };
      }
    }
    return { text: F.message(p), fix: null };
  };
  /** the output of `step` the page may wire to the port by itself @param {any} S @param {any} step @param {FlowPort} port @param {string} to the step of the port */
  const outputFor = (S, step, port, to) => F.ports(step.out).find((/** @type {FlowPort} */ o) => F.fit(S.reg, o.type, port) === "ok" && F.feeds(step.id, o, to, port));
  /** the first step the plan lacks that makes what the port reads @param {any} S @param {FlowPort} port @param {string} to the step of the port */
  const producerOf = (S, port, to) => F.makersOf(S, port, to).find((/** @type {any} */ s) => !F.findStep(S.plan, s.id));
  /** the steps that make what a port reads, the one to propose first in front: F.SOURCES, then the analyses, then the others @param {any} S @param {FlowPort} port @param {string} to the step of the port @returns {any[]} */
  F.makersOf = (S, port, to) => {
    const first = [...(F.SOURCES[F.needKey(to, port)] || []), ...F.ADDONS.flatMap((/** @type {any} */ a) => a.steps)], rank = (/** @type {any} */ s) => { const k = first.indexOf(s.id); return k < 0 ? first.length : k; };
    return S.reg.steps.filter((/** @type {any} */ s) => s.id !== "meta.compare" && s.id !== to && !!outputFor(S, s, port, to)).sort((/** @type {any} */ a, /** @type {any} */ b) => rank(a) - rank(b));
  };
  /** @param {any} S @param {any} inst @param {FlowPort} port */
  const fixFor = (S, inst, port) => {
    const to = inst.step.split("@")[0];
    if (F.INPUT_TYPES.includes(port.type)) {
      // a sample list is filled from the files open in Data in the same click when there are any
      const data = port.type === "samples" && F.samplesFromData ? F.samplesFromData() : null;
      return { label: data ? "Add sample list from Data" : `Add ${((F.NEEDS[F.needKey(to, port)] || {}).title || F.INPUT_NAMES[port.type]).toLowerCase()}`, run() {
        const input = F.addInput(S.plan, port.type); F.setPort(inst, port, ["file:" + input.name]);
        if (data) void F.samplesSet(S, input, data).then(() => { if (S.redraw) S.redraw(); });
      } };
    }
    // the plan may have it already (a step added after this one)
    const have = F.candidates(S.plan, S.reg, inst.id, port).filter((/** @type {any} */ c) => c.fit === "ok" && c.sure && !(c.many && !port.many)).pop();
    if (have) return { label: `Connect “${F.nameOf((F.instanceOf(S.plan, have.ref.split(".")[0]) || { step: "" }).step.split("@")[0])[0]}”`, run() { F.setPort(inst, port, [have.ref]); } };
    const prod = producerOf(S, port, to);
    if (!prod) return null;
    return { label: `Add “${F.nameOf(prod.id)[0]}”`, run() {
      // what reads from this step (a network made from the link) cannot feed the step added for it: that would be a circle
      const made = F.addStep(S.plan, S.reg, prod.id, inst.id), o = /** @type {FlowPort} */ (outputFor(S, prod, port, to));
      F.setPort(inst, port, [`${made.id}.${o.name}`]);
    } };
  };

  /** the Data files in profile (the first scan of the mixed ones too), by name: what the centroid step is for */
  const profileNames = () => {
    const have = new Set(F.dataFiles()), all = typeof ST !== "undefined" && Array.isArray(ST.files) ? ST.files : [];
    return all.filter((/** @type {any} */ f) => have.has(F.diskOf(f.name)) && (f.spectrum_mode === "profile" || f.spectrum_mode === "mixed")).map((/** @type {any} */ f) => F.diskOf(f.name));
  };
  /** puts «Centroid spectra» between the files and the index: it takes what the index took, the index takes its output @param {any} S */
  const addCentroid = (/** @type {any} */ S) => {
    const idx = F.findStep(S.plan, "index.mzidx");
    if (!idx || F.findStep(S.plan, "spectra.centroid")) return null;
    const cen = F.addStep(S.plan, S.reg, "spectra.centroid"), took = idx.in.source;
    cen.in.source = [].concat(took || []);
    idx.in.source = Array.isArray(took) ? [cen.id + ".mzml"] : cen.id + ".mzml";
    S.plan.steps.splice(S.plan.steps.indexOf(cen), 1);
    S.plan.steps.splice(S.plan.steps.indexOf(idx), 0, cen);
    return cen;
  };
  /** the need of a plan that reads profile files with no centroid step and no choice written in it: the two remedies are the user's to pick (the check never inserts a step) @param {any} S @returns {{instance: string, text: string, fixes: {label: string, run: () => void}[]}[]} */
  const profileIssues = (/** @type {any} */ S) => {
    const idx = F.findStep(S.plan, "index.mzidx"), names = profileNames();
    if (!idx || F.findStep(S.plan, "spectra.centroid") || S.plan.profile === "as_is" || !names.length) return [];
    return [{ instance: idx.id, text: `${names.length} profile file${names.length > 1 ? "s" : ""} (${names.slice(0, 3).join(", ")}${names.length > 3 ? "…" : ""}): peaks are found on centroids, so their detection waits for your choice.`, fixes: [
      { label: "Centroid profile files", run: () => { F.addCentroid(S); } },
      { label: "Run on profile anyway", run: () => { S.plan.profile = "as_is"; } },
    ] }];
  };

  Object.assign(F, { profileNames, addCentroid, profileIssues });

  const scans = (/** @type {any} */ f) => f.type === "raw" || f.type === "mzml";
  /** the nodes of the canvas, each with its column (F.COLUMNS): one card for the data files, one for every other input and one for every step
   * @param {any} S state {plan, reg, problems} @returns {{nodes: any[], edges: [string, string][]}} */
  F.canvasModel = S => {
    const plan = S.plan, nodes = /** @type {any[]} */ ([]), owner = /** @type {Map<string, string>} */ (new Map()), edges = /** @type {Set<string>} */ (new Set());
    const baseSteps = new Set(F.BASE.flatMap((/** @type {any} */ g) => g.steps)), files = plan.inputs.filter(scans);
    if (files.length) nodes.push({ key: "import", kind: "files", col: "files", title: "Data files", why: "The files open in Data.", cat: "input", ids: [], files, locked: true });
    for (const f of files) owner.set("file:" + f.name, "import");
    // the card says what the steps take the file for: a library input can be a spectral library or a list of suspects
    const titleOf = (/** @type {any} */ f) => [...F.usesOf(plan, S.reg, f.name), (S.fileUses || {})[f.name]].map((/** @type {string} */ k) => (F.NEEDS[k] || {}).title).find(Boolean) || F.INPUT_NAMES[f.type] || f.type;
    for (const f of plan.inputs) {
      const key = "file:" + f.name;
      if (owner.has(key)) continue;
      nodes.push({ key, kind: "input", col: "files", title: F.importedList(plan, f.name) && F.biotTitle ? F.biotTitle() : titleOf(f), why: "Your data files.", cat: "input", ids: [], file: f });
      owner.set(key, key);
    }
    for (const inst of plan.steps) {
      const id = inst.step.split("@")[0], [name, cat, why] = F.nameOf(id);
      nodes.push({ key: inst.id, kind: "step", col: F.stageOf(id), title: name, why, cat, ids: [inst.id], locked: baseSteps.has(id) });
      owner.set(inst.id, inst.id);
    }
    const join = (/** @type {string | undefined} */ src, /** @type {string | undefined} */ dst) => { if (src && dst && src !== dst) edges.add(src + "\u0000" + dst); };
    for (const inst of plan.steps) for (const v of Object.values(inst.in || {})) for (const r of [].concat(/** @type {any} */ (v))) join(owner.get(/** @type {string} */ (r).startsWith("file:") ? r : /** @type {string} */ (r).split(".")[0]), inst.id);
    // a step that reads the infusion open in Data has no `file:` in the plan: the data files still lead to it
    for (const inst of plan.steps) if (files.length && F.INFUSION_STEPS.includes(inst.step.split("@")[0]) && !(inst.in && inst.in.source)) join("import", inst.id);
    // the view cards: under a step that has a view, joined to it
    for (const inst of plan.steps) {
      const view = F.STEP_VIEWS[inst.step.split("@")[0]];
      if (!view) continue;
      nodes.push({ key: "view:" + inst.id, kind: "view", col: "export", title: view.title, why: view.why, cat: "output", ids: [], of: inst.id, result: view.result, locked: true });
      join(inst.id, "view:" + inst.id);
    }
    return { nodes, edges: [...edges].map(e => /** @type {[string, string]} */ (e.split("\u0000"))) };
  };
  /** the place of every card: the columns of the page share the width, and in a column a step stands under the ones it reads @param {any[]} nodes @param {[string, string][]} edges @param {number} [width] */
  F.layout = (nodes, edges, width = 0) => {
    const W = Math.max(156, Math.floor(width / F.COLUMNS.length)), H = 104, TOP = 56, depth = new Map(nodes.map(n => [n.key, 0]));
    for (let k = 0; k < nodes.length; k++) for (const [a, b] of edges) depth.set(b, Math.max(/** @type {number} */ (depth.get(b)), /** @type {number} */ (depth.get(a)) + 1));
    const columns = F.COLUMNS.map((/** @type {string[]} */ [key, label], /** @type {number} */ i) => ({ key, label, x: i * W, w: W, n: 0 }));
    for (const n of [...nodes].sort((a, b) => /** @type {number} */ (depth.get(a.key)) - /** @type {number} */ (depth.get(b.key)))) {
      const c = columns.find((/** @type {any} */ x) => x.key === n.col);
      n.x = c.x + 10; n.w = W - 20; n.row = c.n; n.y = TOP + c.n++ * H;
    }
    return { width: W * columns.length, height: TOP + (Math.max(...columns.map((/** @type {any} */ c) => c.n)) + 1) * H, columns, foot: (/** @type {any} */ c) => TOP + c.n * H };
  };
  const listing = () => (typeof E !== "undefined" && Array.isArray(E.files) ? /** @type {any[]} */ (E.files) : []).filter(f => f?.file);
  const listed = (/** @type {any} */ f) => String(f.file).split("#")[0], stemOf = (/** @type {string} */ n) => n.replace(/\.[^.]+$/, "");
  /** The name of a file of Data as the user has it on the disk. Data lists the run of a maker, `RUN.raw` or `RUN.d`, as `RUN.mzML`, a file that exists nowhere: a plan, a record and a table
   * of results name the real one, as `flow run` does. So does `RUN.wiff` when the sample is its first and has its name: `flow run` reads that one for it. Any other sample of a .wiff keeps its
   * name in Data, which tells the samples apart. An engine of the app whose shim does not say `MZLAB_DISK_NAMES` finds the names of Data only @param {string} name @returns {string} */
  F.diskOf = name => {
    if (/** @type {any} */ (window).MZLAB_DESKTOP && !(/** @type {any} */ (window)).MZLAB_DISK_NAMES) return name;
    const lr = /** @type {any} */ (globalThis).MZLAB_LR, real = lr?.sourceOf?.(name) || "", whole = /\.(raw|d)$/i.test(real) || (/\.wiff$/i.test(real) && !!lr.files?.get(name)?.first);
    return whole && stemOf(real) === stemOf(name) ? real : name;
  };
  /** the name Data lists a file of a plan or of a table under; the same name when no open file has it @param {string} name @returns {string} */
  F.inData = name => { const open = listing().map(listed); return open.includes(name) ? name : open.find(n => F.diskOf(n) === name) || name; };
  /** the name a plan gives to the file of an item of Data @param {any} f */
  F.fileOf = f => F.diskOf(listed(f));

  /** the names of the files open in the Data tab; `_pre`: shown while its index is still built (tic-provvisorio.js), the engine cannot answer about it yet @returns {string[]} */
  F.dataFiles = () => {
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? E.files.filter((/** @type {any} */ f) => f && !f.gone && !f._pre && f.file) : [];
    return [...new Set(open.map(F.fileOf))];
  };
  /** the files Data did not read (shell.js), with what it said; not the ones open now, nor an empty one whose row is gone @returns {{ name: string, why: string }[]} */
  F.refused = () => {
    const said = /** @type {Map<string, string> | undefined} */ (/** @type {any} */ (window).MZLAB_LOADFAIL), open = listing().filter(f => !f.gone && !f._pre).map(listed);
    const rows = typeof ST !== "undefined" && Array.isArray(ST.files) ? /** @type {any[]} */ (ST.files) : [];
    return [...said || []].filter(([name, why]) => !open.includes(F.inData(name)) && (why !== I18N.t("files.drop.nothing") || rows.some(r => r.name === name))).map(([name, why]) => ({ name, why }));
  };
  /** one line for each of them, as the page of Flow says a file it left out @returns {HTMLElement[]} */
  F.refusedNotes = () => F.refused().map(f => Object.assign(document.createElement("p"), { className: "flow-problem flow-omitted", textContent: I18N.t("flow.left.out", { file: f.name, why: f.why }) }));
  /** true when an index of OPFS (or a loading) named `stem` is of a refused file and no open file has that name @param {string} stem */
  F.isRefused = stem => {
    const bare = stemOf(F.inData(stem)), open = listing().filter(f => !f.gone && !f._pre).map(f => stemOf(listed(f)));
    return !open.includes(bare) && F.refused().some(f => f.name === stem || stemOf(f.name) === stem || stemOf(f.name) === bare);
  };
  /** the group of the page of Flow whose plan is on the canvas (`S.groups`, flow-button-canvas.js); none for a plan that reads no file of a group @param {any} S */
  F.pageGroup = S => {
    const names = new Set(S.plan.inputs.map((/** @type {any} */ i) => F.diskOf(i.name)));
    return (S.groups || []).find((/** @type {any} */ g) => g.files.some((/** @type {string} */ n) => names.has(F.diskOf(n))));
  };
  /** The open files that stay out of the run of the canvas: the ones the page did not put in the plan of its group (another group, or no tick in Files). A file opened later goes in. @param {any} S @returns {string[]} */
  F.leftOut = S => F.pageGroup(S)?.out || [];
  /** the open files the plan on the canvas runs on @param {any} S @returns {string[]} */
  F.runFiles = S => { const left = F.leftOut(S); return F.dataFiles().filter((/** @type {string} */ n) => !left.includes(n)); };
  /** the state of a card: «warn» with the reason when data or settings are missing, «ok» when it can run from the start @param {any} S @param {any} node @returns {{ok: boolean, word: string}} */
  F.nodeState = (S, node) => {
    if (F.nodeProblems(S, node).length) return { ok: false, word: "Needs input" };
    if (node.key === "import" && !F.dataFiles().length) return { ok: false, word: "No data" };
    return { ok: true, word: "" };
  };
  /** the first problem of a node, plain @param {any} S @param {any} node */
  F.nodeProblems = (S, node) => S.problems.filter((/** @type {any} */ p) => node.ids.includes(p.instance)).map((/** @type {any} */ p) => F.friendly(S, p));
  F.lastOf = last;
})();
