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
  function tpOption() {
    const label = node("label");
    const input = document.createElement("input");
    input.type = "checkbox";
    input.disabled = true;
    const reason = node("small", I18N.t("flow.start.tp.unavailable"));
    reason.id = "flow-tp-reason";
    input.setAttribute("aria-describedby", reason.id);
    label.className = "flow-check";
    label.append(input, node("span", I18N.t("flow.start.tp.search")));
    const option = document.createDocumentFragment();
    option.append(label, reason);
    return option;
  }
  /** @param {any} q */
  function controls(q) {
    const preset = document.createElement("select");
    for (const [id, name] of Object.entries({ auto: I18N.t("flow.start.automatic"), q1: I18N.t("flow.start.qqq.q1.epi"), mrm: I18N.t("flow.start.mrm.srm"), hrms: I18N.t("flow.start.hrms.ms1.dda"), dia: I18N.t("flow.start.dia") })) preset.add(new Option(name, id));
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
      text.append(node("small", [f.acquisition, f.resolution, f.polarity.join(", ")].join(" · ")));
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
    if (data && selected.size) panel.open = true;
    return () => { selected.clear(); for (const c of area.querySelectorAll("input")) c.checked = false; };
  };
  /** @param {HTMLDialogElement} dialog @param {HTMLElement} body @param {HTMLElement} close
   * @param {any} F @param {any} lists @param {any} q */
  function configure(dialog, body, close, F, lists, q) {
    return new Promise(resolve => {
      const { preset, pick, inputs, checks, label, libs } = controls(q);
      const advanced = node("details");
      const settings = document.createElement("textarea");
      settings.placeholder = I18N.t("flow.start.instance.name.value");
      const options = node("label", I18N.t("flow.start.plan.overrides.one.per.line"));
      options.append(settings);
      advanced.append(node("summary", I18N.t("flow.start.advanced")), options);
      const status = node("section");
      status.setAttribute("aria-live", "polite");
      let revision = 0;
      const start = button(I18N.t("flow.start.start"), () => {});
      start.className = "primary";
      const reset = button(I18N.t("flow.start.reset"), () => {
        resetReports?.();
        settings.value = libs.value = "";
        preset.value = "auto";
        for (const c of checks) c.checked = true;
        update();
      });
      body.replaceChildren(pick, inputs, label, tpOption(), advanced, status);
      const resetReports = U.reportPicker(body);
      dialog.append(reset, start);
      const steps = JSON.stringify(F.registry(lists).steps);
      async function update() {
        const turn = ++revision;
        start.disabled = true;
        status.replaceChildren(node("p", I18N.t("flow.start.checking.the.plan")));
        try {
          const files = q.files.filter((/** @type {any} */ _, /** @type {number} */ i) => checks[i].checked);
          const sets = settings.value.split(/\r?\n/).map(s => s.trim()).filter(Boolean);
          const libraries = await Promise.all(Array.from(libs.files || [], library));
          const request = { ...q, files, preset: preset.value, sets, libraries };
          if (turn !== revision || !dialog.open) return;
          const preview = await F.batch.preflight(request);
          if (turn !== revision || !dialog.open) return;
          const batch = await F.planWasm.batch(files, { ...request, steps });
          const plans = [];
          try {
            for (let i = 0; i < batch.groups(); i++) plans.push(JSON.parse(batch.group(i)));
          } finally { batch.free(); }
          if (turn !== revision || !dialog.open) return;
          status.replaceChildren();
          for (const lib of libraries) status.append(node("p", lib.name + " · " + lib.bytes + I18N.t("flow.start.bytes")));
          for (const g of preview.doc.groups) {
            const plan = plans.find(p => p.id === g.group);
            const estimate = preview.groups.find((/** @type {any} */ x) => x.group === g.group);
            status.append(node("h3", g.preset + " · " + g.reason));
            for (const f of g.files) status.append(node("div", f.file + " · " + f.role));
            if (estimate) status.append(node("p", I18N.t("flow.start.input") + estimate.input_mb + I18N.t("flow.start.mb.budget") + estimate.budget_mb + I18N.t("flow.start.mb")));
            if (plan) status.append(button(I18N.t("flow.start.save.plan"), () => save(g.group + ".json", JSON.stringify(plan.plan, null, 2))));
          }
          for (const f of preview.doc.left_out) status.append(node("p", I18N.t("flow.start.excluded") + f.file + " · " + f.reason));
          if (!plans.length) status.append(node("p", I18N.t("flow.start.no.compatible.files.selected")));
          start.disabled = !plans.length || preview.doc.groups.some((/** @type {any} */ g) => g.state === "invalid");
          start.onclick = () => { reset.remove(); start.remove(); resolve({ request, plans }); };
        } catch (error) {
          if (turn === revision) status.textContent = String(error);
        }
      }
      body.oninput = update;
      close.focus();
      update();
    });
  }
  U.configure = configure;
})();
