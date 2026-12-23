// @ts-check
// One plan for the page and the canvas. Advanced opens the canvas on the plan of the page. What was changed there comes back as `--set` lines when lines can hold it; else the group
// runs that plan as it is (`flow batch --plan`), the page says so and never builds it again. Loaded at the first visit of the settings. Docs: docs/agenti/flow-button.md
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button } = U;
  /** @param {any} x */
  const same = x => JSON.stringify(x);

  /** what a plan does: its inputs and its steps, without what the canvas adds for itself @param {any} F @param {any} plan */
  function essence(F, plan) {
    const p = F.exportPlan(structuredClone(plan));
    if (plan.final_table) p.final_table = plan.final_table;
    return p;
  }
  /** the polarity a group reads in files that hold both (the note of `flow/auto.rs`) @param {any} g */
  const side = g => (g.notes || []).map((/** @type {string} */ n) => /this group reads the (positive|negative) ones$/.exec(n)?.[1]).find(Boolean);
  /** a group in words: two groups can have the same reason, and the same files only when they read different polarities @param {any} g a group of flowbatch/1 */
  const title = g => [g.reason || g.group, g.files[0].file + (g.files.length > 1 ? " +" + (g.files.length - 1) : ""), ...(side(g) ? [I18N.t("flow.file." + side(g))] : [])].join(" · ");
  /** the parts a `--set` line cannot change: the files, the steps, their order and what they read @param {any} p */
  const shape = p => same([p.inputs.map((/** @type {any} */ i) => [i.name, i.sha256, i.type]), p.steps.map((/** @type {any} */ s) => [s.id, s.step, s.label, s.in]), p.profile, p.final_table]);

  /** The changes of the canvas as `--set` lines; null when a line cannot hold one of them.
   * @param {any} F @param {any[]} steps the registry @param {any} was @param {any} now @param {Map<string, string>} sets */
  function lines(F, steps, was, now, sets) {
    if (shape(was) !== shape(now)) return null;
    const next = new Map(sets);
    for (const [i, inst] of now.steps.entries()) {
      if (same(was.steps[i]) === same(inst)) continue;
      const step = steps.find(s => s.id === inst.step.split("@")[0]);
      if (!step || !U.steps.record(F, step, was.steps[i], inst, next)) return null;
    }
    return next;
  }

  /** the canvas, as soon as its tool is there @param {any} F @param {() => boolean} wanted @returns {Promise<any>} its state, null when the user went back before */
  async function canvas(F, wanted) {
    while (wanted() && !(F.current && F.current.refresh)) await new Promise(done => setTimeout(done, 50));
    return wanted() ? F.current : null;
  }

  /** The link for one visit of the settings.
   * @param {any} F @param {any[]} steps @param {Map<string, string>} sets the lines of the page @param {any[]} kept the plans of an earlier visit
   * @param {() => void} changed @param {HTMLElement} notice where the page says which group runs its own plan */
  function link(F, steps, sets, kept, changed, notice) {
    const own = [...kept], ends = new AbortController();
    const on = (/** @type {string} */ id, /** @type {() => void} */ run) => document.getElementById(id)?.addEventListener("click", run, { signal: ends.signal });
    const up = () => document.documentElement.classList.contains("flow-canvas");
    /** what the page holds now: the groups with their plan and the texts of their inputs @type {any[]} */ let groups = [];
    /** what the canvas shows @type {{ id: string, plan: any, texts: string } | null} */ let shown = null;
    const pick = document.createElement("select");
    pick.id = "flow-group";
    pick.setAttribute("aria-label", I18N.t("flow.canvas.group"));
    document.getElementById("flow-back")?.after(pick);
    ends.signal.addEventListener("abort", () => pick.remove());

    /** @param {any} plan */
    const at = plan => own.findIndex(o => o.plan.inputs.some((/** @type {any} */ i) => i.type !== "samples" && plan.inputs.some((/** @type {any} */ j) => j.name === i.name && j.type === i.type && !/library|structure/.test(j.type))) && F.batch.sameSide(o.plan, plan));
    const held = (/** @type {any} */ S) => Object.fromEntries(S.plan.inputs.filter((/** @type {any} */ i) => typeof S.samplesJson?.[i.name] === "string").map((/** @type {any} */ i) => [i.name, S.samplesJson[i.name]]));

    /** puts the plan of a group on the canvas; Undo there gives back what it had @param {string} id */
    async function show(id) {
      const S = await canvas(F, up), g = groups.find(x => x.id === id);
      if (!S || !g || (shown && shown.id === id && same(essence(F, g.plan)) === same(shown.plan))) return;
      S.plan = structuredClone(g.plan);
      S.samplesJson = { ...S.samplesJson, ...g.texts };
      S.parents = { ...S.parents, ...Object.fromEntries(g.plan.inputs.filter((/** @type {any} */ i) => i.type === "structure" && g.texts[i.name]).map((/** @type {any} */ i) => [i.name, g.texts[i.name]])) };
      S.note = "";
      S.refresh(null);
      shown = { id, plan: essence(F, S.plan), texts: same(held(S)) };
    }
    /** takes back what the user changed on the canvas @returns {boolean} whether something changed */
    function take() {
      const S = F.current, g = shown && groups.find(x => x.id === shown?.id);
      if (!S || !shown || !g) return false;
      const now = essence(F, S.plan), texts = held(S);
      if (same(now) === same(shown.plan) && same(texts) === shown.texts) return false;
      const k = at(g.plan), next = k < 0 && same(texts) === shown.texts ? lines(F, steps, shown.plan, now, sets) : null;
      if (next) { sets.clear(); for (const [name, v] of next) sets.set(name, v); }
      else if (now.steps.length) own.splice(k < 0 ? own.length : k, k < 0 ? 0 : 1, { plan: now, texts });
      shown = null;
      return true;
    }
    on("flow-advanced", () => show(pick.value));
    on("flow-back", () => { if (take()) changed(); });
    pick.onchange = () => { const id = pick.value; if (take()) changed(); show(id); };

    return {
      plans: () => own.length ? [...own] : undefined,
      clear() { own.length = 0; shown = null; },
      end: () => ends.abort(),
      /** after each check of the plan @param {any[]} plans @param {any} doc @param {any[]} libraries */
      update(plans, doc, libraries) {
        const texts = Object.fromEntries(libraries.map((/** @type {any} */ l) => [l.name, l.text]));
        groups = plans.map(p => ({ id: p.id, plan: p.plan, texts: { ...texts, "samples.json": p.samples, ...(p.parent ? { "parent.json": p.parent } : {}), ...own[at(p.plan)]?.texts } }));
        const was = pick.value;
        pick.replaceChildren(...groups.map(g => { const o = node("option", title(doc.groups.find((/** @type {any} */ x) => x.group === g.id))); o.value = g.id; return o; }));
        if (groups.some(g => g.id === was)) pick.value = was;
        pick.hidden = groups.length < 2;
        if (up() && !shown && F.current && !F.current.plan.steps.length) show(pick.value);   // Advanced was open before the page had its plan
        notice.replaceChildren(...doc.groups.filter((/** @type {any} */ g) => g.own_plan).map((/** @type {any} */ g) => {
          const line = node("p", I18N.t("flow.canvas.own", { group: title(g) }));
          if (g.problem) { const why = node("strong", U.reason({ key: g.problem.error_key, params: g.problem.params })); why.className = "flow-problem"; line.append(" ", why); }
          line.append(" ", button(I18N.t("flow.canvas.auto"), () => { const p = plans.find(x => x.id === g.group), k = p ? at(p.plan) : -1; if (k >= 0) own.splice(k, 1); shown = null; changed(); }));
          return line;
        }));
      },
    };
  }
  U.canvas = { link, lines };
})();
