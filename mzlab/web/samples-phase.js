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

/** A labelled field of one row. @param {string} label @param {string} value @param {boolean} [number] */
function field(label, value, number) {
  const box = document.createElement("label"), input = document.createElement("input");
  if (number) {
    input.type = "number";
    input.min = "0";
    input.step = "any";
  }
  input.value = value;
  input.style.minHeight = "2.75rem";
  input.style.width = "100%";
  box.append(label, input);
  return { box, input };
}

/** The phase a name suggests (Rust, `name_preview`), by file, for the files that have none. @param {string[]} names */
async function suggested(names) {
  if (!names.length) return new Map();
  const answer = await fetch("api/samples/name_preview", { method: "POST", body: JSON.stringify({ names }) }).then(r => r.json()).catch(() => null);
  return new Map((answer?.previews || []).map((/** @type {any} */ p) => [p.file, p.fields.find((/** @type {any} */ x) => x.field === "phase")?.value]));
}

/** @param {any} f @param {number} index @param {string | undefined} hint the phase its name suggests */
function phaseRow(f, index, hint) {
  const had = !!f.cx?.phaseInfo, info = f.cx?.phaseInfo || {}, row = document.createElement("div");
  const name = document.createElement("strong"), select = document.createElement("select");
  name.textContent = f.file;
  select.setAttribute("aria-label", f.file);
  if (!had) select.add(new Option(t("load.phases.none"), "", true, true));
  for (const [key, label] of choices()) select.add(new Option(label, key));
  select.value = info.phase || (!had && hint) || "";
  if (had && !select.value) {
    select.add(new Option(t("load.phases.choose"), "", true, true), 0);
    select.required = true;
  }
  const ids = document.createElement("small"), status = document.createElement("small");
  ids.textContent = info.injection_id || "";
  status.id = "phase-status-" + index;
  select.setAttribute("aria-describedby", status.id);
  const update = () => {
    status.textContent = !select.value ? ""
      : info.phase_confirmed && select.value === info.phase ? t("load.phases.confirmed") : t("load.phases.pending");
  };
  select.onchange = update;
  update();
  const clock = (/** @type {string} */ label, /** @type {string} */ key) => {
    const unit = info[key + "_unit"] || "min";
    return { key, unit, ...field(`${label} (${unit})`, info[key] ?? "", true) };
  };
  const reactor = field(t("load.phases.reactor"), info.reactor_id || "");
  const clocks = [clock(t("load.phases.before"), "adsorption_time"), clock(t("load.phases.after"), "irradiation_time")];
  row.append(name, select, reactor.box, ...clocks.map(c => c.box), ids, status);
  /** the phase chosen for this file, null when none was */
  const phaseInfo = () => {
    if (!select.value) return null;
    const next = { ...info, phase: select.value, phase_confirmed: true };
    // only a typed change is written, so a saved empty clock keeps its own unit
    if (reactor.input.value.trim() !== (info.reactor_id || "")) next.reactor_id = reactor.input.value.trim() || undefined;
    for (const c of clocks) {
      if (c.input.value === String(info[c.key] ?? "")) continue;
      const filled = c.input.value !== "";
      next[c.key] = filled ? Number(c.input.value) : undefined;
      next[c.key + "_unit"] = filled ? c.unit : undefined;
    }
    return next;
  };
  return { row, file: f.file, phaseInfo };
}

/** @type {any} */ (window).reviewSamplePhases = async () => {
  const files = SAMPLES.files();
  if (!files.length || document.getElementById("sample-phase-dialog")) return;
  const dialog = document.createElement("dialog"), form = document.createElement("form");
  dialog.id = "sample-phase-dialog";
  dialog.className = "colsdlg";
  const heading = document.createElement("h2"), list = document.createElement("section");
  heading.id = "sample-phase-title";
  heading.textContent = t("load.phases.review");
  dialog.setAttribute("aria-labelledby", heading.id);
  const hints = await suggested(files.filter((/** @type {any} */ f) => !f.cx?.phaseInfo).map((/** @type {any} */ f) => f.file));
  if (document.querySelector("#sample-phase-dialog[open]")) return;      // asked twice while the names were read
  const rows = files.map((/** @type {any} */ f, /** @type {number} */ i) => phaseRow(f, i, hints.get(f.file)));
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
    (document.getElementById("sample-phases") || document.getElementById("colsbtn"))?.focus();
  };
  form.onsubmit = e => {
    e.preventDefault();
    const edits = rows.map(({ file, phaseInfo }) => ({ file, phaseInfo: phaseInfo() })).filter(e => e.phaseInfo);
    if (!edits.length || samplesEdit(edits)) dialog.close();
  };
  dialog.showModal();
};
