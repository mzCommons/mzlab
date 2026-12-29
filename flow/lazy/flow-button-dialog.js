// @ts-check
// Rebuild the preview after each edit. Only the latest successful preview can start.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button, save } = U;
  /** The notes of the engine that the page already tells in its own words: the box of the molecule, the tick of the regulatory lists, the conditions of the files. */
  const SAID = /^(TP search|proposed from the file names|the conditions name files|unit resolution: tp|no kinetics|the regulatory lists are not used|(tp\.link|the search for products) needs a (treated file|file to compare))/;
  /** @param {File} file */
  async function library(file) {
    const bytes = await file.arrayBuffer();
    const hash = await crypto.subtle.digest("SHA-256", bytes);
    const sha256 = Array.from(new Uint8Array(hash), b => b.toString(16).padStart(2, "0")).join("");
    return { name: file.name, bytes: file.size, sha256, text: new TextDecoder().decode(bytes) };
  }
  /** @param {any} q */
  function controls(q) {
    const preset = document.createElement("select");
    for (const id of ["auto", "q1", "mrm", "hrms", "dia"]) preset.add(new Option(U.words.preset(id), id));
    const pick = node("label", I18N.t("flow.start.preset"));
    pick.append(preset);
    const libs = document.createElement("input");
    libs.type = "file";
    libs.multiple = true;
    libs.accept = ".msp,.mgf";
    const label = node("label", I18N.t("flow.start.local.spectral.libraries"));
    label.append(libs);
    return { preset, pick, label, libs };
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
   * @param {HTMLElement} status @param {HTMLElement} read the kind of data, beside the preset: a group alone has its name there @param {HTMLElement} plansBox @param {any} preview @param {any[]} plans @param {any[]} libraries @param {any} sign the question of the polarity
   * @param {() => void} choose opens the libraries */
  function describe(status, read, plansBox, preview, plans, libraries, sign, choose) {
    sign.show(preview.doc);
    U.words.signs(preview.doc, plans);
    const groups = preview.doc.groups;
    read.textContent = groups.length === 1 ? U.words.group(groups[0], groups) : "";
    status.replaceChildren();
    plansBox.replaceChildren();
    for (const lib of libraries) if (lib.kind !== "lists") status.append(node("p", lib.name + ", " + U.megabytes(lib.bytes)));
    for (const g of groups) {
      const plan = plans.find(p => p.id === g.group);
      const estimate = preview.groups.find((/** @type {any} */ x) => x.group === g.group);
      const why = U.words.reason(g);
      status.append(...(groups.length > 1 ? [node("h3", U.words.group(g, groups))] : []), ...(why ? [node("p", why)] : []));
      for (const n of g.notes || []) if (!SAID.test(n) && !U.rows.skipped(n)) status.append(U.steps.unsearched(n) ? U.steps.noLibrary(choose) : node("p", n));
      if (estimate) status.append(node("p", I18N.t("flow.start.size", { size: estimate.input_mb, room: estimate.budget_mb })));
      const most = estimate?.detect;
      // the app answers `detect: null`: only a browser has a limit to name. Start stays on, the other files may still give a result
      if (most && estimate.high_mb && most.mb > estimate.high_mb) {
        const note = node("p", I18N.t("warn.flow.handoff.memory", { file: most.file, need: Math.ceil(most.mb), high: Math.floor(estimate.high_mb) }) + " " + I18N.t("warn.flow.handoff.app"));
        note.className = "flow-handoff";
        status.append(note);
      }
      if (plan) plansBox.append(button(I18N.t("flow.start.save.plan") + (plans.length > 1 ? " " + g.group : ""), () => save(g.group + ".json", JSON.stringify(plan.plan, null, 2))));
    }
    for (const f of preview.doc.left_out) status.append(node("p", U.words.left(f, preview.doc.preset)));
    if (!plans.length) status.append(node("p", I18N.t(preview.doc.left_out.length ? "flow.start.no.compatible.files.selected" : "flow.start.choose.a.file")));
  }
  /** The choices of the last settings. New settings that share a file start from them, so one change (or one more file) does not cost all the others.
   * @type {any} */ let last = null;
  /** @param {any} q */
  const same = q => q.files.map((/** @type {any} */ f) => f.name).join("\n");
  /** @param {any} q */
  const shared = q => { const was = last?.files.split("\n") || []; return q.files.some((/** @type {any} */ f) => was.includes(f.name)); };
  /** @param {any} q @param {any} form */
  function keep(q, { preset, settings, sets, libs, suspects, regulatory, installed, molecule, dialog, link, sign }) {
    U.leave = null;      // kept once: by Start, or by the page that closes the settings
    last = {
      files: same(q), preset: preset.value, sign: sign.choice.value, settings: settings.value, sets: [...sets],
      libs: [...libs.files], suspects: suspects.keep(), regulatory: regulatory.keep(), installed: installed.keep(), molecule: molecule.keep(), reports: [...choices.get(dialog)], plans: link.plans(),
    };
  }
  /** @param {any} q @param {any} form */
  function recall(q, { preset, settings, sets, libs, suspects, regulatory, installed, molecule, dialog, sign }) {
    if (!shared(q)) return;
    preset.value = last.preset;
    sign.choice.value = last.sign;
    settings.value = last.settings;
    for (const [k, v] of last.sets) sets.set(k, v);
    const files = new DataTransfer();
    for (const f of last.libs) files.items.add(f);
    libs.files = files.files;
    suspects.restore(last.suspects);
    regulatory.restore(last.regulatory);
    installed.restore(last.installed);
    molecule.restore(last.molecule);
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
  /** The preset and the kind of data it reads, beside the title. @param {HTMLElement} dialog @param {HTMLElement} pick @param {HTMLElement} read */
  function heading(dialog, pick, read) {
    const box = node("div");
    box.className = "flow-read";
    read.setAttribute("role", "status");
    box.append(pick, read);
    dialog.querySelector("h2")?.after(box);
    return box;
  }
  /** Under the steps: the question of the run, always in view, beside the panel of the open step. @param {any} view @param {HTMLElement} notice @param {HTMLElement[]} goal */
  function split(view, notice, ...goal) {
    const both = node("div"), ask = node("div"), work = node("div");
    view.box.className = "flow-setup";
    both.className = "flow-split";
    ask.append(...goal);
    const said = ask.querySelector(".flow-tp-said");
    said?.parentElement?.firstElementChild?.after(said);      // the name and the formula belong to the drawing
    work.append(...view.box.querySelectorAll(":scope > .flow-panel"));
    both.append(ask, work);
    view.box.append(notice, both);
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
  /** Start is off while the plan is checked. Pressed with a value just typed, it ends that edit first, and the run begins when the plan with the value is checked. */
  function starter() {
    const start = button(I18N.t("flow.start.start"), () => {});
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
  /** @param {HTMLDialogElement} dialog @param {HTMLElement} body
   * @param {any} F @param {any} lists @param {any} q */
  function configure(dialog, body, F, lists, q) {
    return new Promise(resolve => {
      const { preset, pick, label, libs } = controls(q), sign = polarity(), sets = /** @type {Map<string, string>} */ (new Map()), conditions = U.conditionFields(sets, () => update()), list = U.files(q.files, () => update(), conditions);
      const advanced = node("details"), settings = document.createElement("textarea"), plansBox = node("div"), notice = node("div");
      settings.placeholder = I18N.t("flow.start.instance.name.value");
      const options = node("label", I18N.t("flow.start.plan.overrides.one.per.line"));
      options.append(settings);
      advanced.append(node("summary", I18N.t("flow.start.advanced")), options);
      const view = U.steps.row();
      const status = node("section");
      status.setAttribute("aria-live", "polite");
      let revision = 0;
      const { start, checking, checked } = starter();
      const reset = button(I18N.t("flow.start.reset"), () => {
        resetReports?.();
        link.clear();
        sets.clear();
        settings.value = libs.value = sign.choice.value = "";
        suspects.reset();
        regulatory.reset();
        installed.reset();
        molecule.reset();
        preset.value = "auto";
        list.reset();
        update();
      });
      status.className = "flow-status";
      view.panel("files").append(list.box, sign.box, status);
      const read = node("span"), top = heading(dialog, pick, read);
      preset.onchange = () => update();      // outside the body, whose fields ask for the plan by themselves
      const molecule = U.molecule(q.files, () => {
        for (const k of [...sets.keys()]) if (/^tp[a-z]\./.test(k)) sets.delete(k);   // the steps of the molecule before
        update();
      });
      const regulatory = U.lists.picker(() => update()), installed = U.libraries(() => { regulatory.forget(); update(); });
      const rules = U.rows.align(sets, () => update()), formulas = U.rows.identify(sets, () => update()), suspects = U.suspects.picker(sets), tolerance = U.tolerance(F, F.registry(lists).steps, sets, () => update());
      view.panel("find").append(tolerance.box); view.panel("align").append(rules.box); view.panel("identify").append(installed.box, label, regulatory.box, formulas.box, suspects.box);
      view.panel("export").append(node("p", I18N.t("flow.step.export.why")), plansBox, advanced);
      body.replaceChildren(view.box);
      const need = U.need();
      split(view, notice, molecule.box, need.box);
      const known = F.registry(lists).steps, steps = JSON.stringify(known);
      const link = U.canvas.link(F, known, sets, last?.files === same(q) && last.plans || [], update, notice);
      dialog.addEventListener("close", link.end, { once: true, capture: true });      // before the page reads what waits (`guidedPlan`)
      const form = { preset, settings, sets, libs, suspects, regulatory, installed, molecule, dialog, link, sign };
      recall(q, form); U.leave = () => { entered(); keep(q, form); };
      const resetReports = U.reportPicker(view.panel("export"));
      const actions = bar(body, reset, start);
      async function update() {
        const turn = ++revision;
        checking();
        status.replaceChildren(node("p", I18N.t("flow.start.checking.the.plan")));
        try {
          await new Promise(done => setTimeout(done));      // an edit ended by Tab: the focus moves first, so the new forms keep it
          if (turn !== revision || !dialog.open) return;
          const files = sign.given(q.files.filter(list.on)), masses = await suspects.ask();
          const own = await Promise.all(Array.from(libs.files || [], library)), named = [...own, ...await installed.ask(files, own.length)];
          const official = await regulatory.ask(files, preset.value, named.length, sets), libraries = [...named, ...masses, ...official.lists];
          const lines = [...official.lines, ...[...sets].map(([k, v]) => k + "=" + v), ...settings.value.split(/\r?\n/).map(s => s.trim()).filter(Boolean)];
          const tp = await molecule.ask();
          const request = { ...q, files, preset: preset.value, sets: lines, libraries, ...(tp ? { tp } : {}), plans: link.plans() };
          if (turn !== revision || !dialog.open) return;
          const preview = await F.batch.preflight(request);
          if (turn !== revision || !dialog.open) return;
          const plans = await planned(F, { ...request, steps });
          if (turn !== revision || !dialog.open) return;
          for (const part of [list, conditions, rules, formulas, suspects, regulatory, tolerance]) part.show(preview.doc, plans);
          describe(status, read, plansBox, preview, plans, libraries, sign, () => view.open("identify", true));
          link.update(plans, preview.doc, libraries);
          const mine = new Set(preview.doc.groups.filter((/** @type {any} */ g) => g.own_plan).map((/** @type {any} */ g) => g.group));
          U.steps.plan(view, preview, plans, sets, named.length, molecule.show(preview.doc, tp), mine, tolerance);
          U.steps.forms(F, known, view, plans.filter(p => !mine.has(p.id)), sets, update, tolerance);
          start.disabled = !plans.length || preview.doc.groups.some((/** @type {any} */ g) => g.state === "invalid");
          start.onclick = need.show(preview.doc.groups, () => { keep(q, form); U.mass = molecule.mass(); top.remove(); actions.remove(); resolve({ request, plans }); });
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
