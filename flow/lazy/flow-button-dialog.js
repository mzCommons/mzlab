// @ts-check
// Rebuild the preview after each edit. Only the latest successful preview can start.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button, save } = U;
  /** The notes of the engine that the page already tells in its own words: the box of the molecule, the tick of the regulatory lists, the conditions of the files. */
  const SAID = /^(TP search|proposed from the file names|the conditions name files|unit resolution: tp|no kinetics|the regulatory lists are not used|(tp\.link|the search for products) needs a (treated file|file to compare))/;
  /** @param {any} q */
  function controls(q) {
    const preset = document.createElement("select");
    for (const id of ["auto", "q1", "mrm", "hrms", "dia"]) preset.add(new Option(U.words.preset(id), id));
    const pick = node("label", I18N.t("flow.start.preset"));
    pick.append(preset);
    return { preset, pick };
  }
  /** The question for the files that declare no polarity: hidden until the engine leaves one out for it. An answer runs them (`flow batch --polarity`). */
  function polarity() {
    const box = node("label", I18N.t("flow.polarity.ask") + " "), choice = document.createElement("select");
    for (const [value, key] of [["", "flow.polarity.choose"], ["1", "flow.file.positive"], ["-1", "flow.file.negative"]]) choice.add(new Option(I18N.t(key), value));
    box.append(choice);
    box.hidden = true;
    return {
      box, choice,
      /** The files with the answer; a file that declares its polarity keeps it. @param {any[]} files */
      given: files => choice.value ? files.map(f => f.polarity.length ? f : { ...f, polarity: [Number(choice.value)], polarity_from: "user" }) : files,
      /** @param {any} doc the batch */
      show(doc) { box.hidden = !choice.value && !doc.left_out.some((/** @type {any} */ f) => f.reason === "unknown_polarity"); },
    };
  }
  // Keep the choices with this dialog only. The table never waits for a report.
  const choices = new WeakMap();
  /** @param {HTMLElement} host @param {any} [data] */
  U.reportPicker = (host, data) => {
    const dialog = host.closest("dialog");
    if (!dialog) return;
    if (!choices.has(dialog)) choices.set(dialog, new Set());
    const selected = data ? new Set(choices.get(dialog)) : choices.get(dialog);
    const panel = document.createElement("details");
    const title = node("summary", I18N.t("flow.report.title"));
    const area = node("div");
    panel.append(title, area);
    host.append(panel);
    panel.oninput = e => e.stopPropagation();
    let loaded = false;
    panel.ontoggle = async () => {
      if (!panel.open || loaded) return;
      loaded = true;
      area.textContent = I18N.t("flow.report.loading");
      try {
        await /** @type {any} */ (window).TPLAZY.load("flow-button-reports.js");
        if (panel.isConnected && dialog.open) U.mountReports(area, selected, data);
      } catch (_) { loaded = false; area.textContent = I18N.t("flow.report.failed"); }
    };
    if (selected.size) panel.open = true;
    return () => { selected.clear(); for (const c of area.querySelectorAll("input")) c.checked = false; };
  };
  /** The groups and the files left out, with a button for the plan of each group. The files and their roles are in the list of the step.
   * @param {HTMLElement} status @param {HTMLElement} plansBox @param {any} preview @param {any[]} plans @param {any[]} libraries @param {any} sign the question of the polarity
   * @param {() => void} choose opens the libraries */
  function describe(status, plansBox, preview, plans, libraries, sign, choose) {
    sign.show(preview.doc);
    U.words.signs(preview.doc, plans);
    status.replaceChildren();
    plansBox.replaceChildren();
    for (const lib of libraries) if (lib.kind !== "lists") status.append(node("p", lib.name + ", " + U.megabytes(lib.bytes)));
    for (const g of preview.doc.groups) {
      const plan = plans.find(p => p.id === g.group);
      const estimate = preview.groups.find((/** @type {any} */ x) => x.group === g.group);
      const why = U.words.reason(g);
      const title = node("h3", U.words.group(g, preview.doc.groups));
      if (estimate) title.title = I18N.t("flow.start.size", { size: estimate.input_mb, room: estimate.budget_mb });
      status.append(title, ...(why ? [node("p", why)] : []));
      for (const n of g.notes || []) if (!SAID.test(n) && !U.rows.skipped(n)) status.append(U.steps.unsearched(n) ? U.steps.noLibrary(choose) : node("p", n));
      const most = estimate?.detect;
      // the app answers `detect: null`: only a browser has a limit to name. Start stays on, the other files may still give a result
      if (most && estimate.high_mb && most.mb > estimate.high_mb) {
        const note = node("p", I18N.t("warn.flow.handoff.memory", { file: most.file, need: Math.ceil(most.mb), high: Math.floor(estimate.high_mb) }) + " " + I18N.t("warn.flow.handoff.app"));
        note.className = "flow-handoff";
        status.append(note);
      }
      if (plan) plansBox.append(button(I18N.t("flow.start.save.plan") + (plans.length > 1 ? " " + g.group : ""), () => save(g.group + ".json", JSON.stringify(plan.plan, null, 2))));
    }
    const out = preview.doc.left_out.map((/** @type {any} */ f) => node("p", U.words.left(f, preview.doc.preset)));
    status.append(.../** @type {any} */ (globalThis).FLOW?.refusedNotes?.() || []);      // the files Data did not read are in no group and in no list of the engine
    if (out.length > 3) {      // the list says which ones; the reasons open on request
      const more = node("details");
      more.append(node("summary", I18N.t("flow.setup.left", { n: out.length })), ...out);
      status.append(more);
    } else status.append(...out);
    if (!plans.length) status.append(node("p", I18N.t(preview.doc.left_out.length ? "flow.start.no.compatible.files.selected" : "flow.start.choose.a.file")));
  }
  /** The choices of the last settings. New settings that share a file start from them, so one change (or one more file) does not cost all the others.
   * @type {any} */ let last = null;
  /** @param {any} q */
  const same = q => q.files.map((/** @type {any} */ f) => f.name).join("\n");
  /** @param {any} q */
  const shared = q => { const was = last?.files.split("\n") || []; return q.files.some((/** @type {any} */ f) => was.includes(f.name)); };
  /** @param {any} q @param {any} form */
  function keep(q, { preset, settings, sets, suspects, regulatory, installed, molecule, dialog, link, sign, picks, compare }) {
    U.leave = null;      // kept once: by Start, or by the page that closes the settings
    last = {
      files: same(q), preset: preset.value, sign: sign.choice.value, settings: settings.value, sets: [...sets],
      suspects: suspects.keep(), regulatory: regulatory.keep(), installed: installed.keep(), molecule: molecule.keep(), reports: [...choices.get(dialog)], plans: link.plans(), picks: picks.keep(), compare: compare.keep(),
    };
  }
  /** @param {any} q @param {any} form */
  function recall(q, { preset, settings, sets, suspects, regulatory, installed, molecule, dialog, sign, picks, compare }) {
    if (!shared(q)) return;
    preset.value = last.preset;
    sign.choice.value = last.sign;
    settings.value = last.settings;
    for (const [k, v] of last.sets) sets.set(k, v);
    suspects.restore(last.suspects);
    regulatory.restore(last.regulatory);
    installed.restore(last.installed);
    molecule.restore(last.molecule);
    picks.restore(last.picks);
    compare.restore(last.compare);
    choices.set(dialog, new Set(last.reports));
  }
  /** The bar of the main buttons, above the settings. @param {HTMLElement} body @param {HTMLElement[]} buttons */
  function bar(body, ...buttons) {
    const box = node("div");
    box.className = "flow-actions";
    box.append(...buttons);
    body.before(box);
    return box;
  }
  /** The values to compare (flow-button-sweep.js), whose block loads when it is opened. @param {any} F @param {any[]} known @param {() => void} changed */
  function comparing(F, known, changed) {
    const box = node("details");
    /** @type {any} */ let part = null;
    box.id = "flow-compare";
    const name = node("summary", I18N.t("flow.sweep.title"));
    name.title = I18N.t("flow.sweep.help");
    box.append(name);
    const load = async () => {
      if (part) return;
      await /** @type {any} */ (window).TPLAZY.load("flow-button-sweep.js");
      if (!part) { part = U.sweep(F, known, changed); box.append(part.box); changed(); }
    };
    box.ontoggle = () => { if (box.open) void load(); };
    return {
      box,
      keep: () => part?.on() ? part.keep() : null,
      /** @param {any} was */
      restore(was) { if (was) void load().then(() => { box.open = true; part.restore(was); changed(); }); },
      reset() { part?.reset(); },
      check: async (/** @type {any[]} */ ...of) => part ? part.check(...of) : null,
    };
  }
  /** The plan of each group. @param {any} F @param {any} request */
  async function planned(F, request) {
    const batch = await F.planWasm.batch(request.files, request), plans = [];
    try {
      if (request.plans) F.batch.own(batch, request);
      for (let i = 0; i < batch.groups(); i++) plans.push(JSON.parse(batch.group(i)));
    } finally { batch.free(); }
    return plans;
  }
  /** Ends the edit of the field in use, if text was typed in it (formBox, flow-button-steps.js). */
  const entered = () => { const at = /** @type {HTMLElement | null} */ (document.activeElement); if (at?.matches("[data-typed]")) at.blur(); };
  /** Start is off while the plan is checked. Pressed with a value just typed, it ends that edit first, and the run begins when the plan with the value is checked. @param {string} label */
  function starter(label) {
    const start = button(label, () => {});
    let pressed = false, go = false;
    start.className = "primary";
    start.onpointerdown = () => { pressed = true; entered(); pressed = false; };
    return {
      start,
      checking() { start.disabled = !pressed; if (pressed) start.onclick = () => { go = start.disabled = true; }; },
      /** @param {boolean} ok */
      checked(ok) { const now = go && ok; go = false; if (now) start.click(); },
    };
  }
  /** Two columns in the panels about a molecule: their settings and, beside them, the molecule. There is one box of it, in the panel that is open.
   * @param {any} view @param {Record<string, HTMLElement[]>} parts @param {HTMLElement} molecule */
  function split(view, parts, molecule) {
    const sides = Object.fromEntries(Object.entries(parts).map(([id, mine]) => {
      const main = node("div"), side = node("div"), panel = view.panel(id);
      main.append(...mine);
      panel.classList.add("flow-two");
      panel.prepend(main, side);
      return [id, side];
    }));
    view.onopen = (/** @type {string} */ id) => sides[id]?.append(molecule);
    sides.files.append(molecule);
  }
  /** The place under the settings for a first look at the files (`U.preview`): it shows when there is something to show, and Start never waits for it. */
  function glance() {
    const host = node("section"), box = node("div");
    let turn = 0;
    host.id = "flow-preview";
    host.className = "flow-preview";
    host.hidden = true;
    host.append(node("h3", I18N.t("flow.setup.preview")), box);
    return {
      host,
      /** @param {{ files: any[], request: any, doc: any, plans: any[] }} what */
      async show(what) {
        const mine = ++turn;
        let some = false;
        try { some = !!await U.preview?.(box, what); } catch (error) { console.error(error); }
        if (mine === turn) host.hidden = !some;
      },
    };
  }
  /** Beside the settings of Find: the base peak chromatogram of the time zero, or of the first file, with a line at the heights the user typed. @param {any} view */
  function trace(view) {
    const side = node("div"), title = node("h3"), box = node("div");
    let turn = 0, ready = false, what = /** @type {any} */ (null);
    side.hidden = true;
    side.append(title, box);
    view.whenOpen("find", async () => { await /** @type {any} */ (window).TPLAZY.load("flow-button-figures.js"); ready = true; await draw(); });
    async function draw() {
      if (!ready || !what) return;
      const mine = ++turn, { files, heights } = what, of = files.find((/** @type {any} */ f) => f.role === "t0") || files[0], open = of && U.ticks.file(of.file);
      const d = open?.kind === "full" ? await getChrom(open.k, "bpc", 1).catch(() => null) : null;
      if (mine !== turn) return;
      side.hidden = !(d?.rt.length > 1);
      if (side.hidden) return;
      title.textContent = of.file.replace(/\.[^.]+$/, "");
      title.title = I18N.t("flow.setup.bpc");
      box.replaceChildren(U.figures.fluid((/** @type {number} */ w) => U.figures.levels(w, 240, { name: of.file, colour: open.color, rt: d.rt, y: d.y }, heights)));
    }
    return {
      side,
      /** @param {any} doc flowbatch/1 @param {Map<string, string>} sets the edits */
      show(doc, sets) {
        const typed = [...sets].filter(([k]) => /\.(floor|min_height)$/.test(k)).map(([, v]) => Number(v)).filter(v => v > 0);
        what = { files: doc.groups.flatMap((/** @type {any} */ g) => g.files), heights: [...new Set(typed)] };
        return draw();
      },
    };
  }
  /** The libraries and the lists of the run; none without Identify. @param {any} form @param {any[]} files @param {boolean} on */
  async function given({ suspects, installed, regulatory, preset, sets }, files, on) {
    if (!on) return { named: [], libraries: [], official: { lines: [], lists: [] } };
    const masses = await suspects.ask(), named = await installed.ask(files);
    const official = await regulatory.ask(files, preset.value, named.length, sets);
    return { named, official, libraries: [...named, ...masses, ...official.lists] };
  }
  /** `adding`: the settings of one more study of a run that goes on (flow-button-queue.js): no comparison, no first look, Start is "Add to queue" and there is a way out.
   * @param {HTMLDialogElement} dialog @param {HTMLElement} body
   * @param {any} F @param {any} lists @param {any} q @param {boolean} [adding] */
  function configure(dialog, body, F, lists, q, adding = false) {
    return new Promise(resolve => {
      const { preset, pick } = controls(q), sign = polarity(), sets = /** @type {Map<string, string>} */ (new Map()), conditions = U.conditionFields(sets, () => update()), list = U.files(q.files, () => update(), conditions);
      const advanced = node("details"), settings = document.createElement("textarea"), plansBox = node("div"), notice = node("div");
      settings.placeholder = I18N.t("flow.start.instance.name.value");
      const options = node("label", I18N.t("flow.start.plan.overrides.one.per.line"));
      options.append(settings);
      advanced.append(node("summary", I18N.t("flow.start.advanced")), options);
      const view = U.steps.row(false, true);
      const status = node("section");
      status.setAttribute("aria-live", "polite");
      let revision = 0;
      const { start, checking, checked } = starter(I18N.t(adding ? "flow.queue.join" : "flow.start.start"));
      const reset = button(I18N.t("flow.start.reset"), () => {
        resetReports?.();
        for (const part of [link, sets]) part.clear();
        for (const part of [suspects, regulatory, installed, molecule, picks, list, compare]) part.reset();
        settings.value = sign.choice.value = ""; preset.value = "auto";
        update();
      });
      list.head.append(pick);
      const molecule = U.molecule(q.files, () => {
        for (const k of [...sets.keys()]) if (/^tp[a-z]\./.test(k)) sets.delete(k);   // the steps of the molecule before
        update();
      });
      const regulatory = U.lists.picker(() => update()), installed = U.libraries(() => { regulatory.forget(); update(); });
      const rules = U.rows.align(sets, () => update()), formulas = U.rows.identify(sets, () => update()), suspects = U.suspects.picker(sets), tolerance = U.tolerance(F, F.registry(lists).steps, sets, () => update());
      const chart = trace(view); view.panel("find").classList.add("flow-two"); view.panel("find").append(tolerance.box, chart.side); view.panel("align").append(rules.box); view.panel("identify").append(installed.box, regulatory.box, formulas.box, suspects.box);
      view.panel("export").append(plansBox, advanced);
      body.replaceChildren(view.box);
      view.box.className = "flow-setup";
      const picks = U.picks(F, F.registry(lists).steps, view, molecule, sets, tolerance);
      split(view, { files: [list.box, sign.box, status], identify: [...view.panel("identify").children] }, molecule.box);
      const need = U.need(), { host: early, show: look } = glance(); view.panel("files").before(need.box, notice);
      const known = F.registry(lists).steps, steps = JSON.stringify(known), compare = comparing(F, known, () => update()); view.box.append(...(adding ? [] : [compare.box, early]));
      const link = U.canvas.link(F, known, sets, last?.files === same(q) && last.plans || [], update, notice);
      dialog.addEventListener("close", link.end, { once: true, capture: true });      // before the page reads what waits (`guidedPlan`)
      const form = { preset, settings, sets, suspects, regulatory, installed, molecule, dialog, link, sign, picks, compare };
      recall(q, form); U.leave = () => { entered(); keep(q, form); };
      const resetReports = U.reportPicker(view.panel("export"));
      const actions = bar(body, ...(adding ? [button(I18N.t("flow.queue.keep.out"), () => { entered(); keep(q, form); actions.remove(); resolve(null); })] : []), reset, start);
      async function update() {
        const turn = ++revision;
        checking();
        status.replaceChildren(node("p", I18N.t("flow.start.checking.the.plan")));
        try {
          await new Promise(done => setTimeout(done));      // an edit ended by Tab: the focus moves first, so the new forms keep it
          if (turn !== revision || !dialog.open) return;
          const files = sign.given(q.files.filter(list.on)), on = picks.on(), { named, libraries, official } = await given(form, files, on);
          const lines = [...official.lines, ...picks.lines([...sets]).map(([k, v]) => k + "=" + v), ...settings.value.split(/\r?\n/).map(s => s.trim()).filter(Boolean)];
          const tp = on ? await molecule.ask() : undefined;
          const request = { ...q, files, preset: preset.value, sets: lines, libraries, ...(tp ? { tp } : {}), plans: link.plans() };
          if (turn !== revision || !dialog.open) return;
          const preview = await F.batch.preflight(request);
          if (turn !== revision || !dialog.open) return;
          const plans = await planned(F, { ...request, steps });
          if (turn !== revision || !dialog.open) return;
          for (const part of [list, conditions, rules, formulas, suspects, regulatory, tolerance]) part.show(preview.doc, plans);
          describe(status, plansBox, preview, plans, libraries, sign, () => view.open("identify", true));
          if (link.update(plans, preview.doc, libraries, request)) return;
          const mine = new Set(preview.doc.groups.filter((/** @type {any} */ g) => g.own_plan).map((/** @type {any} */ g) => g.group));
          U.steps.plan(view, preview, plans, sets, named.length, on ? molecule.show(preview.doc, tp) : "", mine, tolerance);
          U.steps.forms(F, known, view, plans.filter(p => !mine.has(p.id)), sets, update, tolerance);
          picks.show(plans.filter(p => !mine.has(p.id)));
          void chart.show(preview.doc, sets); if (!adding) look({ files, request, doc: preview.doc, plans });      // the first look computes: the running study has the memory
          const sweep = plans.length && !adding ? await compare.check(request, plans, !!link.plans()?.length) : null;
          if (turn !== revision || !dialog.open) return;
          start.disabled = !plans.length || preview.doc.groups.some((/** @type {any} */ g) => g.state === "invalid");
          start.onclick = need.show(preview.doc.groups, () => { keep(q, form); const mass = molecule.mass(); if (!adding) U.mass = mass; actions.remove(); resolve({ request, plans, sweep, mass }); });
          checked(true);
        } catch (error) {
          if (turn === revision) { checked(false); status.textContent = U.reason(error); }
        }
      }
      body.oninput = update;
      if (U.first === "molecule") molecule.focus(); else if (U.first) view.open(U.first, true);   // what the results asked for
      U.first = "";
      update();
    });
  }
  U.configure = configure;
})();
