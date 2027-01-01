// @ts-strict
// The table of the «Sample metadata» section («Statistica» panel): one row per file, with the TSV export and import and the role words of the lab
// (docs/agenti/role-words.md). Read the first time the section is shown (samples-table.js); it adds `mount` and `paint` to SAMPLES.
// the fold of the role words of the lab: samples-words.js (lazy, `SWORDS`) fills it when it opens and handles its fields; the open state survives the repaints
let samplesWordsOpen = false;
function samplesWords() {
  return `<details class="cmp-words" id="cmp-words"${samplesWordsOpen ? " open" : ""}><summary>${I18N.t("meta.words.title")}</summary><div id="cmp-w-body">${samplesWordsOpen && window.SWORDS ? SWORDS.html() : ""}</div></details>`;
}
document.addEventListener("toggle", e => {
  const d = /** @type {HTMLDetailsElement} */ (e.target); if (d.id !== "cmp-words") return;
  samplesWordsOpen = d.open;
  if (d.open) (window.SWORDS ? Promise.resolve() : loadScript("m:samples-words.js")).then(() => { const b = d.querySelector("#cmp-w-body"); if (b && !b.firstChild) b.innerHTML = SWORDS.html(); });
}, true);
const { files, kindOf, shownRep, gradientLegend } = SAMPLES;
const t = (k, p) => I18N.t(k, p);
const eh = s => EH(s == null ? "" : s);
const T_UNITS = ["min", "h", "d"];
// a unit the program does not know (a saved table) is shown as it is, never as the first of the menu
const unitsOf = u => (u && !CONC_UNITS.includes(u) ? [u, ...CONC_UNITS] : CONC_UNITS);
// only a dark takes a signed time
const isDark = name => files().some(f => f.file === name && kindOf(f) === "dark");

// ---------------------------------------------------------------- the section
function paint(box) {
  const fs = files(), u = tunitGet();
  const none = `<p class="sm">${t("meta.none")}</p>`;
  if (!fs.length) { box.innerHTML = none; return; }
  const body = fs.map((f, k) => {
    const r = RUOLI.shown(f), id = `data-f="${eh(f.file)}"`, lab = t("meta.of", { f: f.label || f.file });
    const none = key => (f.cx?.missing?.[key] ? ` placeholder="${eh(f.cx.missing[key])}"` : ""), origin = Object.entries(f.cx?.provenance || {}).map(([key, from]) => `${key}: ${from}`).join("\n");
    return `<tr><td${origin ? ` title="${eh(origin)}"` : ""}><span class="qq-n">${k + 1}</span> ${eh(f.label || f.file)}${f.ugrp ? ` <span class="ftag">${eh(f.ugrp)}</span>` : ""}</td>
<td><select ${id} data-m="type" aria-label="${eh(lab)} · ${eh(t("qaqc.col.type"))}">${RUOLI.MENU.map(x => `<option value="${x}"${x === r ? " selected" : ""}>${eh(RUOLI.label(x))}</option>`).join("")}</select></td>
<td class="num"><input ${id} data-m="time" inputmode="decimal" size="5"${none("time")} value="${eh(timeShown(f.time, u) ?? "")}" aria-label="${eh(lab)} · ${eh(t("meta.time"))}"></td>
<td class="num"><input ${id} data-m="conc" inputmode="decimal" size="6"${none("concentration")} value="${eh(f.conc ?? "")}" aria-label="${eh(lab)} · ${eh(t("meta.conc"))}"><select ${id} data-m="cunit" aria-label="${eh(lab)} · ${eh(t("meta.cunit"))}">${unitsOf(f.cunit).map(x => `<option${x === (f.cunit || "mg/L") ? " selected" : ""}>${eh(x)}</option>`).join("")}</select></td>
<td><input ${id} data-m="rep" size="8" value="${eh(f.rep || "")}" placeholder="${eh(shownRep(f))}" aria-label="${eh(lab)} · ${eh(t("meta.rep"))}"></td></tr>`;
  }).join("");
  const html = `<p class="sm">${t("meta.intro")}</p>
<div class="qq-scroll"><table class="qq-tab" id="cmp-tab"><thead><tr><th scope="col">${t("qaqc.col.file")}</th><th scope="col">${t("qaqc.col.type")}</th>
<th scope="col">${t("meta.time")} <select id="cmp-tu" aria-label="${eh(t("load.table.tunit.title"))}">${T_UNITS.map(x => `<option value="${x}"${x === u ? " selected" : ""}>${eh(tunitLabel(x))}</option>`).join("")}</select></th>
<th scope="col">${t("meta.conc")}</th><th scope="col">${t("meta.rep")}</th></tr></thead><tbody>${body}</tbody></table></div>
<div class="qq-form"><button type="button" id="cmp-exp">${t("meta.export")}</button><button type="button" id="cmp-template">${t("meta.template")}</button><button type="button" id="cmp-copy">${t("meta.copy")}</button><label class="cmp-imp"><span>${t("meta.import")}</span><input type="file" id="cmp-imp" accept=".tsv,.csv,.txt"></label></div>
<div id="cmp-msg" class="sm" role="status"></div>${gradientLegend(fs)}${samplesWords()}`;
  box.innerHTML = html;
}
function msg(box, text, bad) { const m = box.querySelector("#cmp-msg"); if (m) { m.textContent = text; m.classList.toggle("bad", !!bad); } }
let live = null;
document.addEventListener("filelist", () => { if (live && live.isConnected && !live.contains(document.activeElement)) paint(live); });
/** why the engine refused a table: nothing of it was written */
function refusal(e) {
  const p = e.params || {};
  if (e.error_key === "error.badCsv") return p.column ? t("meta.import.bad", { row: p.row, column: p.column }) : t("meta.import.width", { row: p.row });
  return I18N.t(e.error_key || e.key || "workflow.err.invalidFormat", p);
}
const listed = (tag, texts, values) => {
  const list = document.createElement(tag), shown = texts.slice(0, 200);
  if (shown.length > 8) list.tabIndex = 0;      // a list that scrolls is reached by the keyboard
  shown.forEach((text, i) => {
    const item = document.createElement("li");
    if (values) item.value = values[i];
    item.textContent = text;
    list.append(item);
  });
  if (texts.length > shown.length) { const more = document.createElement("li"); more.textContent = t("meta.preview.more", { n: texts.length - shown.length }); list.append(more); }
  return list;
};
const WHY = { "no file": "meta.unmatched", ambiguous: "meta.preview.ambiguous", "identity conflict": "meta.preview.conflict" };
/** what a table would do, for reading before it is applied: columns, changes and every row that is left out with its remedy */
function findings(r, plan) {
  const out = [], add = (tag, value) => { const node = document.createElement(tag); node.textContent = value; out.push(node); return node; };
  add("p", t("meta.preview.sum", { m: r.matched, n: r.rows, c: plan.entries.length }));
  add("p", t("meta.preview.cols", { list: r.columns.map(c => c.usage === "ignored" ? t("meta.preview.ignored", { name: c.header }) : c.target === c.header ? c.header : `${c.header} → ${c.target}`).join(", ") }));
  const changed = r.choices.filter(c => c.what !== "ignored_column" && !c.what.startsWith("match:") && c.what !== "duplicate_first" && c.what !== "bare_concentration" && c.what !== "time_confirmed");
  if (changed.length) out.push(listed("ul", changed.map(c => `${c.file}: ${c.what.replace("extra:", "")} ${c.from ? `${c.from} → ` : ""}${c.to || "—"}`)));
  if (r.unmatched_rows.length) {
    out.push(listed("ol", r.unmatched_rows.map(u => `${u.file || "—"} → ${t(WHY[u.why] || "meta.unmatched")}`), r.unmatched_rows.map(u => +u.row - 1)));      // data records exclude the header
    add("p", t("meta.matchHelp"));
  }
  const problems = [...r.duplicates.map(d => t(d.conflict === "true" ? "meta.preview.dup.differ" : "meta.preview.dup", { file: d.file, rows: d.rows.join(", "), kept: d.kept })),
    ...r.unknown_roles.map(u => t("meta.preview.role", { row: u.row, value: u.value }))];
  if (problems.length) out.push(listed("ul", problems));
  return out;
}
/** A concentration in a unit the page does not convert is left as it was and named. */
function knownUnits(plan, open) {
  const skip = [];
  for (const e of plan.entries) {
    if (e.conc == null || !e.cunit || concFactor(e.cunit) != null || molarFactor(e.cunit) != null) continue;
    const f = open.find(x => x.file === e.file);
    if (f && f.cunit === e.cunit) continue;
    skip.push(`${e.file}: ${e.conc} ${e.cunit}`);
    delete e.conc; delete e.cunit;
    if (e.cx?.provenance) delete e.cx.provenance.concentration;
  }
  return skip;
}
// Previewing and cancelling must not add an undo entry.
async function reviewImport(say, alive, text, name) {
  await loadScript("samples-io.js");
  const open = files(), names = open.map(f => f.file);
  const read = add => SAMPLE_IO.plan(text, name, add, open);
  let plan = await read(true);
  const r = plan.report;
  if (!r.rows) { say(t("meta.imported.none"), true); return null; }
  let skipped = knownUnits(plan, open);
  const dialog = document.createElement("dialog");
  dialog.id = "cmp-preview";
  dialog.setAttribute("aria-labelledby", "cmp-preview-title");
  const add = (tag, value) => {
    const node = document.createElement(tag);
    node.textContent = value;
    dialog.append(node);
    return node;
  };
  add("h2", t("meta.preview")).id = "cmp-preview-title";
  dialog.append(...findings(r, plan));
  if (skipped.length) add("p", t("meta.imported.skip", { list: skipped.join(", ") }));
  let extra = null;
  if (plan.added.length) {
    const label = add("label", "");
    extra = document.createElement("input");
    extra.type = "checkbox"; extra.checked = true;
    label.append(extra, " " + t("meta.preview.add", { list: plan.added.join(", ") }));
  }
  const row = add("div", ""), button = key => row.appendChild(Object.assign(document.createElement("button"), { textContent: t(key) }));
  row.className = "row";
  const cancel = button("meta.cancel");
  cancel.type = "button";
  cancel.autofocus = true;
  cancel.onclick = () => dialog.close();
  dialog.addEventListener("keydown", event => {
    if (event.key !== "Escape" || event.isComposing) return;
    event.preventDefault();
    event.stopPropagation();
    dialog.close();
  });
  const confirm = button("meta.confirm");
  confirm.type = "button";
  confirm.disabled = !plan.entries.length && !plan.added.length;
  confirm.onclick = () => dialog.close("apply");
  document.body.append(dialog);
  const closed = new Promise(resolve => dialog.addEventListener("close", resolve, { once: true }));
  dialog.showModal();
  await closed;
  dialog.remove();
  if (dialog.returnValue !== "apply") return null;
  const current = files();
  if (!alive() || current.length !== open.length || current.some((f, i) => f !== open[i] || f.file !== names[i])) {
    say(t("meta.stale"), true);
    return null;
  }
  if (extra && !extra.checked) { plan = await read(false); skipped = knownUnits(plan, open); }
  return { plan, skipped };
}
/** The import of a chosen CSV or TSV file, from the section or from the loading table: preview, one undo step, then what happened.
 *  `say(text, bad)` shows it; `alive` says the place that asked is still there; `done` repaints it. */
function importFile(file, say, alive, done) {
  const fail = e => say(refusal(e), true);
  FILESICURI.readText(file).then(async tx => {
    if (!alive()) return;
    const got = await reviewImport(say, alive, tx, file.name);
    if (!got) return;
    const { plan, skipped } = got, r = plan.report;
    COMMANDS.run("samples.meta", COMMANDS.GLOBAL, () => SAMPLE_IO.apply(plan));
    done();
    const unknown = r.unmatched_rows.map(u => u.file).filter(Boolean);
    const more = [unknown.length && t("meta.unknown", { list: unknown.join(", ") }), skipped.length && t("meta.imported.skip", { list: skipped.join(", ") }), plan.bare.length && t("meta.imported.bare", { unit: plan.bare.join(", ") })];
    say(plan.entries.length || plan.added.length ? [t("meta.imported", { n: plan.entries.length }), ...more].filter(Boolean).join(" ") : t("meta.imported.none"), !plan.entries.length || skipped.length > 0);
  }, fail).catch(fail);
}
// Validate the stored value: finite hours or days can overflow in minutes.
// An empty field clears the value (null); an invalid edit leaves it alone.
function readNumber(box, el) {
  const time = el.dataset.m === "time";
  const value = parseDecimal(el.value, time && isDark(el.dataset.f));
  const stored = time ? timeStored(value, tunitGet()) : value;
  if (stored == null || Number.isFinite(stored)) return stored;
  paint(box);
  msg(box, t("meta.err.num"), true);
  return undefined;
}
function mount(box) {
  paint(live = box);
  box.onchange = e => {
    const el = e.target, f = el.dataset && el.dataset.f;
    if (el.id === "cmp-tu") { tunitSet(el.value); paint(box); if (typeof renderFileList === "function") renderFileList(); return; }
    if (el.id === "cmp-imp") {
      const file = el.files && el.files[0]; if (!file) return;
      el.value = "";
      importFile(file, (text, bad) => msg(box, text, bad), () => el.isConnected, () => paint(box));
      return;
    }
    if (!f) return;
    const m = el.dataset.m, ent = { file: f };
    if (m === "type") {
      ent.role = el.value;
      if (el.value === "sample" && files().some(x => x.file === f && x.time === 0)) ent.time = null;      // no longer the time zero
    }
    else if (m === "rep") ent.rep = el.value.trim();
    else if (m === "cunit") ent.cunit = el.value;
    else {
      const v = readNumber(box, el);
      if (v === undefined) return;
      if (m === "time") ent.time = v; else { ent.conc = v; if (v != null) ent.cunit = (box.querySelector(`select[data-f="${CSS.escape(f)}"][data-m=cunit]`) || {}).value || "mg/L"; }
    }
    samplesEdit([ent]); paint(box);
  };
  box.onkeydown = e => {
    const el = e.target;
    // A changed input fires change during Tab. The repaint replaces even the
    // destination, so commit first and continue in the freshly drawn row.
    if (e.key === "Tab" && !e.ctrlKey && !e.altKey && !e.metaKey && el.matches("#cmp-tab input[data-m]") && el.value !== el.defaultValue) {
      e.preventDefault();
      const { f, m } = el.dataset;
      el.blur();
      const controls = [...box.querySelectorAll("#cmp-tab :is(input, select):enabled, #cmp-exp")];
      const i = controls.findIndex(c => c.dataset.f === f && c.dataset.m === m);
      if (i >= 0) controls[i + (e.shiftKey ? -1 : 1)]?.focus();
      return;
    }
    if (e.key !== "Enter" || !el.dataset || el.dataset.m !== "time" || el.disabled) return;
    const v = readNumber(box, el);
    if (v != null) {
      samplesEdit([{ file: el.dataset.f, time: v, tconf: true }]);
      paint(box);
      box.querySelector(`#cmp-tab [data-f="${CSS.escape(el.dataset.f)}"][data-m=time]`)?.focus();
    }
  };
  box.onclick = async e => {
    const id = e.target.id, template = id === "cmp-template";
    if (!template && id !== "cmp-exp" && id !== "cmp-copy") return;
    try {
      await loadScript("samples-io.js");
      const text = await (template ? SAMPLE_IO.template(files()) : SAMPLE_IO.text(files()));
      if (id !== "cmp-copy") return dl(template ? "sample-template.tsv" : "metadata.tsv", text, "text/tab-separated-values", { table: "metadata" });
      await clipboardCopy({ "text/plain": PROV.tsv(text, { table: "metadata" }) }).then(() => msg(box, t("meta.copied")), () => msg(box, t("meta.copy.fail"), true));
    } catch (x) { msg(box, refusal(x), true); }
  };
}

Object.assign(SAMPLES, { mount, paint, importFile });
export { mount, paint, importFile };
