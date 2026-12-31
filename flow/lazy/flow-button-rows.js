// @ts-check
// The switches of a step of the plan that is there only when the user asks. Align: leave out what the blank also shows, keep what repeats in the QC files. Identify: the formulas that fit
// each signal, the known contaminants, the isotopes of chlorine and bromine with the series, the trend and the values to check. Each one is a `--set` line of the step (`flt`, `frm`, `bkg`, `hal`, `trd`, `pls`, flow/auto_rows.rs), so the engine applies it or says why a group cannot use it. After the run: the rows the
// filter kept (flt.json), the formulas of a row (frm.json), and what the search for products says of it.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** The most files with this role that one group has. @param {any} doc @param {string} role */
  const most = (doc, role) => Math.max(0, ...doc.groups.map((/** @type {any} */ g) => g.files.filter((/** @type {any} */ f) => f.role === role).length));
  /** A group of accurate-mass files. @param {any} g */
  const accurate = g => g.preset === "hrms" || g.preset === "dia";
  /** the line a switch writes, the value it starts with and the files it needs; `step`: off takes every setting of the step away */
  /** Under the line of the formulas: whether the element classes count the first formula of a signal that has several (`cls.count_first`; off: counted apart).
   * @param {Map<string, string>} sets @param {() => void} changed */
  function firstFormula(sets, changed) {
    const key = "cls.count_first", box = node("label"), tick = document.createElement("input");
    tick.type = "checkbox";
    box.className = "flow-unit";
    box.append(tick, I18N.t("flow.classes.count.first"));
    tick.onchange = () => { if (tick.checked) sets.set(key, "true"); else sets.delete(key); changed(); };
    return {
      box, write: () => {}, off: () => sets.delete(key),
      /** @param {any} _ flowbatch/1 @param {boolean} on the step is in the plan */
      show(_, on) { box.hidden = !on; tick.checked = sets.get(key) === "true"; },
    };
  }
  /** The unit of the homologous series, under the line of chlorine and bromine: a second setting of the step, `hal.series`, written only when it is not CH2 and CF2. The engine says whether a text is a unit.
   * @param {Map<string, string>} sets @param {() => void} changed */
  function series(sets, changed) {
    const key = "hal.series", start = "both", box = node("div"), name = node("label", I18N.t("flow.traits.series")), said = node("small");
    const write = () => { if (field.get() === start) sets.delete(key); else if (field.get()) sets.set(key, field.get()); };
    const field = /** @type {any} */ (window).KMDCALC.field(start, [[start, I18N.t("flow.traits.series.both")], ["all", I18N.t("kmd.unit.all")]], { unit: I18N.t("flow.traits.series"), formula: I18N.t("kmd.unit.formula"), other: I18N.t("kmd.unit.other") }, () => { write(); changed(); });
    box.className = "flow-unit";
    said.id = "hal-series-said"; said.className = "flow-problem";
    said.setAttribute("role", "alert");
    field.select.id = name.htmlFor = "hal-series";
    field.select.removeAttribute("aria-label");
    field.input.setAttribute("aria-describedby", said.id);
    box.append(name, field.box, said);
    return {
      box, write,
      /** @param {any} doc flowbatch/1 @param {boolean} on the step is in the plan */
      show(doc, on) {
        box.hidden = !on;
        if (on && !field.box.contains(document.activeElement)) field.set(sets.get(key) || start);
        const bad = on && doc.groups.some((/** @type {any} */ g) => g.problem?.error_key === "err.flow.param.unit"), text = bad ? I18N.t("err.flow.param.unit", { unit: sets.get(key) || "" }) : "";
        if (said.textContent !== text) said.textContent = text;
        if (bad) field.input.setAttribute("aria-invalid", "true"); else field.input.removeAttribute("aria-invalid");
      },
    };
  }
  const ALIGN = [
    { key: "flt.blank_ratio", start: 3, text: "flow.rows.blank", unit: "flow.rows.blank.unit", why: "flow.rows.blank.none", able: (/** @type {any} */ doc) => most(doc, "blank") > 0 },
    { key: "flt.qc_cv_max", start: 30, text: "flow.rows.qc", unit: "flow.rows.qc.unit", why: "flow.rows.qc.none", able: (/** @type {any} */ doc) => most(doc, "qc") > 2 },
  ];
  const IDENTIFY = [...[["frm.tol_ppm", "flow.formulas.list"], ["bkg.ppm", "flow.traits.background"], ["hal.ppm", "flow.traits.halogen"]].map(([key, text]) =>
    ({ key, step: key.slice(0, 4), start: 5, text, unit: "flow.formulas.unit", why: "flow.formulas.none", able: (/** @type {any} */ doc) => doc.groups.some(accurate), ...(key === "hal.ppm" ? { more: series } : key === "frm.tol_ppm" ? { more: firstFormula } : {}) })),
    { key: "trd.min_fold", step: "trd.", start: 2, text: "flow.course.trend", unit: "flow.course.trend.unit", why: "flow.course.trend.none", able: (/** @type {any} */ _, /** @type {any[]} */ plans) => plans.some(timed) },
    { key: "pls.width_max", step: "pls.", start: 30, text: "flow.course.odd", unit: "flow.course.odd.unit", why: "flow.start.choose.a.file", able: (/** @type {any} */ doc) => doc.groups.length > 0 }];
  /** A group with samples at two times or more. @param {any} p */
  const timed = p => new Set(U.times(p.samples).of.values()).size > 1;
  /** The note of the engine on a rule it left out of a group. @param {string} note */
  const skipped = note => /^the (blank rule|QC rule|trend) is left out/.test(note);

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
      const more = rule.more && rule.more(sets, changed);
      if (more) box.append(more.box);
      const edit = () => {
        value.disabled = !tick.checked;
        if (!tick.checked) { for (const k of [...sets.keys()]) if (rule.step ? k.startsWith(rule.step) : k === rule.key) sets.delete(k); more?.off?.(); }
        else if (value.valueAsNumber > 0) sets.set(rule.key, String(value.valueAsNumber));
        else return;                      // half written: the last value stays
        if (more && tick.checked) more.write();
        changed();
      };
      tick.onchange = value.onchange = edit;
      return { rule, line, tick, value, more };
    });
    // one press for them all; pressed again, none
    const all = U.button(I18N.t("flow.rows.all"), () => {
      const on = rows.some(r => !r.tick.disabled && !r.tick.checked);
      for (const { rule, tick, value, more } of rows) {
        if (tick.disabled || tick.checked === on) continue;
        tick.checked = on;
        for (const k of [...sets.keys()]) if (k.startsWith(rule.step || rule.key)) sets.delete(k);
        more?.off?.();
        if (on) sets.set(rule.key, value.value || String(rule.start));
        if (on && more) more.write();
      }
      changed();
    });
    if (rules.length > 2) box.append(all);
    box.append(said);
    box.oninput = e => e.stopPropagation();      // `edit` asks for the plan, once the value is whole
    return {
      box,
      /** The values of the plan, and which rules these files can have. @param {any} doc flowbatch/1 @param {any[]} plans */
      show(doc, plans) {
        for (const { rule, line, tick, value, more } of rows) {
          const set = sets.get(rule.key), able = rule.able(doc, plans);
          tick.checked = set != null;
          tick.disabled = !able && set == null;
          value.disabled = set == null;
          if (set != null && document.activeElement !== value) value.value = set;
          if (more) more.show(doc, set != null);
          line.title = tick.title = able ? "" : I18N.t(rule.why);
        }
        all.disabled = rows.every(r => r.tick.disabled);
        all.title = all.disabled ? I18N.t(rules[0].why) : "";
        all.textContent = I18N.t(!all.disabled && rows.every(r => r.tick.disabled || r.tick.checked) ? "flow.rows.none" : "flow.rows.all");
        said.replaceChildren(...doc.groups.flatMap((/** @type {any} */ g) => (g.notes || []).filter((/** @type {string} */ n) => skipped(n) && rules.some(r => r.key.startsWith(/trend/.test(n) ? "trd." : "flt."))).map((/** @type {string} */ n) => node("p", (doc.groups.length > 1 ? U.words.group(g, doc.groups) + ": " : "") + n))));
      },
    };
  }

  /** The possible formulas of a row, as formula.ms1 wrote them, in the order of formula.ms2 when the files have MS2. The search for products numbers the rows again: the m/z and the RT say which is which.
   * With MS2 the list also says how often such a first formula is right (`pFirst`).
   * @param {any[]} files of the group @returns {(row: any) => any[] & {pFirst?: number}} */
  function formulas(files) {
    const list = files.find(f => f.name === "fms.json") || files.find(f => f.name === "frm.json"), all = list ? JSON.parse(list.text).features : [];
    return row => {
      const r = all.find((/** @type {any} */ f) => same(f, row))?.result;
      return Object.assign([...(r?.candidates || [])], { pFirst: r?.p_first });
    };
  }
  /** The same signal in two files of the run. @param {any} a @param {any} b */
  const same = (a, b) => Math.abs(a.mz - b.mz) < 2e-5 && Math.abs(a.rt - b.rt) < 2e-3;

  /** The rows the filter of a run kept, by ID; null when the run had no filter. The table of the products (tp.link) numbers its rows again: it has a view of its own, and the one of the plain
   * table does not fit it. @param {any[]} files of the group @param {boolean} products the rows are those of the products */
  function kept(files, products) {
    const view = files.find(f => f.name === (products ? "tpv.json" : "flt.json"));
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
  /** What the search says of each row: `tp` as tp.link writes it, and `proposal` with the name, the formula, the change from the molecule and the place in the list. At unit resolution the
   * proposals are in a file of their own (tp.dig_lr) and each row takes its best one, whose formula is `tentative` (the nominal mass does not prove it); at high resolution they are the nodes of the network (tp.network). Returns whether there is such a file.
   * @param {any} doc attrib/1 @param {any[]} files the outputs of the group */
  function proposals(doc, files) {
    const read = (/** @type {string} */ sign) => { const text = files.find(f => /\.json$/.test(f.name) && f.text.includes(sign))?.text; return text && JSON.parse(text); };
    const dig = read('"parent_ok"'), net = !dig && read('"schema":"rete/1"');
    if (net) {
      const rows = new Map(doc.rows.map((/** @type {any} */ r) => [r.id, r]));
      for (const [place, n] of net.nodes.entries()) {
        const row = rows.get(n.id), arc = net.arcs.find((/** @type {any} */ a) => a.from === net.parent && a.to === n.id);
        if (!row || !n.neutral_formula) continue;
        row.proposal = { place, score: n.score, name: n.tp_name, formula: n.neutral_formula, net: n.id === net.parent ? "" : n.net_change, dm: arc?.dm, change: arc?.modification || "", loss: n.loss, ions: n.ions || [], others: [], arc };
      }
      return true;
    }
    if (!dig) return false;
    for (const [place, d] of dig.rows.entries()) {
      const row = d.table_row == null ? null : doc.rows[d.table_row];
      if (!row || row.proposal || Math.abs(row.rt - d.ref_rt) > 0.05) continue;
      row.tp = d.label === "parent" ? "parent" : d.kind === "unexpected" ? "unexplained" : d.label === "weak" ? "weak" : "tp";
      const known = d.steps > 0 && !!d.formula;
      row.proposal = { place, name: d.tp_name || d.name, formula: d.formula, net: known ? d.net_change : "", dm: d.observed_delta_mz, change: known ? d.modification : "", possible: d.label === "possible", others: d.alternatives || [],
        tentative: d.label !== "parent" && !!d.formula, balance: d.balance, changes: d.nominal_changes };
    }
    doc.proposed = true;
    doc.parentMissing = dig.parent_ok === false;
    return true;
  }
  /** Shows the rows of one signal in the table of a result, for a view beside it that points at one; false when the table has none.
   * @param {any} doc @param {HTMLElement} filters its tabs @param {HTMLElement} view the table @param {() => void} clear the search by mass @param {(rows: any[]) => void} draw */
  const picker = (doc, filters, view, clear, draw) => (/** @type {(row: any) => boolean} */ match) => {
    const found = doc.rows.filter(match);
    if (!found.length) return false;
    clear();
    for (const el of filters.children) el.setAttribute("aria-pressed", "false");
    draw(found);
    view.scrollIntoView({ block: "nearest" });
    view.querySelector("button")?.focus();
    return true;
  };
  U.rows = {
    align: (/** @type {Map<string, string>} */ sets, /** @type {() => void} */ changed) => switches("flow.rows.title", ALIGN, sets, changed),
    identify: (/** @type {Map<string, string>} */ sets, /** @type {() => void} */ changed) => switches("flow.identify.legend", IDENTIFY, sets, changed),
    skipped, kept, hidden, same, formulas, proposals, accurate, picker,
  };
})();
