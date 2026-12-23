// @ts-check
// The two switches of the Align step: leave out what the blank also shows, keep what repeats in the QC files. Each one is a `--set` line of the row filter
// (`flt`, flow/auto_rows.rs): the engine applies the rule or says why a group cannot use it. After the run its view (flt.json) names the rows it kept.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** the file role a rule needs, how many files, and the value it starts with */
  const RULES = [
    { key: "flt.blank_ratio", role: "blank", need: 1, start: 3, text: "flow.rows.blank", unit: "flow.rows.blank.unit", why: "flow.rows.blank.none" },
    { key: "flt.qc_cv_max", role: "qc", need: 3, start: 30, text: "flow.rows.qc", unit: "flow.rows.qc.unit", why: "flow.rows.qc.none" },
  ];
  /** The note of the engine on a rule it left out of a group. @param {string} note */
  const skipped = note => /^the (blank|QC) rule is left out/.test(note);

  /** @param {Map<string, string>} sets @param {() => void} changed */
  function switches(sets, changed) {
    const box = node("fieldset"), said = node("div");
    box.className = "flow-rows";
    said.setAttribute("role", "status");
    box.append(node("legend", I18N.t("flow.rows.title")));
    const rows = RULES.map(rule => {
      const line = node("div"), label = node("label"), tick = document.createElement("input"), value = document.createElement("input"), unit = node("span", I18N.t(rule.unit));
      tick.type = "checkbox";
      value.type = "number";
      value.min = "0";
      value.step = "any";
      value.required = true;
      value.value = String(rule.start);
      unit.id = rule.key.replace(".", "-");
      value.setAttribute("aria-label", I18N.t(rule.text));
      value.setAttribute("aria-describedby", unit.id);
      label.append(tick, I18N.t(rule.text));
      line.append(label, value, unit);
      box.append(line);
      const edit = () => {
        value.disabled = !tick.checked;
        if (!tick.checked) sets.delete(rule.key);
        else if (value.valueAsNumber > 0) sets.set(rule.key, String(value.valueAsNumber));
        else return;                      // half written: the last value stays
        changed();
      };
      tick.onchange = value.onchange = edit;
      return { rule, line, tick, value };
    });
    box.append(said);
    box.oninput = e => e.stopPropagation();      // `edit` asks for the plan, once the value is whole
    return {
      box,
      /** The values of the plan, and which rules these files can have. @param {any} doc flowbatch/1 */
      show(doc) {
        const most = (/** @type {string} */ role) => Math.max(0, ...doc.groups.map((/** @type {any} */ g) => g.files.filter((/** @type {any} */ f) => f.role === role).length));
        for (const { rule, line, tick, value } of rows) {
          const set = sets.get(rule.key), able = most(rule.role) >= rule.need;
          tick.checked = set != null;
          tick.disabled = !able && set == null;
          value.disabled = set == null;
          if (set != null && document.activeElement !== value) value.value = set;
          line.title = tick.title = able ? "" : I18N.t(rule.why);
        }
        said.replaceChildren(...doc.groups.flatMap((/** @type {any} */ g) => (g.notes || []).filter(skipped).map((/** @type {string} */ n) => node("p", (doc.groups.length > 1 ? U.words.group(g, doc.groups) + ": " : "") + n))));
      },
    };
  }

  /** The rows the filter of a run kept, by ID; null when the run had no filter. @param {any[]} files of the group */
  function kept(files) {
    const view = files.find(f => f.name === "flt.json");
    return view ? new Set(JSON.parse(view.text).rows) : null;
  }

  /** The line that says how many rows are not in the table, with the button that shows them. @param {number} n @param {(all: boolean) => void} show */
  function hidden(n, show) {
    const line = node("p"), text = I18N.t(n === 1 ? "flow.rows.left.one" : "flow.rows.left", { n });
    let all = false;
    const press = U.button(I18N.t("flow.rows.show"), () => { all = !all; press.setAttribute("aria-pressed", String(all)); show(all); });
    press.setAttribute("aria-pressed", "false");
    line.append(text + " ", press);
    return line;
  }
  U.rows = { switches, skipped, kept, hidden };
})();
