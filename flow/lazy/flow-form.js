// @ts-check
// Flow (administrator mode): the form of one step, generated from its descriptor (step and algorithm parameters, with label, unit, limits and default; the sentence that
// says what a field does is behind its «ⓘ», F.tip), plus the choice of algorithm and preset. The file keeps only what differs from the default (F.setParam). A field is committed on `change`, never on every key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  // the values of an enum are codes in the descriptor; these are the words shown
  /** @type {Record<string, Record<string, string>>} */
  const WORDS = { polarity: { "1": "positive", "-1": "negative", "0": "all scans" }, series: { both: "CH2 and CF2", all: "every common unit" }, unit: { all: "every common unit" } };

  /** the «ⓘ» of a field and its note: a click (or Enter) opens the note under the field, Esc, a second click or the focus elsewhere close it; the field points to the note (aria-describedby)
   * @param {any} field the control the note describes @param {string} label the name of the field @param {string} text one sentence @param {string} id unique id of the note
   * @returns {{ btn: any, note: any }} */
  F.tip = (field, label, text, id) => {
    const { el } = F, note = el("span", { class: "fl-tipnote", id, role: "note", hidden: true, text });
    const btn = el("button", { type: "button", class: "fl-b fl-tip", "aria-label": `About ${label}`, "aria-expanded": "false", "aria-controls": id }, "ⓘ");
    if (field) field.setAttribute("aria-describedby", id);
    const shut = () => {
      note.hidden = true; btn.setAttribute("aria-expanded", "false");
      document.removeEventListener("keydown", onKey, true); document.removeEventListener("pointerdown", onAway, true); document.removeEventListener("focusin", onAway, true);
    };
    /** @param {KeyboardEvent} e */
    function onKey(e) { if (e.key === "Escape") { shut(); btn.focus(); } }
    /** @param {Event} e */
    function onAway(e) { if (!btn.contains(/** @type {Node} */ (e.target)) && !note.contains(/** @type {Node} */ (e.target))) shut(); }
    btn.addEventListener("click", () => {
      if (!note.hidden) return shut();
      note.hidden = false; btn.setAttribute("aria-expanded", "true");
      document.addEventListener("keydown", onKey, true); document.addEventListener("pointerdown", onAway, true); document.addEventListener("focusin", onAway, true);
    });
    return { btn, note };
  };

  /** The page can show the form of one instance in three places at the same time: the cards, the panel of a step and the simple page. An id that repeats takes the name away from every field
   * but the first, so a place marks its ids and what points to them. `data-fk`, which finds a field inside its own place, stays the same. @param {any} box @param {string} place */
  F.ownIds = (box, place) => {
    for (const a of ["id", "for", "aria-describedby", "aria-controls"]) for (const n of box.querySelectorAll(`[${a}^="fl-"]`)) n.setAttribute(a, `${n.getAttribute(a)}-${place}`);
    return box;
  };

  /** a value of a parameter in words @param {string} name @param {any} v @returns {string} */
  F.wordOf = (name, v) => (WORDS[name] || {})[String(v)] || String(v);
  /** @param {any} p @param {string} name @param {any} cur @param {(v: any) => void} set @param {string} id */
  const control = (p, name, cur, set, id) => {
    const { el } = F;
    if (p.enum) {
      return el("select", { id, "data-fk": id, onchange: (/** @type {any} */ e) => set(p.enum[+e.target.value]) },
        ...p.enum.map((/** @type {any} */ v, /** @type {number} */ k) => el("option", { value: k, selected: v === cur, text: F.wordOf(name, v) })));
    }
    if (p.type === "boolean") return el("input", { type: "checkbox", id, "data-fk": id, checked: !!cur, onchange: (/** @type {any} */ e) => set(e.target.checked) });
    if (p.type === "array") {
      const pair = (/** @type {any} */ v) => Array.isArray(v) ? v : ["", ""];
      const box = el("span", { class: "fl-meta", id }), n = pair(cur).map((/** @type {any} */ x, /** @type {number} */ k) => el("input", { type: "number", step: "any", value: x, "aria-label": `${p.title} ${k ? "to" : "from"}`, "data-fk": id + k }));
      for (const i of n) i.addEventListener("change", () => { const v = n.map((/** @type {any} */ x) => x.value === "" ? NaN : +x.value); set(v.some(Number.isNaN) ? null : v); });
      box.append(...n); return box;
    }
    if (p["x-liste"] === "unit") {
      const f = /** @type {any} */ (window).KMDCALC.field(cur || "", p.examples.filter((/** @type {string} */ x) => /^[a-z]/.test(x)).map((/** @type {string} */ x) => [x, F.wordOf(name, x)]), { unit: p.title, formula: `${p.title}, formula`, other: "Other formula" }, () => set(f.get()));
      f.select.id = id; f.select.dataset.fk = id; f.input.dataset.fk = id + "-formula"; f.box.classList.add("fl-meta");
      return f.box;
    }
    if (p["x-liste"] && F.listeEditor) { const ed = F.listeEditor(p, cur, set, id); if (ed) return ed; }
    const num = p.type === "number" || p.type === "integer";
    return el("input", {
      type: num ? "number" : "text", id, "data-fk": id, value: cur ?? "", step: p.type === "integer" ? 1 : "any", min: p.minimum, max: p.maximum,
      placeholder: p["x-estimate"] ? "from the files" : "", onchange: (/** @type {any} */ e) => { const t = e.target.value; set(t === "" ? null : num ? +t : t); },
    });
  };

  /** the columns of the plan's sample lists a `table.covariate` setting may name, as a list under its field; null when there is nothing to offer
   * @param {string} name the parameter @param {string} id */
  const columnList = (name, id) => {
    const cols = (F.sampleLists ? F.sampleLists() : []).flatMap((/** @type {any} */ d) => (d && d.columns) || []);
    const own = name === "variable" ? cols.filter((/** @type {any} */ c) => c.kind === "number") : cols;
    const names = [...new Set([...(name === "variable" ? ["concentration"] : ["reactor_id", "sample_id"]), ...own.map((/** @type {any} */ c) => c.name)])];
    return F.el("datalist", { id }, ...names.map((/** @type {string} */ value) => F.el("option", { value })));
  };

  /** the fields of a list of [name, schema] @param {any} inst @param {any} step @param {[string, any][]} entries @param {() => void} done @param {string} prefix @param {{ edited: (name: string) => boolean, reset: (name: string) => void, first?: string[] }} [own] */
  const fields = (inst, step, entries, done, prefix, own) => {
    const { el } = F, defaults = F.defaults(inst, step), rows = [];
    const named = inst.preset ? F.effective(inst, step).preset?.params || {} : {};   // the values of a preset the plan names are written; those of the default preset are not
    for (const [name, p] of entries) {
      const id = `fl-${prefix}-${inst.id}-${name}`, explicit = inst.params && name in inst.params;
      // a value the program measures in the files when the plan runs: the field is empty, because the default is not the value of the run
      const measured = p["x-estimate"] && !explicit && !(name in named), cur = explicit ? inst.params[name] : measured ? null : defaults[name];
      const set = (/** @type {any} */ v) => {
        if (p["x-estimate"] && v != null) { inst.params = { ...inst.params, [name]: v }; F.byUser(inst, name); }   // also when it equals the default: left out, it would be measured
        else F.setParam(inst, step, name, v);
        done();
      };
      const shown = p["x-label"] || p.title, unit = p["x-unit"] ? ` (${p["x-unit"]})` : "", text = shown.endsWith(unit) ? shown : shown + unit;
      const label = el("label", { for: p.type === "array" ? undefined : id, text });
      const reset = (own ? own.edited(name) : explicit) ? F.btn("reset", `Back to default: ${shown}`, () => (own ? own.reset(name) : set(null))) : el("span");
      const ctl = control(p, name, cur, set, id);
      const list = step.id === "table.covariate" && (name === "variable" || name === "unit") ? columnList(name, `${id}-columns`) : null;
      if (list) ctl.setAttribute("list", list.id);
      const tipText = [p["x-tip"] || p.description, measured && "If you leave it empty, it is measured in your files when the plan runs."].filter(Boolean).join(" ");
      const tip = tipText ? F.tip(ctl, shown, tipText, `${id}-tip`) : null;
      const est = measured && !own?.first && defaults[name] !== undefined ? el("span", { class: "flx-est" }, F.btn("ok", `Use fixed value for ${shown}`, () => set(defaults[name]), `Use fixed ${defaults[name]}`)) : null;
      rows.push(label, el("span", { class: "fl-meta" }, ctl, list, tip && tip.btn, est, reset));
      if (tip) rows.push(tip.note);
    }
    return rows;
  };

  /** the m/z tolerances in ppm: the engine refuses them when the plan reads the m/z in Da, and takes `tol_da` @type {Record<string, string[]>} */
  const PPM = { "features.detect": ["mz_tol"], "features.align": ["ppm", "max_ppm_span"], "features.gapfill": ["ppm"], "features.ms2_link": ["tol_ppm"] };
  /** whether the plan reads the m/z in Da, as the presets for unit resolution do @param {any} plan @param {Map<string, any>} byId the steps of the registry */
  F.inDa = (plan, byId) => plan.steps.some((/** @type {any} */ inst) => {
    const step = inst.step.startsWith("features.detect@") && byId.get("features.detect");
    return step && { ...F.defaults(inst, step), ...inst.params }.axis === "Da";
  });
  /** the parameters of a form, the main ones and those under «More». In Da a tolerance in ppm is shown only when it was written, so that it can be taken away. @param {any} inst @param {any} step @param {any} algorithm @param {boolean} da @param {(name: string) => boolean} [hides] @param {string[]} [first] */
  const split = (inst, step, algorithm, da, hides = (/** @type {string} */ _) => false, /** @type {string[] | undefined} */ first) => {
    const ppm = da && PPM[step.id] || [], all = F.declared(step, algorithm).filter((/** @type {any} */ [name]) => !hides(name) && (!ppm.includes(name) || inst.params?.[name] != null));
    if (first) return { main: first.flatMap(n => all.filter((/** @type {any} */ [name]) => name === n)), more: all.filter((/** @type {any} */ [name]) => !first.includes(name)) };
    const later = (/** @type {any} */ [name, p]) => p["x-advanced"] && !(da && name === "tol_da");
    return { main: all.filter((/** @type {any} */ x) => !later(x)), more: all.filter(later) };
  };

  /** the form of an instance: algorithm, preset, parameters (the advanced ones under «More») @param {any} inst @param {any} step @param {() => void} done called after each change
   * @param {{ edited: (name: string) => boolean, reset: (name: string) => void, hides?: (name: string) => boolean, first?: string[] }} [own] for a plan the engine wrote, where a written value is not always an edit of the user; `hides`: the page asks for it elsewhere; `first`: the only parameters in view, everything else is under «More»
   * @param {boolean} [da] the plan reads the m/z in Da (F.inDa) @param {string} [place] the place that shows the form, when it is not the cards (F.ownIds) */
  F.form = (inst, step, done, own, da = false, place = "") => {
    const { el } = F, e = F.effective(inst, step), whole = el("div", { class: "fl-form" }), adv = el("div", { class: "fl-form" }), box = own?.first ? adv : whole;
    if (step.algorithms && step.algorithms.length) {
      const id = `fl-alg-${inst.id}`;
      const sel = el("select", { id, "data-fk": id, onchange: (/** @type {any} */ ev) => { F.setAlgorithm(inst, step, ev.target.value || null); done(); } },
        ...step.algorithms.map((/** @type {any} */ a) => el("option", { value: a.id, selected: !!e.algorithm && a.id === e.algorithm.id, text: a.title + (a.status === "planned" ? " (planned)" : "") })));
      const tip = e.algorithm && e.algorithm.doc ? F.tip(sel, "Algorithm", e.algorithm.doc, `${id}-tip`) : null;
      box.append(el("label", { for: id, text: "Algorithm" }), el("span", { class: "fl-meta" }, sel, tip && tip.btn));
      if (tip) box.append(tip.note);          // the note keeps to column 2 by itself (grid-column:2); a spacer would stay when the note is hidden and shift every row after it
    }
    if (F.msnMolecule && inst.step.startsWith("spectra.msn_graph@")) box.append(F.msnMolecule(inst, step, done));
    // the regulatory lists ticked in the Library window (libreria-normative.js keeps them as `lists` and `include`) become this step's own parameters
    if (/^(screen\.suspects|annot\.regulatory)@/.test(inst.step)) box.append(el("span"), F.btn("ok", "Use regulatory lists ticked in Library window", () => {
      let sel = null; try { sel = JSON.parse(localStorage.getItem("mzlab.normative.sel") || "null"); } catch (_) { /* no storage */ }
      if (!sel || !sel.lists) return;
      F.setParam(inst, step, "lists", sel.lists); F.setParam(inst, step, "include", sel.include || null); done();
    }, "Use Library lists"));
    const presets = F.presetList(step);
    if (presets.length) {
      const id = `fl-pre-${inst.id}`;
      box.append(el("label", { for: id, text: "Preset" }), el("select", { id, "data-fk": id, onchange: (/** @type {any} */ ev) => { F.setPreset(inst, ev.target.value || null); done(); } },
        el("option", { value: "", text: "none" }), ...presets.map((/** @type {any} */ p) => el("option", { value: p.id, selected: !!e.preset && p.id === e.preset.id, text: p.title }))));
    }
    const { main, more } = split(inst, step, e.algorithm, da, own?.hides, own?.first);
    whole.append(...fields(inst, step, main, done, "p", own));
    if (more.length) {
      adv.append(...fields(inst, step, more, done, "m", own));
      const open = more.some((/** @type {any} */ x) => (own ? own.edited(x[0]) : inst.params && x[0] in inst.params)) || !!own?.first && ["algorithm", "preset"].some(own.edited);
      whole.append(el("details", { style: "grid-column:1/-1", open, "data-more": inst.id }, el("summary", { text: own?.first ? "More" : `More (${more.length})` }), adv));
    }
    return place ? F.ownIds(whole, place) : whole;
  };
})();
