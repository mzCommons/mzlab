// @ts-check
// The molecule of the Identify step: the search box of the molecules, its ion and what the engine read. The page only passes the records it finds, as
// `mzlab-cli flow batch --tp` does; the engine decides what the text means and writes the steps that look for its transformation products.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const { node, button } = U;
  const IONS = ["[M+H]+", "[M+Na]+", "[M+NH4]+", "[M-H]-", "[M+Cl]-"];
  /** @type {Record<string, string>} */
  const READ = { formula: "flow.tp.formula", ambiguous: "flow.tp.ambiguous", unknown: "flow.tp.unknown", impossible: "flow.tp.impossible" };
  /** @type {Record<string, string>} */
  const GROUP = { planned: "flow.tp.group.planned", weak: "flow.tp.group.weak", not_acquired: "flow.tp.group.mrm", polarity: "flow.tp.group.polarity", no_parent: "flow.tp.group.none" };
  /** the modules of the page are ES modules at the root of the site @param {string} name */
  const app = name => import(/* webpackIgnore: true */ new URL(name, G.QTOOLS.ctx?.base || document.baseURI).href);

  const found = (/** @type {any} */ tp) => tp.state === "found" || tp.state === "formula";
  /** What the engine read in the text, and what each group does with it, as lines @param {any} doc flowbatch/1 @param {string} ion @param {(c: any) => void} choose */
  function reading(doc, ion, choose) {
    const tp = doc.tp, lines = [node("p", tp.state === "found" ? [tp.name, tp.formula].filter(Boolean).join(" · ") : I18N.t(READ[tp.state], { formula: tp.formula || "", reason: tp.reason || "" }))];
    if (tp.state === "ambiguous") {
      const list = node("div");
      for (const c of tp.candidates || []) list.append(button(c.name + " · " + c.formula, () => choose(c)));
      lines.push(list);
    }
    const groups = found(tp) ? doc.groups.filter((/** @type {any} */ g) => g.tp) : [];
    for (const g of groups) {
      const line = I18N.t(GROUP[g.tp.status], { mz: g.tp.expected_mz?.toFixed(4) || "", adduct: g.tp.adduct || ion });
      lines.push(node("p", (doc.groups.length > 1 ? g.group + " · " : "") + line));
    }
    return { lines, groups };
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

  /** @param {() => void} changed */
  function molecule(changed) {
    const box = node("fieldset"), host = node("div"), options = node("div"), said = node("div");
    const ion = document.createElement("select"), pick = node("label", I18N.t("flow.tp.ion"));
    const sure = document.createElement("input"), confirm = node("label");
    ion.add(new Option(I18N.t("flow.tp.ion.auto"), ""));
    for (const name of IONS) ion.add(new Option(name, name));
    pick.append(ion);
    sure.type = "checkbox";
    confirm.className = "flow-check";
    confirm.append(sure, node("span", I18N.t("flow.tp.confirm")));
    options.append(pick, confirm);
    said.className = "flow-tp-said";
    said.setAttribute("role", "status");
    box.append(node("legend", I18N.t("flow.tp.title")), node("p", I18N.t("flow.tp.why")), host, options, said);
    /** @type {HTMLInputElement | null} */ let input = null;
    /** @type {any} */ let chosen = null;
    let text = "";
    const layout = () => { options.hidden = said.hidden = !text; };
    /** @param {string} typed @param {any} [record] */
    const take = (typed, record = null) => {
      if (typed === text && !record) return;
      text = typed;
      chosen = record;
      if (input) input.value = typed;
      said.replaceChildren();
      layout();
      changed();
    };
    box.oninput = e => { if (e.target === input) e.stopPropagation(); };   // a letter is not a molecule yet: the plan waits for the whole word
    layout();
    app("molecules-field.js").then(m => {
      input = m.field(host, {
        texts: { label: I18N.t("flow.tp.molecule"), placeholder: I18N.t("flow.tp.placeholder"), none: I18N.t("flow.tp.no.match"), count: (/** @type {number} */ n) => I18N.t("flow.tp.matches", { n }) },
        manage: null, onPick: (/** @type {any} */ r) => take(r.name, r),
      }).input;
      if (input) input.value = text;
      const typed = () => { if (input) take(input.value.trim()); };
      input?.addEventListener("change", typed);
      input?.addEventListener("keydown", e => {
        if (e.key !== "Enter" || input?.getAttribute("aria-expanded") === "true") return;
        typed();   // the box takes the Enter while it searches; Escape stops that search, so its list does not open over the answer
        input?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
      });
    }).catch(() => { host.textContent = I18N.t("flow.tp.unavailable"); });

    /** the TP option of the request, or nothing without a molecule */
    const ask = async () => text ? asked(text, chosen, ion.value, sure.checked) : undefined;

    /** What the engine read, and what each group does with it. Returns the line of the card.
     * @param {any} doc flowbatch/1 */
    function show(doc) {
      const tp = doc.tp;
      if (!text || !tp) return "";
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
    /** the choices, for the next visit on the same files */
    const keep = () => ({ text, chosen, ion: ion.value, sure: sure.checked });
    /** @param {any} was what `keep` gave */
    function restore(was) {
      ({ text, chosen } = was);
      ion.value = was.ion;
      sure.checked = was.sure;
      if (input) input.value = text;
      layout();
    }
    return { box, ask, show, keep, restore, reset() { ion.value = ""; sure.checked = false; text = ""; chosen = null; if (input) input.value = ""; said.replaceChildren(); layout(); } };
  }
  U.molecule = molecule;
})();
