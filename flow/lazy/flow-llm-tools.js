// @ts-check
// Flow (administrator mode): the tools the assistant may call on the plan (catalog `tools/1`, docs/agenti/llm.md). Each call is the same function the user's click uses (F.addStep, F.setParam,
// F.removeStep, F.validate, the runners), so an edit of the assistant is a change of the plan like any other: one entry of S.undo. Whether a call may happen at all is decided by Rust (policy),
// not here. Loaded with flow-llm.js only when the assistant is on. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });
  const good = (/** @type {any} */ content) => ({ ok: true, content });

  /** what changes between two plans, for the card of «Apply»: steps added and removed, parameters and wiring changed, inputs added and removed @param {any} a the plan now @param {any} b the proposed one */
  const llmDiff = (a, b) => {
    const byId = (/** @type {any} */ p) => new Map((p.steps || []).map((/** @type {any} */ s) => [s.id, s]));
    const A = byId(a), B = byId(b), out = /** @type {{kind: string, text: string}[]} */ ([]);
    for (const [id, s] of B) {
      if (!A.has(id)) { out.push({ kind: "add", text: `Add ${id}: ${s.step}` }); continue; }
      const o = /** @type {any} */ (A.get(id));
      if (JSON.stringify(o.params || {}) !== JSON.stringify(s.params || {})) out.push({ kind: "change", text: `${id}: parameters ${JSON.stringify(o.params || {})} → ${JSON.stringify(s.params || {})}` });
      if (JSON.stringify(o.in || {}) !== JSON.stringify(s.in || {})) out.push({ kind: "change", text: `${id}: inputs rewired` });
      if (o.algorithm !== s.algorithm || o.preset !== s.preset) out.push({ kind: "change", text: `${id}: algorithm or preset changed` });
    }
    for (const [id, s] of A) if (!B.has(id)) out.push({ kind: "remove", text: `Remove ${id}: ${s.step}` });
    const names = (/** @type {any} */ p) => new Set((p.inputs || []).map((/** @type {any} */ f) => f.name));
    for (const n of names(b)) if (!names(a).has(n)) out.push({ kind: "add", text: `Add input ${n}` });
    for (const n of names(a)) if (!names(b).has(n)) out.push({ kind: "remove", text: `Remove input ${n}` });
    return out;
  };
  F.llmDiff = llmDiff;

  /** the sample lists of the plan that hold nothing are written from the files open in Data, as the button of the page does: a step that reads one would wait for it. A list the user wrote is kept @param {any} S */
  const fillSamples = async S => {
    const empty = S.plan.inputs.filter((/** @type {any} */ i) => i.type === "samples" && !F.held(S, i.name)), doc = empty.length && F.samplesFromData ? F.samplesFromData() : null, mine = S.samples || {};
    for (const i of empty) if (mine[i.name] || doc) await F.samplesSet(S, i, mine[i.name] || structuredClone(doc));
    if (empty.length && S.redraw) S.redraw();
  };
  /** the library candidates a run of the browser made join the Results of their step, as the app does with every file @param {any} S @param {{id: string, name: string, text: string}[]} files */
  const keepCandidates = (S, files) => {
    for (const f of files) if (/^\{\s*"format"\s*:\s*"candidates\/1"/.test(f.text || "")) {
      const all = S.results = S.results || {}, item = { type: "candidates", label: f.name, text: async () => f.text };
      all[f.id] = [...(all[f.id] || []).filter((/** @type {any} */ r) => r.label !== f.name), item];
    }
  };

  /** runs the plan where the call says (web or this computer) and reports the state of each step @param {any} ctx @param {any} a @param {(plan: any) => any[]} problems */
  const runTool = async (ctx, a, problems) => {
    const S = ctx.S;
    const desk = F.runners.desktop, web = F.runners.web;
    const where = a.executor === "web" ? "web" : a.executor === "native" ? "desktop" : desk && desk.available() ? "desktop" : "web";
    const runner = where === "desktop" ? desk : web;
    if (!runner || !runner.available()) return bad("err.flow.unavailable", { executor: where });
    const found = problems(S.plan);
    if (found.length) return bad("err.flow.check", { count: found.length, first: found[0].error_key, instance: found[0].instance });
    await fillSamples(S);
    ctx.runs.running = true; ctx.runs.states = {};
    S.llmRef = await ctx.llmRef();
    try {
      const r = await runner.run(S, { onEvent: (/** @type {any} */ e) => { ctx.runs.states[e.passo] = e.stato; } });
      if (where === "desktop") for (const s of r.steps) ctx.runs.states[s.id] = s.error ? "error" : s.cached ? "reused" : "done";
      else for (const id of r.steps) ctx.runs.states[id] = ctx.runs.states[id] || "done";
      // the files of the run join the Results of their steps, as after a click on Run: the tools that read a result find them there
      if (where === "desktop" && F.desktopKeep) F.desktopKeep(S, r); else { keepCandidates(S, r.files || []); if (F.webKeep) await F.webKeep(S); }
      // a step that waits for something ends the run without an error: said with its reason, or the assistant takes the run for whole
      const V = F.liveView, held = Object.keys(ctx.runs.states).filter(id => ctx.runs.states[id] === "skipped").map(id => { const j = V && V.jobsOf(id).find((/** @type {any} */ x) => x.state === "blocked"); return [id, j ? V.look(j).title : "not run"]; });
      return good({ executor: where, steps: ctx.runs.states, ...(held.length ? { not_run: Object.fromEntries(held) } : {}) });
    } catch (e) {
      const x = /** @type {any} */ (e);
      return bad(x && x.key || "err.flow.run", x && x.params);
    } finally { delete S.llmRef; ctx.runs.running = false; }
  };

  /** a chart of the model: Rust checks the specification against the views and fills the rows; a rejection goes back to the model with the views that exist @param {any} ctx @param {{spec: any}} a */
  const chartTool = async (ctx, a) => {
    const r = await ctx.chart(a.spec);
    if (!r.ok) return bad(r.key, { ...r.params, views: await ctx.chartViews().then((/** @type {any[]} */ v) => v.map(x => x.ref)).catch(() => []) });
    ctx.showChart(r.chart);
    if (r.chart.error === "no_view") return good({ shown: false, error: "no_view", why: r.chart.why });
    return good({ shown: true, title: r.chart.title, mark: r.chart.mark, rows: r.chart.data.rows.length, reduced: r.chart.data.reduced });
  };

  /** the facts of the open files (flow-llm-facts.js, Rust without a model): the inspection, or the proposals of the rules for the given steps @param {any} ctx */
  const factTools = ctx => {
    const facts = async () => { const f = await ctx.facts(); return { inspection: JSON.parse(f.inspection), proposal: JSON.parse(f.proposal) }; };
    return /** @type {Record<string, (a: any) => any>} */ ({
      data_summary: async () => good({ inspection: (await facts()).inspection }),
      data_inspect: async a => {
        const i = (await facts()).inspection, want = Array.isArray(a.files) && a.files.length ? new Set(a.files) : null;
        return good({ inspection: want ? { ...i, files: i.files.filter((/** @type {any} */ f) => want.has(f.alias)) } : i });
      },
      params_propose: async a => {
        const p = (await facts()).proposal, want = new Set((a.steps || []).map((/** @type {string} */ s) => String(s).split("@")[0]));
        return good({ ...p, proposals: p.proposals.filter((/** @type {any} */ x) => want.has(String(x.step).split("@")[0])) });
      },
    });
  };

  /** why a value would not fit, tried on a copy of the plan: the plan stays as it is, and the model reads what the parameter takes. Null when the edit adds no such problem
   * @param {any} S @param {any} inst @param {any} step @param {{name: string, value: any}} a @param {(i: any) => void} set */
  const refused = (S, inst, step, a, set) => {
    const copy = JSON.parse(JSON.stringify(S.plan)), i = F.instanceOf(copy, inst.id);
    const own = (/** @type {any} */ plan) => F.validate(plan, S.reg).filter((/** @type {any} */ p) => p.instance === inst.id && /^err\.flow\.(param\.|algorithm|preset)/.test(p.key));
    const had = new Set(own(copy).map((/** @type {any} */ p) => JSON.stringify(p)));
    set(i);
    const p = own(copy).find((/** @type {any} */ x) => !had.has(JSON.stringify(x)));
    if (!p) return null;
    const known = F.declared(step, F.effective(inst, step).algorithm), hit = known.find((/** @type {any} */ x) => x[0] === a.name);
    const pick = (/** @type {any} */ d) => Object.fromEntries(["type", "minimum", "maximum", "enum", "unit", "examples"].flatMap(k => (d[k] === undefined ? [] : [[k, d[k]]])));
    return { key: p.key, params: { ...p.params, param: a.name, changed: false, ...(hit ? { takes: pick(hit[1]) } : { names: known.map((/** @type {any} */ x) => x[0]) }) } };
  };

  /** the tools bound to one Flow page; `ctx`: {S, select(instance), propose(plan, note), edited(label), chart(spec), chartViews(), showChart(chart), facts(),
   * askUser(questions), results (flow-llm-results.js)}; `ui_show` is F.llmShow (flow-llm-show.js), the other `ui_*` F.llmUi (flow-llm-ui.js), `library_*` F.llmLibraries (flow-llm-libraries.js), `ctx.runs` the states of the steps of the last run @param {any} ctx */
  const llmTools = ctx => {
    const S = ctx.S;
    const problems = (/** @type {any} */ plan) => F.validate(plan, S.reg).map((/** @type {any} */ p) => ({ error_key: p.key, instance: p.instance || "", port: p.port || "", params: p.params || {} }));
    const stepOf = (/** @type {string} */ ref) => S.reg.byId.get(String(ref).split("@")[0]);
    /** an edit of the plan: runs `fn`, draws, and tells the panel when the plan really changed (one entry of S.undo) @param {string} label @param {() => any} fn */
    const edit = (label, fn) => {
      const before = S.history.length, r = fn();
      S.refresh(null);
      if (S.history.length > before) ctx.edited(label);
      return r;
    };
    const base = (/** @type {any} */ inst) => String(inst.step).split("@")[0];

    /** @type {Record<string, (a: any) => any>} */
    const T = {
      flow_list_steps: () => good({ steps: S.reg.steps.map((/** @type {any} */ s) => ({ id: s.id, version: s.version, title: s.title })) }),
      flow_describe_step: a => {
        const s = stepOf(a.step);
        if (!s) return bad("err.llm.tool.args", { field: "step" });
        return good(JSON.parse(JSON.stringify(s, (k, v) => (k === "why" || k === "notes" ? undefined : v))));
      },
      flow_get_plan: () => good({ plan: JSON.parse(F.exportText(S.plan)), problems: problems(S.plan) }),
      flow_check: a => good({ problems: problems(a.plan) }),
      flow_add_step: a => {
        const s = stepOf(a.step);
        if (!s) return bad("err.llm.tool.args", { field: "step" });
        const inst = edit("Added " + s.title, () => { const i = F.addStep(S.plan, S.reg, s.id); if (a.label) i.label = String(a.label).slice(0, 80); return i; });
        return good({ instance: inst.id, step: inst.step, in: inst.in || {}, problems: problems(S.plan) });
      },
      flow_set_param: a => {
        const inst = F.instanceOf(S.plan, a.instance), s = inst && stepOf(inst.step);
        if (!inst || !s) return bad("err.llm.tool.args", { field: "instance" });
        const set = (/** @type {any} */ i) => {
          if (a.name === "algorithm") F.setAlgorithm(i, s, a.value);
          else if (a.name === "preset") F.setPreset(i, a.value);
          else F.setParam(i, s, a.name, a.value);
        };
        const no = refused(S, inst, s, a, set);
        if (no) return bad(no.key, no.params);
        edit(`Set ${a.name} of ${inst.id}`, () => set(inst));
        return good({ instance: inst.id, name: a.name, params: inst.params || {}, problems: problems(S.plan).filter((/** @type {any} */ p) => p.instance === inst.id) });
      },
      flow_remove_step: a => {
        const inst = F.instanceOf(S.plan, a.instance);
        if (!inst) return bad("err.llm.tool.args", { field: "instance" });
        edit(`Removed ${inst.id}`, () => F.removeStep(S.plan, inst.id));
        return good({ removed: inst.id, problems: problems(S.plan) });
      },
      flow_status: () => good({ running: !!ctx.runs.running, steps: ctx.runs.states }),
    };

    T.flow_propose_plan = async a => {
      const found = problems(a.plan);
      if (found.length) return { ok: false, content: { problems: found } };
      const r = await F.migrated(F.importText(JSON.stringify(a.plan)), ctx.reg || (F.current && F.current.reg));
      if (r.error) return bad(r.error.key, r.error.params);
      return good({ applied: await ctx.propose(r.plan, String(a.note || "")) });
    };

    T.flow_run = a => runTool(ctx, a, problems);
    T.ui_show = a => F.llmShow(ctx, a);
    T.chart_make = a => chartTool(ctx, a);
    T.ask_user = async a => good(await ctx.askUser(a.questions || []));
    Object.assign(T, factTools(ctx), F.llmUi(ctx), F.llmLibraries(ctx), ctx.results.tools);

    return {
      /** one call of the model: {ok, content}; a tool that throws is a failed call, never a broken page @param {string} name @param {any} args */
      async call(name, args) {
        const f = T[name];
        if (!f) return bad("err.llm.tool.unknown", { tool: name });
        try { return await f(args || {}); } catch (e) { const x = /** @type {any} */ (e); return bad(x && x.key || "err.llm.tool.failed", x && x.params); }
      },
      /** the tools this page answers, compared with the catalog by tests/test_llm_tool_handlers.py */
      names: Object.keys(T),
      base,
    };
  };
  F.llmTools = llmTools;
})();
