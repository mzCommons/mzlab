// @ts-check
// One plan for the page and the canvas. Advanced opens the canvas on the plan of the page. What was changed there comes back as `--set` lines when lines can hold it; else the group
// runs that plan as it is (`flow batch --plan`), the page says so and never builds it again. Loaded at the first visit of the settings. Docs: docs/agenti/flow-button.md
(() => {
  "use strict";
  const T = /** @type {any} */ (window).QTOOLS, U = T.guided;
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
  const title = g => [g.reason || g.group, g.files[0].file + (g.files.length > 1 ? " +" + (g.files.length - 1) : ""), ...(side(g) ? [I18N.t("flow.file." + side(g))] : [])].join(", ");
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

  /** The settings of a plan made for other files, as `--set` lines for the steps of the same name here; `left` names the steps that have none. The polarity stays the one of the files.
   * @param {any} F @param {any[]} steps the registry @param {any} plan @param {any[]} here the steps of the groups @param {Map<string, string>} sets */
  function borrow(F, steps, plan, here, sets) {
    const next = new Map(sets), left = [];
    for (const inst of plan.steps) {
      const was = here.find(s => s.id === inst.id && s.step === inst.step), step = steps.find(s => s.id === inst.step.split("@")[0]);
      const now = { ...inst, params: { ...inst.params } };
      if (was?.params?.polarity) now.params.polarity = was.params.polarity; else delete now.params.polarity;
      if (!was || !step || !U.steps.record(F, step, was, now, next)) left.push(inst.id);
    }
    return { next, left };
  }

  /** the canvas, as soon as its tool is there @param {any} F @param {() => boolean} wanted @returns {Promise<any>} its state, null when the user went back before */
  async function canvas(F, wanted) {
    while (wanted() && !(F.current && F.current.refresh)) await new Promise(done => setTimeout(done, 50));
    return wanted() ? F.current : null;
  }

  /** The plan file the page was given (`QTOOLS.guidedPlan`, tpmine-loader.js), now or while the settings are open. A group that reads one of its files runs it; for other files only its settings are taken.
   * @param {any} F @param {any[]} steps @param {AbortSignal} signal @param {any} page what the link gives */
  function planFile(F, steps, signal, page) {
    /** the plan, until the groups are known @type {{ name: string, plan: any } | null} */ let opened = null;
    /** its file, until the plan is taken: the settings can close before that, when the files of Data change @type {File | null} */ let held = null;
    signal.addEventListener("abort", () => { if (held) T.guidedPlan ??= held; });
    const file = {
      /** what the page says of it */ told: "",
      /** @returns {boolean} whether a plan was waiting for the groups */
      adopt() {
        if (!opened) return false;
        const { name, plan } = opened, g = page.groups().find((/** @type {any} */ x) => page.reads(plan, x.plan));
        opened = held = null;
        if (g) file.told = page.take(g, plan) ? I18N.t("flow.plan.opened", { name }) : "";
        else {
          const { next, left } = borrow(F, steps, plan, page.groups().flatMap((/** @type {any} */ x) => x.plan.steps), page.sets);
          page.settle(next);
          file.told = I18N.t("flow.plan.other", { name }) + (left.length ? " " + I18N.t("flow.plan.left", { steps: left.join(", ") }) : "");
        }
        return true;
      },
    };
    async function open() {
      const given = T.guidedPlan;
      T.guidedPlan = null;
      if (!given) return;
      held = given;
      const text = await given.text(), r = await F.migrated(F.importText(text), { byId: new Map(steps.map(s => [s.id, s])) });
      if (signal.aborted) return;
      if (held !== given) return;      // another plan was opened meanwhile
      if (r.error) { held = null; file.told = given.name + ": " + U.reason(r.error); } else {
        const plan = essence(F, r.plan), final = JSON.parse(text).final_table;
        if (final) plan.final_table = final;
        opened = { name: given.name, plan };
        if (page.groups().length) file.adopt();
      }
      page.changed();
    }
    document.addEventListener("flowplan", open, { signal });
    open();
    return file;
  }

  /** What the run of the canvas takes of the files open now: the ones of the group, not the others (`F.leftOut`). The last group shown comes first: Undo can bring back the plan of another.
   * @param {any} F @param {any} S @param {any} g */
  function choose(F, S, g) {
    const files = g.plan.inputs.filter((/** @type {any} */ i) => i.type === "raw" || i.type === "mzml").map((/** @type {any} */ i) => i.name), own = files.map(F.diskOf);
    S.groups = [{ files, out: F.dataFiles().filter((/** @type {string} */ n) => !own.includes(n)) }, ...S.groups || []].slice(0, 100);
  }
  /** the plan of a group on the canvas, with the texts of its inputs @param {any} S @param {any} g */
  function fill(S, g) {
    S.plan = structuredClone(g.plan);
    S.samplesJson = { ...S.samplesJson, ...g.texts };
    S.parents = { ...S.parents, ...Object.fromEntries(g.plan.inputs.filter((/** @type {any} */ i) => i.type === "structure" && g.texts[i.name]).map((/** @type {any} */ i) => [i.name, g.texts[i.name]])) };
    // the sample list as a document too: the roles of the files in the tables are read from it
    S.samples = { ...S.samples, ...Object.fromEntries(g.plan.inputs.filter((/** @type {any} */ i) => i.type === "samples" && g.texts[i.name]).map((/** @type {any} */ i) => [i.name, JSON.parse(g.texts[i.name])])) };
    S.note = "";
  }

  /** Whether someone used the canvas since Advanced was opened: a plan edited or run there while the page was still making its own stays. @param {any} F */
  function use(F) {
    let changes = 0;
    return {
      /** Advanced opens @returns {boolean} whether the tool of the canvas is still on its way */
      open() {
        const S = F.current;
        changes = S?.history?.length || 0;
        if (S) S.ran = false;
        return !S?.refresh;
      },
      none: () => { const S = F.current; return !S.ran && S.history.length === changes && same(S.plan) === S.snap; },
    };
  }

  /** the list of the groups in the bar of the canvas, for one visit @param {AbortSignal} ends */
  function groupList(ends) {
    const pick = document.createElement("select");
    pick.id = "flow-group";
    pick.setAttribute("aria-label", I18N.t("flow.canvas.group"));
    document.getElementById("flow-back")?.after(pick);
    ends.addEventListener("abort", () => pick.remove());
    return pick;
  }
  /** the setting an answer of the results named (`U.goal`), until the canvas shows it @param {any} F */
  function target(F) {
    /** @type {{ group: string, step: string, param: string, parent?: string, samples?: string, rt?: number } | null} */ let goal = U.goal || null;
    /** the parent text and its time, once a time picked in the results is on the canvas @type {{ text: string, rt: number } | null} */ let picked = null;
    U.goal = null;
    const drop = () => { goal = null; };
    async function reach(/** @type {string | undefined} */ id) {
      const S = F.current, pick = goal;
      if (!pick || !S) return;
      if (pick.rt == null) { drop(); return S.reveal?.(pick.step, pick.param); }
      if (pick.group !== id) { drop(); return; }
      const list = S.plan.inputs.find((/** @type {any} */ i) => i.type === "samples");
      // the times of the result were found with other roles or times: they say nothing of these files
      if (pick.samples && list && told(S.samplesJson?.[list.name]) !== told(pick.samples)) { drop(); S.note = I18N.t("flow.choice.old"); S.refresh(null); return; }
      const input = S.plan.inputs.find((/** @type {any} */ i) => i.type === "structure" && i.name === "parent.json");
      if (input && pick.parent && S.parents?.[input.name] === pick.parent) {
        try {
          const parent = JSON.parse(pick.parent);
          const next = { ...input }, draft = /** @type {any} */ ({});
          await F.parentSet(draft, next, JSON.stringify({ ...parent, rt: pick.rt }));
          if (goal !== pick || F.current !== S || !S.plan.inputs.includes(input) || S.parents[input.name] !== pick.parent) return;
          Object.assign(S.parents, draft.parents);
          Object.assign(S.samplesJson, draft.samplesJson);
          input.sha256 = next.sha256;
          picked = { text: S.parents[input.name], rt: pick.rt };
          drop();
          S.note = I18N.t("flow.choice.applied", { rt: pick.rt });
          S.refresh(null);
          return;
        } catch { /* keep the plan open for manual editing */ }
      }
      if (goal !== pick) return;
      drop();
      S.note = I18N.t("flow.choice.check");
      S.refresh(null);
    }
    return { drop, group: () => goal?.group, picked: () => picked, reach };
  }

  /** a sample list as data, without the SHA-256: a file gets it only when it is read whole @param {string | undefined} text */
  const told = text => { try { return JSON.stringify(JSON.parse(text || "null"), (k, v) => k === "sha256" ? undefined : v); } catch { return text; } };
  /** what a parent time picked in the results depends on: the files of the group with their role and time, and the molecule @param {any} doc flowbatch/1 @param {string} id the group @param {any} request */
  function basis(doc, id, request) {
    const g = doc.groups.find((/** @type {any} */ x) => x.group === id), names = new Set([...(g?.files || []).map((/** @type {any} */ f) => f.file),
      ...(doc.left_out || []).filter((/** @type {any} */ f) => f.reason === "not_in_plan" && f.detail === id).map((/** @type {any} */ f) => f.file)]);
    const files = (request?.files || []).filter((/** @type {any} */ f) => names.has(f.name)).map((/** @type {any} */ f) => [f.name, f.sha256, f.role, f.time_min, f.polarity]);
    return same([files, request?.tp?.query ?? null, request?.tp?.adduct ?? null]);
  }

  /** Writes above the settings which groups run a plan of the user, and what was just opened or taken back. @param {HTMLElement} notice @param {any} doc flowbatch/1 @param {string[]} said
   * @param {(group: string) => void} drop gives a group its automatic plan again */
  function tell(notice, doc, said, drop) {
    notice.replaceChildren(...doc.groups.filter((/** @type {any} */ g) => g.own_plan).map((/** @type {any} */ g) => {
      const line = node("p", I18N.t("flow.canvas.own", { group: title(g) }));
      if (g.problem) { const why = node("strong", U.reason({ key: g.problem.error_key, params: g.problem.params })); why.className = "flow-problem"; line.append(" ", why); }
      line.append(" ", button(I18N.t("flow.canvas.auto"), () => drop(g.group)));
      return line;
    }));
    for (const text of said) if (text) { const line = node("p", text); line.setAttribute("role", "status"); notice.prepend(line); }
  }

  /** The groups in the list of the header; the one picked stays. @param {HTMLSelectElement} pick @param {any[]} groups @param {any} doc flowbatch/1 */
  function listed(pick, groups, doc) {
    const was = pick.value;
    pick.replaceChildren(...groups.map(g => { const o = node("option", title(doc.groups.find((/** @type {any} */ x) => x.group === g.id))); o.value = g.id; return o; }));
    if (groups.some(g => g.id === was)) pick.value = was;
    pick.hidden = groups.length < 2;
  }
  const parentOf = (/** @type {any} */ plan) => plan.inputs.find((/** @type {any} */ i) => i.type === "structure");
  /** What a plan of the user keeps of a parent time picked in the results: the time, the parent before it and what it depends on (`basis`). `alone`: the time is all that the plan changes, so without
   * it the group goes back to its automatic plan. @param {any} was the choice its plan had @param {boolean} first the group had no plan of its own @param {any} pick @param {any} g the group @param {any} shown what the canvas had @param {any} now the plan @param {any} texts */
  function choiceOf(was, first, pick, g, shown, now, texts) {
    const name = parentOf(now)?.name || "", before = JSON.parse(shown.texts), text = texts[name];
    const rest = (/** @type {any} */ plan, /** @type {any} */ by) => same([{ ...plan, inputs: plan.inputs.map((/** @type {any} */ i) => i.name === name ? null : i) }, { ...by, [name]: null }]);
    const alone = (first || !!was?.alone) && rest(now, texts) === rest(shown.plan, before);
    if (was && text === was.text) return { ...was, alone };
    if (!pick || !name || text !== pick.text) return null;
    return { rt: pick.rt, text, before: was?.before ?? { text: before[name], sha256: parentOf(shown.plan)?.sha256 }, basis: g.basis, alone };
  }
  /** Takes back the parent times picked in the results of other data: the files, a role, a time or the molecule changed since. @param {any[]} own the plans of the user @param {any[]} groups
   * @param {(plan: any) => number} at @returns {number | null} the last time taken back */
  function expired(own, groups, at) {
    let gone = null;
    for (const g of groups) {
      const k = at(g.plan), o = own[k];
      if (!o?.choice || o.choice.basis === g.basis) continue;
      const { rt, before, alone } = o.choice;
      gone = rt;
      if (alone || !before.text) { own.splice(k, 1); continue; }
      const plan = structuredClone(o.plan), input = parentOf(plan);
      input.sha256 = before.sha256;
      own[k] = { plan, texts: { ...o.texts, [input.name]: before.text } };
    }
    return gone;
  }

  /** nothing changed by hand is left: there is no work to lose @param {any} F */
  const automatic = F => { if (F.current) { F.current.kept = false; F.planSafe(F.current); } };
  /** the texts of the inputs of the canvas, by name */
  const held = (/** @type {any} */ S) => Object.fromEntries(S.plan.inputs.filter((/** @type {any} */ i) => typeof S.samplesJson?.[i.name] === "string").map((/** @type {any} */ i) => [i.name, S.samplesJson[i.name]]));
  /** The link for one visit of the settings.
   * @param {any} F @param {any[]} steps @param {Map<string, string>} sets the lines of the page @param {any[]} kept the plans of an earlier visit
   * @param {() => void} changed @param {HTMLElement} notice where the page says which group runs its own plan */
  function link(F, steps, sets, kept, changed, notice) {
    const own = [...kept], ends = new AbortController();
    const on = (/** @type {string} */ id, /** @type {() => void} */ run) => document.getElementById(id)?.addEventListener("click", run, { signal: ends.signal });
    const up = () => document.documentElement.classList.contains("flow-canvas");
    /** what the page holds now: the groups with their plan and the texts of their inputs @type {any[]} */ let groups = [];
    /** what the canvas shows @type {{ id: string, plan: any, texts: string } | null} */ let shown = null;
    /** Advanced is open and the page has no plan yet: the canvas takes it as soon as it is made */
    let waiting = up() && !F.current?.history?.length;
    /** what the page says of a picked parent time it took back */ let stale = "";
    const canvasUse = use(F);
    const pick = groupList(ends.signal);

    /** whether two plans are for the same group: a file of data in both, and the same polarity @param {any} mine @param {any} plan */
    const reads = (mine, plan) => mine.inputs.some((/** @type {any} */ i) => i.type !== "samples" && plan.inputs.some((/** @type {any} */ j) => j.name === i.name && j.type === i.type && !/library|structure/.test(j.type))) && F.batch.sameSide(mine, plan);
    const at = (/** @type {any} */ plan) => own.findIndex(o => reads(o.plan, plan));

    /** puts the plan of a group on the canvas; Undo there gives back what it had @param {string} id @param {boolean} [first] only on a canvas nobody used yet */
    async function show(id, first) {
      const S = await canvas(F, up), g = groups.find(x => x.id === id);
      if (!S || !g || (first && !canvasUse.none())) return;
      choose(F, S, g);
      if (shown && shown.id === id && same(essence(F, g.plan)) === same(shown.plan)) return;
      fill(S, g); S.refresh(null); F.planSafe(S);
      shown = { id, plan: essence(F, S.plan), texts: same(held(S)) };
      return id;
    }
    /** takes back what the user changed on the canvas @returns {boolean} whether something changed */
    function take() {
      const S = F.current, g = shown && groups.find(x => x.id === shown?.id);
      if (!S || !shown || !g) return false;
      const now = essence(F, S.plan), texts = held(S);
      if (same(now) === same(shown.plan) && same(texts) === shown.texts) return false;
      const k = at(g.plan), next = k < 0 && same(texts) === shown.texts ? lines(F, steps, shown.plan, now, sets) : null;
      if (next) settle(next); else if (now.steps.length) {
        const choice = choiceOf(own[k]?.choice, k < 0, goal.picked(), g, shown, now, texts);
        put(g.plan, now, texts, choice);
        stale = "";
      }
      shown = null; S.kept = true; F.unsaved(S);
      return true;
    }
    /** takes back the parent times that no longer hold @returns {boolean} whether a plan changed */
    const expire = () => { const rt = expired(own, groups, at); if (rt != null) { stale = I18N.t("flow.choice.dropped", { rt }); shown = null; } return rt != null; };
    /** gives a group its own plan @param {any} was the plan of the group @param {any} plan @param {any} texts */
    const put = (was, plan, texts, choice = /** @type {any} */ (null)) => { const k = at(was); own.splice(k < 0 ? own.length : k, k < 0 ? 0 : 1, { plan, texts, ...(choice && { choice }) }); };
    const release = (/** @type {any} */ p) => { const k = p ? at(p.plan) : -1; if (k >= 0) own.splice(k, 1); shown = null; if (!own.length && !sets.size) automatic(F); changed(); };
    const settle = (/** @type {Map<string, string>} */ next) => { sets.clear(); for (const [name, v] of next) sets.set(name, v); };
    const file = planFile(F, steps, ends.signal, {
      groups: () => groups, reads, sets, settle, changed,
      /** @param {any} g @param {any} plan @returns {boolean} whether settings hold the plan; else the group runs it as it is */
      take(g, plan) {
        const next = at(g.plan) < 0 ? lines(F, steps, essence(F, g.plan), plan, sets) : null;
        if (next) settle(next); else put(g.plan, plan, {});
        return !!next;
      },
    });
    const goal = target(F);
    on("flow-advanced", () => { waiting = !groups.length; show(pick.value, canvasUse.open()); });
    on("flow-back", () => { waiting = false; goal.drop(); if (take()) changed(); });
    // «Change» of the results ended them: these are the settings of the next run, and Advanced opens on the setting by itself
    if (goal.group()) document.getElementById("flow-advanced")?.click();
    pick.onchange = () => { const id = pick.value; if (take()) changed(); show(id); };

    return {
      plans: () => own.length ? [...own] : undefined,
      clear() { own.length = 0; shown = null; file.told = stale = ""; automatic(F); },
      end() { goal.drop(); ends.abort(); },
      /** after each check of the plan @param {any[]} plans @param {any} doc @param {any[]} libraries @param {any} [request] what was checked @returns {boolean} whether the plan is checked again, so this answer is old */
      update(plans, doc, libraries, request) {
        const texts = Object.fromEntries(libraries.map((/** @type {any} */ l) => [l.name, l.text]));
        groups = plans.map(p => ({ id: p.id, plan: p.plan, basis: basis(doc, p.id, request), texts: { ...texts, "samples.json": p.samples, ...(p.parent ? { "parent.json": p.parent } : {}), ...own[at(p.plan)]?.texts } }));
        if (file.adopt() || (!up() && expire())) { changed(); return true; }
        listed(pick, groups, doc);
        if (waiting) {
          waiting = false;
          if (groups.some(g => g.id === goal.group())) pick.value = goal.group();
          show(pick.value, true).then(goal.reach);
        }
        tell(notice, doc, [file.told, stale], id => release(plans.find(x => x.id === id)));
        return false;
      },
    };
  }
  /** @param {HTMLElement} host @param {any} group @param {any} plan @param {any} change */
  function parentChoices(host, group, plan, change) {
    for (const f of group?.files || []) {
      if (!f.name.endsWith(".pairing.json")) continue;
      let doc;
      try { doc = JSON.parse(f.text); } catch { continue; }
      const c = doc?.parent_choice;
      if (doc?.schema !== "tp-pairing/1" || !Number.isFinite(c?.rt) || !Array.isArray(c.alternatives)) continue;
      const box = node("details"), list = node("ul");
      // a time read in a raw file is said even when nothing else could be the parent
      const raw = Number.isFinite(c.raw_rt), title = raw ? "flow.choice.raw" : c.by === "given" ? "flow.choice.given" : "flow.choice.area";
      const said = I18N.t(title, { rt: c.rt, raw: c.raw_rt, count: c.products });
      if (raw && !c.alternatives.length) { host.append(node("p", said)); continue; }
      box.append(node("summary", said));
      if (c.differs) box.append(node("p", I18N.t("flow.choice.warning")));
      for (const alt of c.alternatives) {
        if (!Number.isFinite(alt?.rt) || alt.rt < 0) continue;
        const label = alt.differs == null ? I18N.t("flow.choice.unknown") :
          I18N.t(alt.differs ? "flow.choice.different" : "flow.choice.same", { count: alt.products });
        const item = node("li", I18N.t("flow.choice.time", { rt: alt.rt, label }) + " ");
        if (change && plan?.parent && alt.rt !== c.rt) {
          item.append(button(I18N.t("flow.choice.use", { rt: alt.rt }), () => change({ parent: plan.parent, samples: plan.samples, rt: alt.rt })));
        }
        list.append(item);
      }
      if (!list.childElementCount) continue;
      box.append(list);
      if (c.differs) box.open = true;
      host.append(box);
    }
  }
  U.canvas = { link, lines, parentChoices };
})();
