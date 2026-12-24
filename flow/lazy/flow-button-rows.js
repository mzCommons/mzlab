// @ts-check
<<<<<<< HEAD
// The switches of a step of the plan that is there only when the user asks. Align: leave out what the blank also shows, keep what repeats in the QC files. Identify: list the formulas
// that fit each signal. Each one is a `--set` line of the step (`flt`, `frm`, flow/auto_rows.rs), so the engine applies it or says why a group cannot use it. After the run: the rows the
// filter kept (flt.json) and the formulas of a row (frm.json).
=======
// The two switches of the Align step: leave out what the blank also shows, keep what repeats in the QC files. Each one is a `--set` line of the row filter
// (`flt`, flow/auto_rows.rs): the engine applies the rule or says why a group cannot use it. After the run its view (flt.json) names the rows it kept, and
// the files of the search for products say what each row is.
>>>>>>> claude/flow-compound-page
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** The most files with this role that one group has. @param {any} doc @param {string} role */
  const most = (doc, role) => Math.max(0, ...doc.groups.map((/** @type {any} */ g) => g.files.filter((/** @type {any} */ f) => f.role === role).length));
  /** the line a switch writes, the value it starts with and the files it needs; `step`: off takes every setting of the step away */
  const ALIGN = [
    { key: "flt.blank_ratio", start: 3, text: "flow.rows.blank", unit: "flow.rows.blank.unit", why: "flow.rows.blank.none", able: (/** @type {any} */ doc) => most(doc, "blank") > 0 },
    { key: "flt.qc_cv_max", start: 30, text: "flow.rows.qc", unit: "flow.rows.qc.unit", why: "flow.rows.qc.none", able: (/** @type {any} */ doc) => most(doc, "qc") > 2 },
  ];
  const IDENTIFY = [
    { key: "frm.tol_ppm", step: "frm.", start: 5, text: "flow.formulas.list", unit: "flow.formulas.unit", why: "flow.formulas.none", able: (/** @type {any} */ doc) => doc.groups.some((/** @type {any} */ g) => g.preset === "hrms" || g.preset === "dia") },
  ];
  /** The note of the engine on a rule it left out of a group. @param {string} note */
  const skipped = note => /^the (blank|QC) rule is left out/.test(note);

  /** @param {string} title @param {any[]} rules @param {Map<string, string>} sets @param {() => void} changed */
  function switches(title, rules, sets, changed) {
    const box = node("fieldset"), said = node("div");
    box.className = "flow-rows";
    said.setAttribute("role", "status");
    box.append(node("legend", I18N.t(title)));
    const rows = rules.map(rule => {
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
        if (!tick.checked) for (const k of [...sets.keys()]) { if (rule.step ? k.startsWith(rule.step) : k === rule.key) sets.delete(k); }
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
        for (const { rule, line, tick, value } of rows) {
          const set = sets.get(rule.key), able = rule.able(doc);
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

  /** The possible formulas of each row, by ID, as formula.ms1 wrote them. @param {any[]} files of the group @returns {Map<string, any>} */
  function formulas(files) {
    const list = files.find(f => f.name === "frm.json");
    return new Map(list ? JSON.parse(list.text).features.map((/** @type {any} */ f) => [String(f.id), f]) : []);
  }
  /** The formulas in an open row: the first five, each with its mass error and its share of the list. @param {HTMLElement} cell @param {any} found */
  function fits(cell, found) {
    const all = found?.result?.candidates || [], list = node("ul");
    if (!found) return;
    cell.append(U.chem(node("strong"), I18N.t(all.length ? "flow.formulas.title" : "flow.formulas.empty", { ion: found.ion }), { ions: [found.ion] }));
    for (const c of all.slice(0, 5)) list.append(U.chem(node("li"), I18N.t("flow.formulas.one", { formula: c.neutral, ppm: (c.error_ppm > 0 ? "+" : "") + c.error_ppm.toFixed(1), share: Math.round(c.confidence * 100) }), { formulas: [c.neutral] }));
    if (all.length) cell.append(list);
    if (all.length && !found.result.observed.length) cell.append(node("p", I18N.t("flow.formulas.mass")));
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
<<<<<<< HEAD
  U.rows = {
    align: (/** @type {Map<string, string>} */ sets, /** @type {() => void} */ changed) => switches("flow.rows.title", ALIGN, sets, changed),
    identify: (/** @type {Map<string, string>} */ sets, /** @type {() => void} */ changed) => switches("flow.formulas.legend", IDENTIFY, sets, changed),
    skipped, kept, hidden, formulas, fits,
  };
=======
  /** What the search says of each row: `tp` as tp.link writes it, and `proposal` with the name, the formula, the change from the molecule and the place in the list. At unit resolution the
   * proposals are in a file of their own (tp.dig_lr) and each row takes its best one; at high resolution they are the nodes of the network (tp.network). Returns whether there is such a file.
   * @param {any} doc attrib/1 @param {any[]} files the outputs of the group */
  function proposals(doc, files) {
    const read = (/** @type {string} */ sign) => { const text = files.find(f => /\.json$/.test(f.name) && f.text.includes(sign))?.text; return text && JSON.parse(text); };
    const dig = read('"parent_ok"'), net = !dig && read('"schema":"rete/1"');
    if (net) {
      const rows = new Map(doc.rows.map((/** @type {any} */ r) => [r.id, r]));
      for (const [place, n] of net.nodes.entries()) {
        const row = rows.get(n.id), arc = net.arcs.find((/** @type {any} */ a) => a.from === net.parent && a.to === n.id);
        if (!row || !n.neutral_formula) continue;
        row.proposal = { place, name: n.tp_name, formula: n.neutral_formula, net: n.id === net.parent ? "" : n.net_change, dm: arc?.dm, change: arc?.modification || "", others: [], arc };
      }
      return true;
    }
    if (!dig) return false;
    for (const [place, d] of dig.rows.entries()) {
      const row = d.table_row == null ? null : doc.rows[d.table_row];
      if (!row || row.proposal || Math.abs(row.rt - d.ref_rt) > 0.05) continue;
      row.tp = d.label === "parent" ? "parent" : d.kind === "unexpected" ? "unexplained" : d.label === "weak" ? "weak" : "tp";
      const known = d.steps > 0 && !!d.formula;
      row.proposal = { place, name: d.tp_name || d.name, formula: d.formula, net: known ? d.net_change : "", dm: d.delta_mz, change: known ? d.modification : "", possible: d.label === "possible", others: d.alternatives || [] };
    }
    doc.proposed = true;
    doc.parentMissing = dig.parent_ok === false;
    return true;
  }
  U.rows = { switches, skipped, kept, hidden, proposals };
>>>>>>> claude/flow-compound-page
})();
