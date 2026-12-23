// @ts-check
// Rebuild the preview after each edit. Only the latest successful preview can start.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button, save } = U;
  /** @param {File} file */
  async function library(file) {
    const bytes = await file.arrayBuffer();
    const hash = await crypto.subtle.digest("SHA-256", bytes);
    const sha256 = Array.from(new Uint8Array(hash), b => b.toString(16).padStart(2, "0")).join("");
    return { name: file.name, bytes: file.size, sha256, text: new TextDecoder().decode(bytes) };
  }
  /** Whether the scans of an acquisition hold MS2 spectra to search; a list of transitions has none and needs none. @type {Record<string, string>} */
  const MS2 = { full: "flow.file.no.ms2", sim: "flow.file.no.ms2", dda: "flow.file.ms2", dia: "flow.file.ms2", epi: "flow.file.ms2", "ms2-targeted": "flow.file.ms2" };
  /** Whether a file has spectra for a library search @param {any} f */
  U.hasMs2 = f => MS2[f.acquisition] === "flow.file.ms2";
  /** What the engine read in a file, in words @param {any} f */
  function facts(f) {
    const resolution = f.resolution === "hr" ? I18N.t("flow.file.high") : f.resolution === "lr" ? I18N.t("flow.file.unit") : f.resolution;
    const kind = f.acquisition === "full" ? I18N.t("flow.file.full") : String(f.acquisition || "").toUpperCase();
    return [kind, resolution, ...(f.polarity_from === "ei" ? [I18N.t("flow.file.ei")] : f.polarity.map((/** @type {number} */ p) => I18N.t(p < 0 ? "flow.file.negative" : "flow.file.positive"))), MS2[f.acquisition] && I18N.t(MS2[f.acquisition])].filter(Boolean).join(" · ");
  }
  /** @param {any} q */
  function controls(q) {
    const preset = document.createElement("select");
    for (const id of ["auto", "q1", "mrm", "hrms", "dia"]) preset.add(new Option(U.words.preset(id), id));
    const pick = node("label", I18N.t("flow.start.preset"));
    pick.append(preset);
    const inputs = node("fieldset");
    inputs.append(node("legend", I18N.t("flow.start.files")));
    const checks = q.files.map((/** @type {any} */ f) => {
      const input = document.createElement("input");
      input.type = "checkbox";
      input.checked = true;
      const label = node("label");
      label.className = "flow-check";
      const text = node("span", f.name);
      text.append(node("small", facts(f)));
      label.append(input, text);
      inputs.append(label);
      return input;
    });
    const libs = document.createElement("input");
    libs.type = "file";
    libs.multiple = true;
    libs.accept = ".msp,.mgf";
    const label = node("label", I18N.t("flow.start.local.spectral.libraries"));
    label.append(libs);
    return { preset, pick, inputs, checks, label, libs };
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
  /** The groups, the roles and the files left out, with a button for the plan of each group.
   * @param {HTMLElement} status @param {HTMLElement} plansBox @param {any} preview @param {any[]} plans @param {any[]} libraries @param {any} sign the question of the polarity
   * @param {() => void} choose opens the libraries */
  function describe(status, plansBox, preview, plans, libraries, sign, choose) {
    sign.show(preview.doc);
    status.replaceChildren();
    plansBox.replaceChildren();
    for (const lib of libraries) status.append(node("p", lib.name + " · " + U.megabytes(lib.bytes)));
    for (const g of preview.doc.groups) {
      const plan = plans.find(p => p.id === g.group);
      const estimate = preview.groups.find((/** @type {any} */ x) => x.group === g.group);
      const why = U.words.reason(g);
      status.append(node("h3", U.words.group(g, preview.doc.groups)), ...(why ? [node("p", why)] : []));
      for (const f of g.files) status.append(node("div", f.file + " · " + U.words.role(f.role)));
      for (const n of g.notes || []) status.append(U.steps.unsearched(n) ? U.steps.noLibrary(choose) : node("p", n));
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
    for (const f of preview.doc.left_out) status.append(node("p", U.words.left(f)));
    if (!plans.length) status.append(node("p", I18N.t(preview.doc.left_out.length ? "flow.start.no.compatible.files.selected" : "flow.start.choose.a.file")));
  }
  /** The choices of the last run. A new run on the same files starts from them, so one change does not cost all the others.
   * @type {any} */ let last = null;
  /** @param {any} q */
  const same = q => q.files.map((/** @type {any} */ f) => f.name).join("\n");
  /** @param {any} q @param {any} form */
  function keep(q, { preset, checks, settings, sets, libs, installed, molecule, dialog, link, sign }) {
    last = {
      files: same(q), preset: preset.value, sign: sign.choice.value, checks: checks.map((/** @type {any} */ c) => c.checked), settings: settings.value, sets: [...sets],
      libs: [...libs.files], installed: installed.keep(), molecule: molecule.keep(), reports: [...choices.get(dialog)], plans: link.plans(),
    };
  }
  /** @param {any} q @param {any} form */
  function recall(q, { preset, checks, settings, sets, libs, installed, molecule, dialog, sign }) {
    if (last?.files !== same(q)) return;
    preset.value = last.preset;
    sign.choice.value = last.sign;
    checks.forEach((/** @type {any} */ c, /** @type {number} */ i) => { c.checked = last.checks[i]; });
    settings.value = last.settings;
    for (const [k, v] of last.sets) sets.set(k, v);
    const files = new DataTransfer();
    for (const f of last.libs) files.items.add(f);
    libs.files = files.files;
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
  /** @param {HTMLDialogElement} dialog @param {HTMLElement} body @param {HTMLElement} close
   * @param {any} F @param {any} lists @param {any} q */
  function configure(dialog, body, close, F, lists, q) {
    return new Promise(resolve => {
      const { preset, pick, inputs, checks, label, libs } = controls(q), sign = polarity();
      const advanced = node("details");
      const settings = document.createElement("textarea");
      settings.placeholder = I18N.t("flow.start.instance.name.value");
      const options = node("label", I18N.t("flow.start.plan.overrides.one.per.line"));
      options.append(settings);
      advanced.append(node("summary", I18N.t("flow.start.advanced")), options);
      const view = U.steps.row(), sets = /** @type {Map<string, string>} */ (new Map());
      const status = node("section");
      status.setAttribute("aria-live", "polite");
      let revision = 0;
      const start = button(I18N.t("flow.start.start"), () => {});
      start.className = "primary";
      const reset = button(I18N.t("flow.start.reset"), () => {
        resetReports?.();
        link.clear();
        sets.clear();
        settings.value = libs.value = sign.choice.value = "";
        installed.reset();
        molecule.reset();
        preset.value = "auto";
        for (const c of checks) c.checked = true;
        update();
      });
      view.panel("files").append(pick, inputs, sign.box, status);
      const molecule = U.molecule(() => {
        for (const k of [...sets.keys()]) if (/^tp[a-z]\./.test(k)) sets.delete(k);   // the steps of the molecule before
        update();
      });
      const installed = U.libraries(() => update());
      view.panel("identify").append(installed.box, label, molecule.box);
      const plansBox = node("div");
      view.panel("export").append(node("p", I18N.t("flow.step.export.why")), plansBox, advanced);
      body.replaceChildren(view.box);
      const notice = node("div");
      view.box.prepend(notice);
      const known = F.registry(lists).steps, steps = JSON.stringify(known);
      const link = U.canvas.link(F, known, sets, last?.files === same(q) && last.plans || [], update, notice);
      dialog.addEventListener("close", link.end, { once: true });
      const form = { preset, checks, settings, sets, libs, installed, molecule, dialog, link, sign };
      recall(q, form);
      const resetReports = U.reportPicker(view.panel("export"));
      const actions = bar(body, reset, start);
      async function update() {
        const turn = ++revision;
        start.disabled = true;
        status.replaceChildren(node("p", I18N.t("flow.start.checking.the.plan")));
        try {
          const files = sign.given(q.files.filter((/** @type {any} */ _, /** @type {number} */ i) => checks[i].checked));
          const lines = [...[...sets].map(([k, v]) => k + "=" + v), ...settings.value.split(/\r?\n/).map(s => s.trim()).filter(Boolean)];
          const own = await Promise.all(Array.from(libs.files || [], library)), libraries = [...own, ...await installed.ask(files, own.length)];
          const tp = await molecule.ask();
          const request = { ...q, files, preset: preset.value, sets: lines, libraries, ...(tp ? { tp } : {}), plans: link.plans() };
          if (turn !== revision || !dialog.open) return;
          const preview = await F.batch.preflight(request);
          if (turn !== revision || !dialog.open) return;
          const batch = await F.planWasm.batch(files, { ...request, steps });
          const plans = [];
          try {
            if (request.plans) F.batch.own(batch, request);
            for (let i = 0; i < batch.groups(); i++) plans.push(JSON.parse(batch.group(i)));
          } finally { batch.free(); }
          if (turn !== revision || !dialog.open) return;
          describe(status, plansBox, preview, plans, libraries, sign, () => view.open("identify", true));
          link.update(plans, preview.doc, libraries);
          const mine = new Set(preview.doc.groups.filter((/** @type {any} */ g) => g.own_plan).map((/** @type {any} */ g) => g.group));
          U.steps.plan(view, preview, plans, sets, libraries.length, molecule.show(preview.doc), mine);
          U.steps.forms(F, known, view, plans.filter(p => !mine.has(p.id)), sets, update);
          start.disabled = !plans.length || preview.doc.groups.some((/** @type {any} */ g) => g.state === "invalid");
          start.onclick = () => { keep(q, form); actions.remove(); resolve({ request, plans }); };
        } catch (error) {
          if (turn === revision) status.textContent = U.reason(error);
        }
      }
      body.oninput = update;
      close.focus();
      if (U.first) { view.open(U.first, true); U.first = ""; }   // a step that the results asked for
      update();
    });
  }
  U.configure = configure;
})();
