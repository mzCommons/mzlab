// @ts-check
// The Export step of the results: one list of the files to save, each with what it is for. The run has made most of them; the package and the mzTab-M are made when asked.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button, save } = U;

  /** One line of the list. @param {Node} press @param {string} [what] what the file is for */
  function line(press, what) {
    const row = node("li");
    row.append(press);
    if (what) row.append(node("small", what));
    return row;
  }
  /** The button of a file that is made now: it waits, and says why when it cannot. @param {string} title @param {string} wait @param {() => Promise<void>} make */
  function maker(title, wait, make) {
    const box = node("span"), said = node("span");
    said.setAttribute("role", "status");
    const press = button(title, async () => {
      press.disabled = true;
      said.textContent = wait;
      try { await make(); said.textContent = ""; } catch (error) {
        const full = error instanceof Error && (error.name === "QuotaExceededError" || /no space left/i.test(error.message));
        said.textContent = full ? I18N.t("flow.export.no.space") : U.reason(error);
      }
      press.disabled = false;
    });
    box.append(press, said);
    return { box, press };
  }

  /** The name a group is saved under. A live group keeps its whole name behind «flow-», whatever it starts with. A result opened from a file has the name of that file,
   * which already holds its prefixes: they are not added twice. @param {string} group @param {boolean} [reopened] the group came from a saved package */
  const named = (group, reopened = false) => (reopened ? (/^(partial-)?flow-/.test(group) ? group.replace(/^partial-/, "") : "flow-" + group) : "flow-" + group);

  // Step ids may contain dots. Only the last suffix denotes a file type or port.
  const stemOf = (/** @type {string} */ name) => name.replace(/\.[^.]+$/, "");

  /** The files of one group.
   * @param {any} F @param {any} g @param {any} group @param {any[]} steps of the plan @param {string} prefix @param {() => Promise<Uint8Array>} packed the group as one file */
  function files(F, g, group, steps, prefix, packed) {
    const list = node("ul"), all = group?.files || [], record = group?.record;
    list.className = "flow-saves";
    if (record) {
      const { box, press } = maker(I18N.t("flow.package.save"), I18N.t("flow.package.saving"), async () => save(prefix + named(g.group, !!group?.bytes) + ".flowpkg", await packed()));
      press.className = "primary";
      list.append(line(box, I18N.t("flow.export.package")));
    } else list.append(line(node("span", I18N.t("flow.package.no.record"))));
    const names = (/** @type {any} */ f) => Number(steps.some(p => p.id === stemOf(f.name) && p.step.startsWith("export.annotations@")));
    // the CSV of the table on the page is the last one: with the products of a molecule the plain table is a file of a step
    const csvs = steps.filter(p => p.step.startsWith("export.table_csv@")).map(p => p.id + ".csv").filter(n => all.some((/** @type {any} */ f) => f.name === n)), plain = csvs.slice(0, -1);
    // the table of a step that another step of the plan reads is a work file: it waits with the files of the steps
    const fed = new Set(steps.flatMap(p => Object.values(p.in || {}).map(v => stemOf(String(v).replace(/^\?/, ""))))), work = (/** @type {string} */ name) => { const stem = stemOf(name), step = steps.find(p => p.id === stem)?.step; return !!step && !step.startsWith("export.") && fed.has(stem); };
    const tables = all.filter((/** @type {any} */ f) => /\.(csv|mzTab)$/i.test(f.name) && !plain.includes(f.name) && !work(f.name)).sort((/** @type {any} */ a, /** @type {any} */ b) => names(a) - names(b)), rest = all.filter((/** @type {any} */ f) => !tables.includes(f));
    // saved under the name of the group, like the result: «csv.csv» among the downloads says nothing
    for (const f of tables) list.append(tableLine(F, f, steps, prefix + named(g.group, !!group?.bytes) + (f.name === csvs.at(-1) ? "" : "-" + stemOf(f.name))));
    if (!rest.length) return [list];
    const more = node("details");
    more.append(node("summary", I18N.t("flow.outputs.steps", { n: rest.length })), ...rest.map((/** @type {any} */ f) => button(I18N.t("flow.start.save") + f.name, () => save(prefix + named(g.group, !!group?.bytes) + "-" + f.name, f.text))));
    return [list, more];
  }
  /** A table of the run: the main one by its kind, another one by the step that wrote it. @param {any} F @param {any} f @param {any[]} steps @param {string} as the name it is saved under */
  function tableLine(F, f, steps, as) {
    const stem = stemOf(f.name), end = f.name.slice(stem.length + 1), step = steps.find(s => s.id === stem)?.step.split("@")[0], name = end.toLowerCase() === "csv" ? "CSV" : "mzTab";
    const press = (/** @type {string} */ title) => button(title, () => save(as + "." + end, f.text));
    const classes = /\.classes\.(samples|features)\.csv$/.exec(f.name)?.[1];
    if (!step && classes) {
      const per = classes === "samples", to = as.replace(/-[^-]*\.classes\.(samples|features)$/, "") + "-classes-" + (per ? "files" : "features") + ".csv";
      return line(button(I18N.t(per ? "flow.export.classes.files" : "flow.export.classes.features"), () => save(to, f.text)), I18N.t(per ? "flow.export.classes.files.why" : "flow.export.classes.features.why"));
    }
    if (step === "export.annotations") return line(press(I18N.t("flow.export.names")), I18N.t("flow.export.names.why"));
    if (step === "tp.chains") return line(press(I18N.t("flow.export.chains")), I18N.t("flow.export.chains.why"));
    if (step === "tp.scheme") return line(press(I18N.t("flow.export.scheme")), I18N.t("flow.export.scheme.why"));
    if (step === "table.conditions") return line(press(I18N.t("flow.export.conditions")), I18N.t("flow.export.conditions.why"));
    if (!step || step.startsWith("export.")) return line(press(I18N.t("flow.outputs.table", { name })), name === "CSV" ? I18N.t("flow.export.table.why") : I18N.t("flow.export.mztab.why"));
    return line(press(I18N.t("flow.outputs.step", { step: F.nameOf(step)[0], name })));
  }
  /** The line of the mzTab-M of a group, which is written from its table. @param {any} F @param {any} o what `U.programs.mztab` takes */
  function mztab(F, o) {
    const row = node("li");
    U.programs.mztab(row, F, o);
    row.append(node("small", I18N.t("flow.export.mztab.why")));
    return row;
  }
  U.saves = { line, files, mztab, named };
})();
