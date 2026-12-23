// @ts-check
// The first choice of the page: all signals, or the transformation products of one molecule, with the search box of the molecules, its ion and what the engine
// read. The page only passes the records it finds, as `mzlab-cli flow batch --tp` does; the engine decides what the text means and writes the steps that look for
// the products. An m/z has no formula to predict products from: the list offers the molecules whose ion has it, and the results open on it.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, chem, button } = U;
  const IONS = ["[M+H]+", "[M+Na]+", "[M+NH4]+", "[M-H]-", "[M+Cl]-"];
  /** an ion in a list, which holds no markup @param {string} ion */
  const plain = ion => ion.replace("NH4", "NH₄").replace("M-", "M−").replace(/\+$/, "⁺").replace(/-$/, "⁻");
  /** @type {Record<string, string>} */
  const READ = { formula: "flow.tp.formula", ambiguous: "flow.tp.ambiguous", unknown: "flow.tp.unknown", impossible: "flow.tp.impossible" };
  /** @type {Record<string, string>} */
  const GROUP = { planned: "flow.tp.group.planned", weak: "flow.tp.group.weak", not_acquired: "flow.tp.group.mrm", polarity: "flow.tp.group.polarity", no_parent: "flow.tp.group.none" };
  /** the modules of the page are ES modules at the root of the site @param {string} name */
  const app = name => import(/* webpackIgnore: true */ new URL(name, G.QTOOLS.ctx?.base || document.baseURI).href);

  const found = (/** @type {any} */ tp) => tp.state === "found" || tp.state === "formula";
  /** What the engine read in the text, and what each group does with it, as lines @param {any} doc flowbatch/1 @param {string} ion @param {(c: any) => void} choose */
  function reading(doc, ion, choose) {
    const tp = doc.tp, lines = [chem(node("p"), tp.state === "found" ? [tp.name, tp.formula].filter(Boolean).join(", ") : I18N.t(READ[tp.state], { formula: tp.formula || "", reason: tp.reason || "" }), { formulas: [tp.formula] })];
    if (tp.state === "ambiguous") {
      const list = node("div");
      for (const c of tp.candidates || []) list.append(chem(button("", () => choose(c)), c.name + ", " + c.formula, { formulas: [c.formula] }));
      lines.push(list);
    }
    const groups = found(tp) ? doc.groups.filter((/** @type {any} */ g) => g.tp) : [];
    for (const g of groups) {
      const adduct = g.tp.adduct || ion, line = I18N.t(GROUP[g.tp.status], { mz: g.tp.expected_mz?.toFixed(4) || "", adduct });
      lines.push(chem(node("p"), (doc.groups.length > 1 ? U.words.group(g, doc.groups) + ": " : "") + line, { ions: [adduct] }));
    }
    return { lines, groups };
  }

  /** The molecule of the example files, as their README tells it. @type {[RegExp, string][]} */
  const EXAMPLES = [[/^FullScan-\d+min\.mzML$/, "Flufenacet"], [/^HRMS-\d+min\.mzML$/, "Timolol"]];
  /** The m/z in a text, or 0 @param {string} text */
  const massIn = text => /^\d{2,4}([.,]\d+)?$/.test(text) ? Number(text.replace(",", ".")) : 0;

  /** One of the two answers. @param {string} key @param {boolean} on */
  function answer(key, on) {
    const label = node("label"), input = document.createElement("input");
    label.className = "flow-check";
    input.type = "radio";
    input.name = "flow-goal";
    input.checked = on;
    label.append(input, node("span", I18N.t(key)));
    return { label, input };
  }

  /** The TP option of a request: the molecule picked, else every record that has the name typed.
   * @param {string} query @param {any} chosen @param {string} adduct @param {boolean} confirmed */
  async function asked(query, chosen, adduct, confirmed) {
    let candidates = chosen ? [chosen] : [];
    if (!chosen) {
      const typed = query.replace(/\s/g, "");
      const all = await (await app("molecules-archive.js")).search(query, 50);
      candidates = all.filter((/** @type {any} */ r) => r.score === 0 && r.formula !== typed);
    }
    return {
      query, adduct, confirmed,
      candidates: candidates.map((/** @type {any} */ r) => ({ id: r.id, name: r.name, formula: r.formula, smiles: r.smiles || "", synonyms: [query] })),
    };
  }

  /** The search box, once its module is here. An m/z is that of an ion: the list has the molecules whose ion fits it at the resolution of the files.
   * @param {HTMLElement} host @param {any[]} files @param {() => string} adduct @param {(typed: string, record?: any) => void} take @returns {Promise<HTMLInputElement>} */
  async function searchBox(host, files, adduct, take) {
    const unit = files.some(f => f.resolution === "lr");
    let mass = 0;
    const m = await app("molecules-field.js"), { ion } = await app("molecules-archive.js");
    const input = m.field(host, {
      texts: { label: I18N.t("flow.tp.molecule"), placeholder: I18N.t("flow.goal.placeholder"), none: I18N.t("flow.tp.no.match"), count: (/** @type {number} */ n) => I18N.t("flow.tp.matches", { n }) },
      manage: null, onPick: (/** @type {any} */ r) => take(r.name, r),
      get ppm() { return unit && mass ? 0.5e6 / mass : 10; },
      prepare: async (/** @type {string} */ text) => (mass = massIn(text)) ? String((await ion(String(mass), adduct())).mass) : text,
    }).input;
    const typed = () => take(input.value.trim());
    input.addEventListener("change", typed);
    input.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => {
      if (e.key !== "Enter" || input.getAttribute("aria-expanded") === "true") return;
      typed();   // the box takes the Enter while it searches; Escape stops that search, so its list does not open over the answer
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    });
    return input;
  }

  /** The elements of the choice. @param {boolean} study a molecule is the first answer */
  function parts(study) {
    const box = node("fieldset"), area = node("div"), host = node("div"), options = node("div"), said = node("div");
    const ion = document.createElement("select"), pick = node("label", I18N.t("flow.tp.ion"));
    const sure = document.createElement("input"), confirm = node("label");
    const all = answer("flow.goal.all", !study), one = answer("flow.goal.one", study);
    ion.add(new Option(I18N.t("flow.tp.ion.auto"), ""));
    for (const name of IONS) ion.add(new Option(plain(name), name));
    pick.append(ion);
    sure.type = "checkbox";
    confirm.className = "flow-check";
    confirm.append(sure, node("span", I18N.t("flow.tp.confirm")));
    options.append(pick, confirm);
    area.className = "flow-molecule";
    said.className = "flow-tp-said";
    said.setAttribute("role", "status");
    area.append(host, options, said);
    box.className = "flow-goal";
    box.append(node("legend", I18N.t("flow.goal.title")), all.label, one.label, area);
    return { box, area, host, options, said, ion, sure, confirm, all: all.input, one: one.input };
  }

  /** What the user answered in this visit: it stays when files are added or removed, until Reset. The kinetics are confirmed for one set of files only. @type {any} */
  let answered = null;

  /** @param {any[]} files the files of the settings @param {() => void} changed */
  function molecule(files, changed) {
    const example = EXAMPLES.find(([names]) => files.length && files.every(f => names.test(f.name)))?.[1] || "";
    const { box, area, host, options, said, ion, sure, confirm, all, one } = parts(!!example);
    /** @type {HTMLInputElement | null} */ let input = null;
    /** @type {any} */ let chosen = null;
    let text = example;
    const layout = () => { area.hidden = !one.checked; options.hidden = !text; confirm.hidden = true; if (input) input.value = text; };
    /** @param {string} typed @param {any} [record] */
    const take = (typed, record = null) => {
      if (typed === text && !record) return;
      text = typed;
      chosen = record;
      said.replaceChildren();
      layout();
      note();
      changed();
    };
    box.oninput = e => { if (e.target === input) e.stopPropagation(); };   // a letter is not a molecule yet: the plan waits for the whole word
    all.onchange = one.onchange = () => { layout(); note(); if (one.checked) input?.focus(); };
    ion.onchange = sure.onchange = () => note();
    layout();
    const adduct = () => ion.value || (files.some(f => f.polarity.some((/** @type {number} */ p) => p > 0)) ? IONS[0] : IONS[3]);
    const ready = searchBox(host, files, adduct, take).then(found => { input = found; layout(); }).catch(() => { host.textContent = I18N.t("flow.tp.unavailable"); });

    /** the TP option of the request, or nothing without a molecule */
    const ask = async () => one.checked && text && !massIn(text) ? asked(text, chosen, ion.value, sure.checked) : undefined;
    /** What the engine read, and what each group does with it. Returns the line of the card.
     * @param {any} doc flowbatch/1 */
    function show(doc) {
      const tp = doc.tp;
      if (!one.checked) return "";
      if (!tp) { said.replaceChildren(node("p", I18N.t(text ? "flow.goal.mass" : "flow.goal.empty"))); return ""; }
      const { lines, groups } = reading(doc, ion.value, choose), planned = groups.filter((/** @type {any} */ g) => g.tp.status === "planned");
      confirm.hidden = !planned.length;
      if (planned.length && sure.checked && groups.every((/** @type {any} */ g) => g.tp.kinetics !== "ready")) lines.push(node("p", I18N.t("flow.tp.no.times")));
      said.replaceChildren(...lines);
      return found(tp) ? tp.name || tp.formula : I18N.t("flow.tp.card.none");
    }
    /** one of the molecules with the same name @param {any} c */
    async function choose(c) {
      const record = await (await app("molecules-archive.js")).getMolecule(c.id).catch(() => null);
      take(c.name, { ...c, ...record, id: c.id });
    }
    /** @param {{ one: boolean, text: string, chosen: any, ion: string, sure: boolean }} was what `keep` gave, for the next visit on the same files */
    function restore(was) {
      ({ text, chosen } = was);
      ion.value = was.ion;
      sure.checked = was.sure;
      one.checked = was.one;
      all.checked = !was.one;
      layout();
    }
    const keep = () => ({ one: one.checked, text, chosen, ion: ion.value, sure: sure.checked });
    const note = () => { answered = { ...keep(), sure: false }; };
    if (answered) restore(answered);
    return {
      box, ask, show, restore, keep,
      reset() { answered = null; restore({ one: !!example, text: example, chosen: null, ion: "", sure: false }); said.replaceChildren(); },
      /** the m/z to open the results on, or 0 */
      mass: () => one.checked ? massIn(text) : 0,
      /** The results asked for a run on a molecule. */
      async focus() { one.checked = true; layout(); await ready; input?.focus(); },
    };
  }
  U.molecule = molecule;

  /** At unit resolution the search proposes products in a file of its own (tp.dig_lr) and leaves the table as it is. Each row of the table takes its best proposal:
   * `tp` as tp.link writes it, and `proposal` with the name, the formula and the place in the list. Returns whether there is such a file.
   * @param {any} doc attrib/1 @param {any[]} files the outputs of the group */
  U.proposals = (doc, files) => {
    const text = files.find(f => /\.json$/.test(f.name) && f.text.includes('"parent_ok"'))?.text, dig = text && JSON.parse(text);
    if (!dig) return false;
    for (const [place, d] of dig.rows.entries()) {
      const row = d.table_row == null ? null : doc.rows[d.table_row];
      if (!row || row.proposal || Math.abs(row.rt - d.ref_rt) > 0.05) continue;
      row.tp = d.label === "parent" ? "parent" : d.kind === "unexpected" ? "unexplained" : d.label === "weak" ? "weak" : "tp";
      row.proposal = { place, name: d.tp_name || d.name, formula: d.formula, change: d.steps ? d.modification : "", possible: d.label === "possible", others: d.alternatives || [] };
    }
    doc.proposed = true;
    doc.parentMissing = dig.parent_ok === false;
    return true;
  };
})();
