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
const { files, apply, kindOf, shownRep, importTsv, gradientLegend, toTsv, rows } = SAMPLES;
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
    return `<tr><td><span class="qq-n">${k + 1}</span> ${eh(f.label || f.file)}${f.ugrp ? ` <span class="ftag">${eh(f.ugrp)}</span>` : ""}</td>
<td><select ${id} data-m="type" aria-label="${eh(lab)} · ${eh(t("qaqc.col.type"))}">${RUOLI.MENU.map(x => `<option value="${x}"${x === r ? " selected" : ""}>${eh(RUOLI.label(x))}</option>`).join("")}</select></td>
<td class="num"><input ${id} data-m="time" inputmode="decimal" size="5" value="${eh(timeShown(f.time, u) ?? "")}" aria-label="${eh(lab)} · ${eh(t("meta.time"))}"></td>
<td class="num"><input ${id} data-m="conc" inputmode="decimal" size="6" value="${eh(f.conc ?? "")}" aria-label="${eh(lab)} · ${eh(t("meta.conc"))}"><select ${id} data-m="cunit" aria-label="${eh(lab)} · ${eh(t("meta.cunit"))}">${unitsOf(f.cunit).map(x => `<option${x === (f.cunit || "mg/L") ? " selected" : ""}>${eh(x)}</option>`).join("")}</select></td>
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
function tsvText() { const x = toTsv(rows(), tunitGet()); return window.COLS ? COLS.tsv(x) : x; }
let live = null;
document.addEventListener("filelist", () => { if (live && live.isConnected && !live.contains(document.activeElement)) paint(live); });
// Previewing and cancelling must not add an undo entry.
async function reviewImport(say, alive, text) {
  const r = SAMPLES.parseTsv(text);
  const open = files(), names = open.map(f => f.file);
  const { matches, ambiguous } = matchTableFiles(names, r.rows.map(row => row.filename));
  if (r.headerError) return say(t("meta.import.header", { columns: r.headerError }), true);
  if (r.widthError) return say(t("meta.import.width", { row: r.widthError }), true);
  if (ambiguous.length) return say(t("err.file.ambiguousTable", { list: ambiguous.join(", ") }), true);
  if (!r.rows.length) return say(t("meta.imported.none"), true);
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
  add("p", r.cols.filter(c => SAMPLES.COLS.includes(c)).join(", "));
  const ignored = r.cols.filter(c => !SAMPLES.COLS.includes(c));
  if (ignored.length) add("p", t("meta.ignored") + " " + ignored.join(", "));
  if (r.warnings.length) add("p", t("meta.imported.skip", { list: r.warnings.join(", ") }));
  if (matches.some(i => i < 0)) add("p", t("meta.matchHelp"));
  const list = add("ol", "");
  r.rows.forEach((row, i) => {
    const item = document.createElement("li");
    item.value = row.line - 1; // Data records exclude the header and can have gaps.
    item.textContent = row.filename + " → " + (names[matches[i]] ?? t("meta.unmatched"));
    list.append(item);
  });
  const cancel = add("button", t("meta.cancel"));
  cancel.autofocus = true;
  cancel.onclick = () => dialog.close();
  dialog.addEventListener("keydown", event => {
    if (event.key !== "Escape" || event.isComposing) return;
    event.preventDefault();
    event.stopPropagation();
    dialog.close();
  });
  const confirm = add("button", t("meta.confirm"));
  confirm.disabled = !matches.some(i => i >= 0);
  confirm.onclick = () => dialog.close("apply");
  document.body.append(dialog);
  const closed = new Promise(resolve => dialog.addEventListener("close", resolve, { once: true }));
  dialog.showModal();
  await closed;
  dialog.remove();
  if (dialog.returnValue !== "apply") return false;
  const current = files();
  if (!alive() || current.length !== open.length || current.some((f, i) => f !== open[i] || f.file !== names[i]))
    return say(t("meta.stale"), true);
  return true;
}
/** The import of a chosen CSV or TSV file, from the section or from the loading table: preview, one undo step, then what happened.
 *  `say(text, bad)` shows it; `alive` says the place that asked is still there; `done` repaints it. */
function importFile(file, say, alive, done) {
  FILESICURI.readText(file).then(async tx => {
    if (!alive() || !await reviewImport(say, alive, tx)) return;
    const r = COMMANDS.run("samples.meta", COMMANDS.GLOBAL, () => importTsv(tx));
    done();
    const more = [r.unknown.length && t("meta.unknown", { list: r.unknown.join(", ") }), r.warnings.length && t("meta.imported.skip", { list: r.warnings.join(", ") }), r.bare.length && t("meta.imported.bare", { unit: r.bare.join(", ") })];
    say(r.changed ? [t("meta.imported", { n: r.changed }), ...more].filter(Boolean).join(" ") : t("meta.imported.none"), !r.changed || r.warnings.length > 0);
  }, x => say(I18N.t(x.key || "workflow.err.invalidFormat", x.params), true));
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
      const v = parseDecimal(el.value, m === "time" && isDark(f));
      if (Number.isNaN(v)) { paint(box); msg(box, t("meta.err.num"), true); return; }
      if (m === "time") ent.time = timeStored(v, tunitGet()); else { ent.conc = v; if (v != null) ent.cunit = (box.querySelector(`select[data-f="${CSS.escape(f)}"][data-m=cunit]`) || {}).value || "mg/L"; }
    }
    samplesEdit([ent]); paint(box);
  };
  box.onkeydown = e => {
    const el = e.target;
    if (e.key !== "Enter" || !el.dataset || el.dataset.m !== "time" || el.disabled) return;
    const v = parseDecimal(el.value, isDark(el.dataset.f));
    if (v != null && !Number.isNaN(v)) { samplesEdit([{ file: el.dataset.f, time: timeStored(v, tunitGet()), tconf: true }]); paint(box); }
  };
  box.onclick = e => {
    const template = e.target.id === "cmp-template";
    if (template || e.target.id === "cmp-exp") {
      const text = template ? toTsv(rows(), tunitGet()) : tsvText();
      dl(template ? "sample-template.tsv" : "metadata.tsv", text, "text/tab-separated-values", { table: "metadata" });
    } else if (e.target.id === "cmp-copy") {
      clipboardCopy({ "text/plain": PROV.tsv(tsvText(), { table: "metadata" }) }).then(() => msg(box, t("meta.copied")), () => msg(box, t("meta.copy.fail"), true));
    }
  };
}

Object.assign(SAMPLES, { mount, paint, importFile });
export { mount, paint, importFile };
