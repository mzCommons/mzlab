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

  // The plan confirms a structure but only returns its record ID. Use the exact
  // request it resolved, including any stereochemistry in the original input.
  function parentPreview() {
    const view = node("div");
    view.className = "flow-parent-preview";
    let revision = 0, current = "";
    function clear() {
      revision++;
      current = "";
      view.replaceChildren();
    }
    /** @param {any} tp @param {any} request */
    async function render(tp, request) {
      const smiles = tp?.state === "found" && tp.structure && request
        ? (tp.id ? request.candidates.find((/** @type {any} */ c) => c.id === tp.id)?.smiles : request.query) : "";
      if (!smiles) return clear();
      if (smiles === current) return;
      clear();
      current = smiles;
      const turn = revision;
      try {
        const kit = await app("disegno-verifica.js");
        if (turn !== revision) return;
        // MS does not establish a configuration. Keep the original in the plan
        // and strip only stereo markers from the drawing copy, retaining bracket H.
        const spec = smiles.replace(/@(?:@|(?:TH|AL|SP|TB|OH)\d+)?/g, "").replace(/[/\\]/g, "-");
        const result = JSON.parse(await kit.ask(JSON.stringify({ spec, format: "svg", cip: "off", json: true }), "draw"));
        if (turn !== revision) return;
        const image = new Image();
        image.alt = I18N.t("flow.tp.parent.preview");
        image.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(result.svg);
        await image.decode();
        if (turn === revision) view.replaceChildren(image);
      } catch {
        if (turn === revision) view.replaceChildren(node("p", I18N.t("flow.tp.parent.unavailable")));
      }
    }
    return { view, clear, render };
  }

  const found = (/** @type {any} */ tp) => tp.state === "found" || tp.state === "formula";
  /** What the engine read in the text, and what each group does with it, as lines @param {any} doc flowbatch/1 @param {string} ion @param {(c: any) => void} choose */
  function reading(doc, ion, choose) {
    const tp = doc.tp, lines = tp.state === "found" ? [node("strong", tp.name), chem(node("p"), tp.formula || "", { formulas: [tp.formula] })] : [chem(node("p"), I18N.t(READ[tp.state], { formula: tp.formula || "", reason: tp.reason || "" }), { formulas: [tp.formula] })];
    if (tp.state === "ambiguous") {
      const list = node("div");
      for (const c of tp.candidates || []) list.append(chem(button("", () => choose(c)), c.name + ", " + c.formula, { formulas: [c.formula] }));
      lines.push(list);
    }
    const groups = found(tp) ? doc.groups.filter((/** @type {any} */ g) => g.tp) : [];
    for (const g of groups) {
      const adduct = g.tp.adduct || ion, line = I18N.t(GROUP[g.tp.status], { mz: g.tp.expected_mz?.toFixed(4) || "", adduct }), searched = g.tp.status === "planned" || g.tp.status === "weak";
      const p = chem(node("p"), (doc.groups.length > 1 ? U.words.group(g, doc.groups) + ": " : "") + (searched ? adduct : line), { ions: [adduct] });
      if (searched) p.title = line;
      lines.push(p);
    }
    return { lines, groups };
  }

  /** The molecule of the example files, as their README tells it. @type {[RegExp, string][]} */
  const EXAMPLES = [[/^FullScan-\d+min\.mzML$/, "Flufenacet"], [/^HRMS-\d+min\.mzML$/, "Timolol"]];
  /** The m/z in a text, or 0 @param {string} text */
  const massIn = text => /^\d{2,4}([.,]\d+)?$/.test(text) ? Number(text.replace(",", ".")) : 0;

  /** What the user chooses, in the sets of reactions of the rule file (`regole_tp_3.json`, `profiles`; `tests/test_flow_tp_profiles.py` keeps the page and the file equal).
   * Degradation (the default) is `photocatalysis`; what the water held adds its set, as `a+b` (the engine joins them, each reaction once). Metabolism is on its own.
   * A run with the default is not sent: it is the run of before. @type {{ base: string, water: [string, string][], metabolism: string }} */
  const REACTIONS = { base: "photocatalysis", water: [["nitrate_photolysis", "flow.tp.water.nitrate"], ["chlorination", "flow.tp.water.chlorine"], ["ozonation", "flow.tp.water.ozone"]], metabolism: "metabolism_I_II" };

  /** One of the radio answers, or a box. @param {string} key @param {boolean} on @param {string} [group] a box has no group @param {string} [tip] */
  function answer(key, on, group = "flow-goal", tip = "") {
    const label = node("label"), input = document.createElement("input");
    label.className = "flow-check";
    input.type = group ? "radio" : "checkbox";
    if (group) input.name = group;
    input.checked = on;
    if (tip) label.title = I18N.t(tip);
    label.append(input, node("span", I18N.t(key)));
    return { label, input };
  }

  /** The TP option of a request: the molecule picked, else every record that has the name typed.
   * @param {string} query @param {any} chosen @param {string} adduct @param {boolean} confirmed @param {string} profile */
  async function asked(query, chosen, adduct, confirmed, profile) {
    if (!chosen) query = G.MOLUI.formulaInput(query);
    let candidates = chosen ? [chosen] : [];
    if (!chosen) {
      const typed = query.replace(/\s/g, "");
      const all = await (await app("molecules-archive.js")).search(query, 50);
      candidates = all.filter((/** @type {any} */ r) => r.score === 0 && r.formula !== typed);
    }
    return {
      query, adduct, confirmed, ...(profile && profile !== REACTIONS.base ? { profile } : {}),
      candidates: candidates.map((/** @type {any} */ r) => ({ id: r.id, name: r.name, formula: r.formula, smiles: r.smiles || "", synonyms: [query] })),
    };
  }

  /** The search box, once its module is here. An m/z is that of an ion: the list has the molecules whose ion fits it at the resolution of the files.
   * @param {HTMLElement} host @param {any[]} files @param {() => string} adduct @param {(typed: string, record?: any) => void} take @returns {Promise<HTMLInputElement>} */
  async function searchBox(host, files, adduct, take) {
    const unit = files.some(f => f.resolution === "lr");
    let mass = 0;
    if (!G.MOLUI) await app("molui.js");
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

  /** The choice of the reactions: Degradation or Metabolism, and under Degradation the boxes of what the water held (grey for a metabolism, with the reason in the tooltip).
   * `profile()` is the name for the engine; `set(name)` shows a name again. */
  function reactionChoice() {
    const box = node("fieldset"), water = node("fieldset"), radio = (/** @type {string} */ key, /** @type {string} */ tip, /** @type {boolean} */ on) => answer(key, on, "flow-tp-profile", tip);
    const degradation = radio("flow.tp.profile.degradation", "flow.tp.profile.degradation.tip", true), metabolism = radio("flow.tp.profile.metabolism", "flow.tp.profile.metabolism.tip", false);
    const boxes = REACTIONS.water.map(([id, key]) => ({ id, ...answer(key, false, "") }));
    box.className = "flow-profile";
    water.className = "flow-water";
    water.append(node("legend", I18N.t("flow.tp.water")), ...boxes.map(x => x.label));
    box.append(node("legend", I18N.t("flow.tp.profile")), degradation.label, metabolism.label, water);
    const sync = () => { water.disabled = metabolism.input.checked; water.title = water.disabled ? I18N.t("flow.tp.water.off") : ""; };
    const profile = () => metabolism.input.checked ? REACTIONS.metabolism : [REACTIONS.base, ...boxes.filter(x => x.input.checked).map(x => x.id)].join("+");
    /** @param {string} [name] a name `profile()` gave; none: the default */
    const set = (name = REACTIONS.base) => {
      const named = name.split("+");
      metabolism.input.checked = named.includes(REACTIONS.metabolism);
      degradation.input.checked = !metabolism.input.checked;
      for (const x of boxes) x.input.checked = named.includes(x.id);
      sync();
    };
    degradation.input.onchange = metabolism.input.onchange = sync;
    return { box, profile, set, inputs: [degradation.input, metabolism.input, ...boxes.map(x => x.input)] };
  }

  /** The elements of the choice. @param {boolean} study a molecule is the first answer */
  function parts(study) {
    const box = node("fieldset"), area = node("div"), host = node("div"), options = node("div"), said = node("div");
    const ion = document.createElement("select"), pick = node("label", I18N.t("flow.tp.ion"));
    const sure = document.createElement("input"), confirm = node("label");
    const all = answer("flow.goal.all", !study), one = answer("flow.goal.one", study, undefined, "flow.goal.one.tip");
    ion.add(new Option(I18N.t("flow.tp.ion.auto"), ""));
    for (const name of IONS) ion.add(new Option(plain(name), name));
    pick.append(ion);
    sure.type = "checkbox";
    confirm.className = "flow-check";
    confirm.append(sure, node("span", I18N.t("flow.tp.confirm")));
    const sets = reactionChoice();
    options.append(pick, sets.box, confirm);
    area.className = "flow-molecule";
    said.className = "flow-tp-said";
    said.setAttribute("role", "status");
    area.append(host, options, said);
    box.className = "flow-goal";
    box.append(node("legend", I18N.t("flow.goal.title")), all.label, one.label, area);
    return { box, area, host, options, said, ion, sure, confirm, all: all.input, one: one.input, sets };
  }

  /** What the user answered in this visit: it stays when files are added or removed, until Reset. The kinetics are confirmed for one set of files only. @type {any} */
  let answered = null;

  /** @param {any[]} files the files of the settings @param {() => void} changed */
  function molecule(files, changed) {
    const example = EXAMPLES.find(([names]) => files.length && files.every(f => names.test(f.name)))?.[1] || "";
    const { box, area, host, options, said, ion, sure, confirm, all, one, sets } = parts(!!example);
    /** @type {HTMLInputElement | null} */ let input = null;
    /** @type {any} */ let chosen = null;
    const preview = parentPreview();
    let text = example, edited = false, choice = 0;
    function invalidate() { choice++; preview.clear(); }
    const layout = () => { area.hidden = !one.checked; options.hidden = !text; confirm.hidden = true; if (input) input.value = text; };
    /** @param {string} typed @param {any} [record] */
    const take = (typed, record = null) => {
      if (typed === text && !record && !edited) return;
      edited = false;
      invalidate();
      text = typed;
      chosen = record;
      said.replaceChildren();
      layout();
      note();
      changed();
    };
    box.oninput = e => { if (e.target === input) { edited = true; invalidate(); e.stopPropagation(); } };   // a letter is not a molecule yet: the plan waits for the whole word
    all.onchange = one.onchange = () => { invalidate(); layout(); note(); if (one.checked) input?.focus(); };
    ion.onchange = sure.onchange = () => note();
    for (const x of sets.inputs) x.addEventListener("change", () => note());
    layout();
    const adduct = () => ion.value || (files.some(f => f.polarity.some((/** @type {number} */ p) => p > 0)) ? IONS[0] : IONS[3]);
    const ready = searchBox(host, files, adduct, take).then(found => { input = found; host.append(preview.view); layout(); }).catch(() => { host.textContent = I18N.t("flow.tp.unavailable"); });

    /** the TP option of the request, or nothing without a molecule */
    const ask = async () => one.checked && text && !massIn(text) ? asked(text, chosen, ion.value, sure.checked, sets.profile()) : undefined;
    /** What the engine read, and what each group does with it. Returns the line of the card.
     * @param {any} doc flowbatch/1 @param {any} request */
    function show(doc, request) {
      const tp = doc.tp;
      if (!one.checked || (input && input.value.trim() !== text)) return "";
      preview.render(tp, request);
      if (!tp) { said.replaceChildren(node("p", I18N.t(text ? "flow.goal.mass" : "flow.goal.empty"))); return ""; }
      const { lines, groups } = reading(doc, ion.value, choose), planned = groups.filter((/** @type {any} */ g) => g.tp.status === "planned");
      confirm.hidden = !planned.length;
      if (planned.length && sure.checked && groups.every((/** @type {any} */ g) => g.tp.kinetics !== "ready")) lines.push(node("p", I18N.t("flow.tp.no.times")));
      said.replaceChildren(...lines);
      return found(tp) ? tp.name || tp.formula : I18N.t("flow.tp.card.none");
    }
    /** one of the molecules with the same name @param {any} c */
    async function choose(c) {
      const turn = ++choice;
      const record = await (await app("molecules-archive.js")).getMolecule(c.id).catch(() => null);
      if (turn === choice) take(c.name, { ...c, ...record, id: c.id });
    }
    /** @param {{ one: boolean, text: string, chosen: any, ion: string, sure: boolean, profile?: string }} was what `keep` gave, for the next visit on the same files */
    function restore(was) {
      invalidate();
      edited = false;
      ({ text, chosen } = was);
      ion.value = was.ion;
      sets.set(was.profile);
      sure.checked = was.sure;
      one.checked = was.one;
      all.checked = !was.one;
      layout();
    }
    const keep = () => ({ one: one.checked, text, chosen, ion: ion.value, sure: sure.checked, profile: sets.profile() });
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
})();
