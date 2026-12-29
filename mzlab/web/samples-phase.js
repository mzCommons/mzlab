// @ts-check
// Review explicit phases only. Never turn a file name or a signed time into a confirmed phase.
const t = (/** @type {string} */ key) => I18N.t(key);
function choices() {
  return [
    ["initial", t("load.phases.initial")], ["adsorption", t("load.phases.adsorption")],
    ["adsorbed", t("load.phases.adsorbed")], ["light", t("load.phases.light")],
    ["parallel_dark", t("load.phases.dark")], ["blank", t("load.phases.blank")],
  ];
}

/** @param {any} f @param {number} index */
function phaseRow(f, index) {
  const info = f.cx.phaseInfo, row = document.createElement("div");
  const name = document.createElement("strong"), select = document.createElement("select");
  name.textContent = f.file;
  select.setAttribute("aria-label", f.file);
  for (const [key, label] of choices()) select.add(new Option(label, key));
  select.value = info.phase;
  if (!select.value) {
    select.add(new Option(t("load.phases.choose"), "", true, true), 0);
    select.required = true;
  }
  const details = document.createElement("small");
  const clocks = [[t("load.phases.before"), info.adsorption_time, info.adsorption_time_unit],
    [t("load.phases.after"), info.irradiation_time, info.irradiation_time_unit]];
  details.textContent = [info.reactor_id, info.injection_id, ...clocks.filter(([, n]) => n != null).map(([label, n, unit]) =>
    [label, n, unit].filter(x => x != null).join(" "))].filter(Boolean).join(" · ");
  const status = document.createElement("small");
  details.id = "phase-detail-" + index;
  status.id = "phase-status-" + index;
  select.setAttribute("aria-describedby", details.id + " " + status.id);
  const update = () => {
    status.textContent = info.phase_confirmed && select.value === info.phase ? t("load.phases.confirmed") : t("load.phases.pending");
  };
  select.onchange = update;
  update();
  row.append(name, select, details, status);
  return { row, file: f.file, phaseInfo: () => ({ ...info, phase: select.value, phase_confirmed: true }) };
}

/** @type {any} */ (window).reviewSamplePhases = () => {
  const files = SAMPLES.files().filter((/** @type {any} */ f) => f.cx?.phaseInfo);
  if (!files.length || document.getElementById("sample-phase-dialog")) return;
  const dialog = document.createElement("dialog"), form = document.createElement("form");
  dialog.id = "sample-phase-dialog";
  dialog.className = "colsdlg";
  const heading = document.createElement("h2"), list = document.createElement("section");
  heading.id = "sample-phase-title";
  heading.textContent = t("load.phases.review");
  dialog.setAttribute("aria-labelledby", heading.id);
  const rows = files.map(phaseRow);
  for (const item of rows) list.append(item.row);
  const footer = document.createElement("footer"), cancel = document.createElement("button"), save = document.createElement("button");
  cancel.type = "button";
  cancel.className = "sec";
  cancel.textContent = t("meta.cancel");
  cancel.onclick = () => dialog.close();
  save.type = "submit";
  save.textContent = t("load.phases.confirm");
  footer.append(cancel, save);
  form.append(heading, list, footer);
  dialog.append(form);
  document.body.append(dialog);
  dialog.onclose = () => {
    dialog.remove();
    document.getElementById("sample-phases")?.focus();
  };
  form.onsubmit = e => {
    e.preventDefault();
    const edits = rows.map(({ file, phaseInfo }) => ({ file, phaseInfo: phaseInfo() }));
    if (samplesEdit(edits)) dialog.close();
  };
  dialog.showModal();
};
