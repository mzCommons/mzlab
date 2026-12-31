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

  const found = (/** @type {any} */ tp) => ["found", "formula", "polymer"].includes(tp.state);
  /** What the engine read in the text, and what each group does with it, as lines @param {any} doc flowbatch/1 @param {string} ion @param {(c: any) => void} choose */
  function reading(doc, ion, choose) {
    const tp = doc.tp, lines = tp.state === "polymer" ? [node("strong", tp.name || tp.unit), node("p", I18N.t("flow.goal.polymer.read", { unit: tp.unit, n: tp.n }))] : tp.state === "found" ? [node("strong", tp.name), chem(node("p"), tp.formula || "", { formulas: [tp.formula] })] : [chem(node("p"), I18N.t(READ[tp.state], { formula: tp.formula || "", reason: tp.reason || "" }), { formulas: [tp.formula] })];
    if (tp.state === "ambiguous") {
      const list = node("div");
      for (const c of tp.candidates || []) list.append(chem(button("", () => choose(c)), c.name + ", " + c.formula, { formulas: [c.formula] }));
      lines.push(list);
    }
    const groups = found(tp) ? doc.groups.filter((/** @type {any} */ g) => g.tp) : [];
    for (const g of groups) {
      const adduct = g.tp.adduct || ion, words = tp.state === "polymer" && g.tp.status === "no_parent" ? "flow.goal.polymer.lowres" : GROUP[g.tp.status];
      const line = I18N.t(words, { mz: g.tp.expected_mz?.toFixed(4) || "", adduct }), searched = g.tp.status === "planned" || g.tp.status === "weak";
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
   * @param {string} query @param {any} chosen @param {string} adduct @param {boolean} confirmed @param {string} profile @param {Record<string, any>} lc the chromatography */
  async function asked(query, chosen, adduct, confirmed, profile, lc) {
    if (!chosen) query = G.MOLUI.formulaInput(query);
    let candidates = chosen ? [chosen] : [];
    if (!chosen) {
      const typed = query.replace(/\s/g, "");
      const all = await (await app("molecules-archive.js")).search(query, 50);
      candidates = all.filter((/** @type {any} */ r) => r.score === 0 && r.formula !== typed);
    }
    return {
      query, adduct, confirmed, ...(profile && profile !== REACTIONS.base ? { profile } : {}), ...lc,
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

  /** The phases the user can name, in the order of the list; `auto` is the engine's choice (the column text, then the gradient of the method, else reversed phase). */
  const PHASES = /** @type {[string, string][]} */ ([["auto", "flow.tp.lc.auto"], ["reversed", "flow.tp.lc.reversed"], ["hilic", "flow.tp.lc.hilic"], ["other", "flow.tp.lc.other"], ["unknown", "flow.tp.lc.unknown"]]);

  /** The pump program and the column text of the method of the first of these files that has one (three at most), as the `lc` of `file_method/1`: the page only passes it on, the
   * engine turns it into the gradient and the column, so the site, the app and the CLI read one method the same way. @param {any[]} files @returns {Promise<any>} */
  async function methodOf(files) {
    const open = typeof E !== "undefined" && Array.isArray(E.files) ? /** @type {any[]} */ (E.files) : [];
    for (const f of files.slice(0, 3)) {
      const k = open.findIndex(o => o && !o._pre && !o.gone && String(o.file || "").split("#")[0] === G.FLOW.inData(f.name));
      if (k < 0) continue;
      try {
        const lc = (JSON.parse(await (await fetch("api/metodo?k=" + k)).text()) || {}).method?.lc;
        const column = typeof lc?.column === "string" ? lc.column.trim() : "", program = Array.isArray(lc?.gradient) && lc.gradient.length > 1;
        if (program || column) return { lc: { gradient: program ? lc.gradient : [], eluents: lc.eluents || [], ...(column ? { column } : {}) } };
      } catch (_) { /* a file whose method cannot be read: the next one */ }
    }
    return null;
  }

  /** The chromatography of the runs: how the column separates and its name. What is left at `auto` or empty is not sent, so the engine reads the method; the answer decides
   * whether a later product is read as less polar (reversed), more polar (HILIC) or not at all (another mechanism, or unknown). */
  function lcChoice() {
    const box = node("fieldset"), phase = document.createElement("select"), column = document.createElement("input");
    const pick = node("label", I18N.t("flow.tp.lc.phase")), name = node("label", I18N.t("flow.tp.lc.column"));
    for (const [id, key] of PHASES) phase.add(new Option(I18N.t(key), id));
    phase.title = I18N.t("flow.tp.lc.phase.tip");
    column.type = "text";
    column.maxLength = 400;
    column.placeholder = I18N.t("flow.tp.lc.column.example");
    column.title = I18N.t("flow.tp.lc.column.tip");
    column.addEventListener("input", e => e.stopPropagation());   // the plan waits for the whole name: `change` asks for it
    column.addEventListener("change", () => box.dispatchEvent(new Event("input", { bubbles: true })));
    pick.append(phase);
    name.append(column);
    box.className = "flow-lc";
    const seen = node("span"), seenColumn = node("span");
    seen.className = "flow-lc-read";
    seenColumn.className = "flow-lc-column";
    seen.hidden = seenColumn.hidden = true;
    box.append(node("legend", I18N.t("flow.tp.lc")), pick, name, seen, seenColumn);
    /** @type {any} */ let method = null;
    /** The method the files carry: the range of its %B is shown, the engine reads the whole program. @param {any} lcm */
    const read = lcm => {
      const b = (lcm?.lc?.gradient || []).map((/** @type {any} */ q) => q.B_pct).filter((/** @type {any} */ x) => typeof x === "number");
      method = lcm;
      seen.hidden = !b.length;
      if (b.length) seen.textContent = I18N.t("flow.tp.lc.read", { from: Math.round(Math.min(...b)), to: Math.round(Math.max(...b)) });
      const text = lcm?.lc?.column;
      seenColumn.hidden = !text;
      if (text) seenColumn.textContent = I18N.t("flow.tp.lc.read.column", { name: text });   // as the file writes it: the operator typed it
    };
    /** what the request carries @returns {Record<string, any>} */
    const request = () => ({ ...(phase.value !== "auto" ? { phase: phase.value } : {}), ...(column.value.trim() ? { column: column.value.trim() } : {}), ...(method ? { lc_method: method } : {}) });
    /** @param {Record<string, any>} [was] what `request` gave */
    const set = (was = {}) => { phase.value = was.phase || "auto"; column.value = was.column || ""; };
    return { box, request, set, read, inputs: [phase, column] };
  }

  /** The fields of a polymer form: name, label, example, tooltip, what says it is wrong (a required one), the pattern. @type {[string, string, string, string, string, string][]} */
  const POLYMER = [
    ["unit", "flow.goal.polymer.unit", "flow.goal.polymer.unit.example", "flow.goal.polymer.unit.tip", "flow.goal.polymer.unit.error", ""],
    ["n", "flow.goal.polymer.n", "flow.goal.polymer.n.example", "flow.goal.polymer.n.tip", "flow.goal.polymer.n.error", "\\s*[0-9]{1,3}(\\s*-\\s*[0-9]{1,3})?\\s*"],
    ["ends", "flow.goal.polymer.ends", "flow.goal.polymer.ends.example", "flow.goal.polymer.ends.tip", "", ""],
    ["loss", "flow.goal.polymer.loss", "flow.goal.polymer.loss.example", "flow.goal.polymer.loss.tip", "", ""],
  ];

  /** The fields of a polymer, as the flags of `flow auto`: `--tp-unit` or the SMILES with two open ends, `--tp-n`, `--tp-ends`, `--tp-loss`. A required one that is left empty or wrong
   * says so under itself, after the field was changed (Safari 16.4 has no `:user-invalid`). @param {() => void} changed */
  function polymerFields(changed) {
    const box = node("fieldset"), id = "flow-poly-";
    /** @type {Record<string, HTMLInputElement>} */ const inputs = {};
    box.className = "flow-polymer";
    box.append(node("legend", I18N.t("flow.goal.polymer.legend")));
    for (const [name, words, example, tip, wrong, pattern] of POLYMER) {
      const label = node("label", I18N.t(words)), input = document.createElement("input");
      input.type = "text";
      input.name = name;
      input.autocomplete = "off";
      input.spellcheck = false;
      input.required = !!wrong;
      input.placeholder = I18N.t(example);
      input.title = I18N.t(tip);
      if (pattern) input.pattern = pattern;
      input.addEventListener("change", changed);
      label.append(input);
      const cell = node("div");
      cell.append(label);
      if (wrong) {
        const error = node("span", I18N.t(wrong));
        error.className = "flow-field-error";
        error.id = id + name;
        error.hidden = true;
        cell.append(error);
        const check = () => {
          const bad = !input.validity.valid;
          error.hidden = !bad;
          input.setAttribute("aria-invalid", String(bad));
          if (bad) input.setAttribute("aria-describedby", error.id); else input.removeAttribute("aria-describedby");
        };
        input.addEventListener("change", check);
        input.addEventListener("input", () => { if (input.getAttribute("aria-invalid") === "true") check(); });
      }
      inputs[name] = input;
      box.append(cell);
    }
    const value = () => ({ unit: inputs.unit.value.trim(), n: inputs.n.value.trim(), ends: inputs.ends.value.trim(), loss: inputs.loss.value.trim() });
    /** @param {Partial<ReturnType<typeof value>>} [was] */
    const set = (was = {}) => { for (const [name, input] of Object.entries(inputs)) { input.value = /** @type {any} */ (was)[name] || ""; input.removeAttribute("aria-invalid"); input.removeAttribute("aria-describedby"); const error = box.querySelector("#" + id + input.name); if (error instanceof HTMLElement) error.hidden = true; } };
    /** the TP option of a request: a unit with two `*` is a SMILES, else a formula @param {string} adduct @param {string} profile @param {Record<string, any>} lc */
    const request = (adduct, profile, lc) => {
      const v = value(), smiles = v.unit.includes("*");
      return { query: "", candidates: [], adduct, ...(profile && profile !== REACTIONS.base ? { profile } : {}), ...lc, polymer: { smiles: smiles ? v.unit : "", unit: smiles ? "" : v.unit, n: v.n, ends: v.ends, loss: v.loss } };
    };
    return { box, value, set, request, first: () => inputs.unit.focus() };
  }

  /** The elements of the choice. @param {boolean} study a molecule is the first answer */
  function parts(study) {
    const box = node("fieldset"), area = node("div"), host = node("div"), options = node("div"), said = node("div");
    const ion = document.createElement("select"), pick = node("label", I18N.t("flow.tp.ion"));
    const sure = document.createElement("input"), confirm = node("label");
    const all = answer("flow.goal.all", !study), one = answer("flow.goal.one", study, undefined, "flow.goal.one.tip"), poly = answer("flow.goal.polymer", false, undefined, "flow.goal.polymer.tip");
    ion.add(new Option(I18N.t("flow.tp.ion.auto"), ""));
    for (const name of IONS) ion.add(new Option(plain(name), name));
    pick.append(ion);
    sure.type = "checkbox";
    confirm.className = "flow-check";
    confirm.append(sure, node("span", I18N.t("flow.tp.confirm")));
    const sets = reactionChoice(), lc = lcChoice();
    options.append(pick, sets.box, lc.box, confirm);
    area.className = "flow-molecule";
    said.className = "flow-tp-said";
    said.setAttribute("role", "status");
    area.append(host, options, said);
    box.className = "flow-goal";
    box.append(node("legend", I18N.t("flow.goal.title")), all.label, one.label, poly.label, area);
    return { box, area, host, options, said, ion, sure, confirm, all: all.input, one: one.input, poly: poly.input, sets, lc };
  }

  /** What the user answered in this visit: it stays when files are added or removed, until Reset. The kinetics are confirmed for one set of files only. @type {any} */
  let answered = null;

  /** @param {any[]} files the files of the settings @param {() => void} changed */
  function molecule(files, changed) {
    const example = EXAMPLES.find(([names]) => files.length && files.every(f => names.test(f.name)))?.[1] || "";
    const { box, area, host, options, said, ion, sure, confirm, all, one, poly, sets, lc } = parts(!!example);
    /** @type {HTMLInputElement | null} */ let input = null;
    /** @type {any} */ let chosen = null;
    const preview = parentPreview();
    let text = example, edited = false, choice = 0;
    function invalidate() { choice++; preview.clear(); }
    const polymer = polymerFields(() => { invalidate(); note(); changed(); });
    host.before(polymer.box);
    const layout = () => { area.hidden = !(one.checked || poly.checked); host.hidden = !one.checked; polymer.box.hidden = !poly.checked; options.hidden = !(text || poly.checked); confirm.hidden = true; if (input) input.value = text; };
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
    box.oninput = e => { if (e.target instanceof Node && polymer.box.contains(e.target)) { invalidate(); e.stopPropagation(); return; }   // the plan waits for the whole field
      if (e.target === input) { edited = true; invalidate(); e.stopPropagation(); } };   // a letter is not a molecule yet: the plan waits for the whole word
    all.onchange = one.onchange = poly.onchange = () => { invalidate(); said.replaceChildren(); layout(); note(); if (one.checked) input?.focus(); if (poly.checked) polymer.first(); };
    ion.onchange = sure.onchange = () => note();
    for (const x of [...sets.inputs, ...lc.inputs]) x.addEventListener("change", () => note());
    layout();
    const adduct = () => ion.value || (files.some(f => f.polarity.some((/** @type {number} */ p) => p > 0)) ? IONS[0] : IONS[3]);
    const ready = searchBox(host, files, adduct, take).then(found => { input = found; host.append(preview.view); layout(); }).catch(() => { host.textContent = I18N.t("flow.tp.unavailable"); });

    /** the TP option of the request, or nothing without a molecule */
    const methodRead = methodOf(files).then(m => lc.read(m), () => {});
    const ask = async () => (await methodRead, poly.checked ? polymer.request(ion.value, sets.profile(), lc.request()) : one.checked && text && !massIn(text) ? asked(text, chosen, ion.value, sure.checked, sets.profile(), lc.request()) : undefined);
    /** What the engine read, and what each group does with it. Returns the line of the card.
     * @param {any} doc flowbatch/1 @param {any} request */
    function show(doc, request) {
      const tp = doc.tp;
      if (!poly.checked && (!one.checked || (input && input.value.trim() !== text))) return "";
      preview.render(tp, request);
      if (!tp) { said.replaceChildren(...(text ? [node("p", I18N.t("flow.goal.mass"))] : [])); return ""; }
      const { lines, groups } = reading(doc, ion.value, choose), planned = groups.filter((/** @type {any} */ g) => g.tp.status === "planned");
      confirm.hidden = !planned.length || tp.state === "polymer";   // a polymer has no decay: nothing to confirm
      if (planned.length && sure.checked && groups.every((/** @type {any} */ g) => g.tp.kinetics !== "ready")) lines.push(node("p", I18N.t("flow.tp.no.times")));
      said.replaceChildren(...lines);
      return found(tp) ? tp.name || tp.formula || tp.unit : I18N.t("flow.tp.card.none");
    }
    /** one of the molecules with the same name @param {any} c */
    async function choose(c) {
      const turn = ++choice;
      const record = await (await app("molecules-archive.js")).getMolecule(c.id).catch(() => null);
      if (turn === choice) take(c.name, { ...c, ...record, id: c.id });
    }
    /** @param {{ one: boolean, poly?: boolean, polymer?: any, text: string, chosen: any, ion: string, sure: boolean, profile?: string, lc?: Record<string, any> }} was what `keep` gave, for the next visit on the same files */
    function restore(was) {
      invalidate();
      edited = false;
      ({ text, chosen } = was);
      ion.value = was.ion;
      sets.set(was.profile);
      lc.set(was.lc);
      sure.checked = was.sure;
      one.checked = was.one;
      poly.checked = !!was.poly;
      all.checked = !was.one && !was.poly;
      polymer.set(was.polymer);
      layout();
    }
    const keep = () => ({ one: one.checked, poly: poly.checked, polymer: polymer.value(), text, chosen, ion: ion.value, sure: sure.checked, profile: sets.profile(), lc: lc.request() });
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
  U.methodOf = methodOf;
})();
