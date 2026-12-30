// @ts-check
// The main choice of a step, in its card on the settings of Flow: detection automatic or by hand, the widest RT gap of a row, what Identify looks for. Each one writes what the panel of
// the step writes, so the two always agree. A card is a tab, which cannot hold a control: the choices lie on the cards in a grid of their own.
// Only Identify can be switched off: the table of the engine is made by Align, and the results read the table that Export writes.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  const GAP = "rt_gap", GAPS = [.05, .1, .2, .5, 1];

  /** @param {any} F @param {any[]} known the registry @param {any} view the row of steps @param {any} molecule @param {Map<string, string>} sets @param {any} tolerance */
  U.picks = (F, known, view, molecule, sets, tolerance) => {
    const grid = node("div"), row = node("div"), cells = /** @type {Record<string, HTMLElement>} */ ({}), find = pick("find"), align = pick("align"), identify = pick("identify"), use = document.createElement("input");
    /** the steps Identify had in the plans, by the name an edit gives them */
    let mine = /** @type {string[]} */ ([]), key = "", steps = /** @type {any[]} */ ([]);
    grid.className = "flow-picks";
    row.className = "flow-row";
    for (const id of Object.keys(U.steps.names)) {
      const cell = cells[id] = node("div");
      cell.className = "flow-pick";
      grid.append(cell);
    }
    view.list.before(row);
    row.append(view.list, grid);
    use.type = "checkbox";
    use.checked = true;
    use.title = I18N.t("flow.setup.use");
    use.setAttribute("aria-label", use.title);
    cells.identify.append(identify, use);
    cells.find.append(find);
    cells.align.append(align);

    /** @param {string} id */
    function pick(id) {
      const select = document.createElement("select");
      select.setAttribute("aria-label", I18N.t(`flow.setup.${id}.pick`));
      return select;
    }
    /** @param {HTMLSelectElement} select @param {[string, string][]} options @param {string} value */
    function fill(select, options, value) {
      if (JSON.stringify(options) !== select.dataset.of) select.replaceChildren(...options.map(([v, text]) => new Option(text, v)));
      select.dataset.of = JSON.stringify(options);
      select.value = value;
    }
    const goals = () => /** @type {HTMLInputElement[]} */ ([...molecule.box.querySelectorAll(":scope > label > input[type=radio]")]);
    const kinds = () => /** @type {HTMLInputElement[]} */ ([...molecule.box.querySelectorAll(".flow-profile input[type=radio]")]);
    const text = (/** @type {HTMLInputElement} */ input) => (input.closest("label")?.textContent || "").trim();
    const answer = (/** @type {HTMLInputElement | undefined} */ input) => { if (input && !input.checked) { input.checked = true; input.dispatchEvent(new Event("change")); } };

    // on `input`, which then reaches the settings: the plan is asked once, with the choice in place
    find.oninput = e => {
      if (find.value === "hand") {
        e.stopPropagation();
        find.value = "auto";
        view.open("find");
        /** @type {HTMLElement | null} */ (view.panel("find").querySelector(":is(input,select):not(:disabled)"))?.focus();
        return;
      }
      const ids = new Set(steps.filter(s => U.steps.stage(s.step) === "find").map(s => s.id));
      for (const k of [...sets.keys()]) if (ids.has(k.split(".")[0]) || tolerance.repeats(k)) sets.delete(k);
    };
    align.oninput = () => { if (align.value) sets.set(key, align.value); else sets.delete(key); };
    identify.oninput = () => {
      const [all, one, polymer] = goals();
      if (identify.value === "all") { answer(all); return; }
      if (identify.value === "polymer") { view.open("identify"); answer(polymer); return; }
      answer(one);
      answer(kinds()[Number(identify.value)]);
      if (molecule.keep().text) identify.focus(); else { view.open("identify"); void molecule.focus(); }
    };
    const draw = () => {
      const off = !use.checked;
      identify.disabled = off;
      molecule.box.disabled = off;
      view.panel("identify").classList.toggle("flow-off", off);
      for (const part of view.panel("identify").children) part.inert = off;
    };
    use.oninput = draw;
    return {
      /** Whether Identify runs. */
      on: () => use.checked,
      /** The edits that go to the engine: without Identify, none of its steps. @param {[string, string][]} lines */
      lines: lines => use.checked ? lines : lines.filter(([k]) => !mine.includes(k.split(".")[0])),
      /** @param {any[]} plans the ones the settings edit */
      show(plans) {
        steps = plans.flatMap(p => p.plan.steps);
        if (use.checked) mine = [...new Set([...mine, ...steps.filter(s => U.steps.stage(s.step) === "identify").map(s => s.id)])];
        const at = (/** @type {string} */ id) => steps.some(s => U.steps.stage(s.step) === id), n = U.steps.changed(steps, sets, "find", tolerance);
        find.hidden = !at("find");
        fill(find, [["auto", I18N.t("flow.step.auto")], n ? ["now", U.steps.edits(n)] : ["hand", I18N.t("flow.setup.hand")]], n ? "now" : "auto");
        const inst = steps.find(s => s.step.startsWith("features.align@")), step = inst && known.find(s => s.id === "features.align"), start = step && F.defaults(inst, step)[GAP];
        align.hidden = typeof start !== "number";
        if (inst && !align.hidden) {
          key = inst.id + "." + GAP;
          const now = sets.get(key), has = now != null && Number(now) !== start;
          const all = [...new Set([...GAPS, start, ...(has ? [Number(now)] : [])])].sort((a, b) => a - b);
          fill(align, all.map(v => [v === start ? "" : String(v), I18N.t("flow.setup.within", { n: I18N.num(v) })]), has ? String(Number(now)) : "");
        }
        const [all, one, polymer] = goals(), sorts = kinds();
        identify.hidden = !all;
        if (all) fill(identify, [["all", text(all)], ...sorts.map((x, i) => /** @type {[string, string]} */ ([String(i), text(x)])), ...(polymer ? [/** @type {[string, string]} */ (["polymer", I18N.t("flow.goal.polymer.short")])] : [])], polymer?.checked ? "polymer" : one?.checked ? String(Math.max(0, sorts.findIndex(x => x.checked))) : "all");
        for (const [id, select] of Object.entries({ find, align, identify })) view.picked(id, !select.hidden);
        if (!use.checked) view.say("identify", I18N.t("flow.setup.off"));
        draw();
      },
      keep: () => ({ on: use.checked, mine }),
      /** @param {{ on: boolean, mine: string[] }} was */
      restore(was) { use.checked = was.on; mine = was.mine; draw(); },
      reset() { use.checked = true; draw(); },
    };
  };
})();
