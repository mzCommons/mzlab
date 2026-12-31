// @ts-check
// The row of steps of the Flow page: a tab list, one card per step, one panel below. A card says what its step will do and, after the run, what it found.
// The settings are the forms of the canvas (F.form) on the plan the engine made; an edit becomes a `--set` line, so the engine still makes and checks every plan.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** @type {Record<string, string>} */
  const NAMES = {
    files: "flow.step.files", find: "flow.step.find", align: "flow.step.align", identify: "flow.step.identify", export: "flow.step.export",
  };
  const STEPS = Object.keys(NAMES);
  /** What the user sets most often in the detection: the rest of its parameters is under «More». */
  const FIND = ["floor", "peak_width_s", "min_width", "min_height"];
  /** the step a panel is about; the others of the plan wait under «Other steps» */
  const MAIN = /^(features\.(detect|mrm|align)|table\.match)/;
  /** @type {Record<string, string>} */
  const PRESETS = { auto: "flow.start.automatic", q1: "flow.start.qqq.q1.epi", mrm: "flow.start.mrm.srm", hrms: "flow.start.hrms.ms1.dda", dia: "flow.start.dia" };
  /** Why the engine leaves a file out (flow/auto.rs, flow/batch_own.rs). @type {Record<string, string>} */
  const LEFT = {
    not_lc_ms: "flow.left.kind", unknown_polarity: "flow.left.polarity", unknown_resolution: "flow.left.resolution", no_preset: "flow.left.resolution", other_method: "flow.left.method",
    unknown_acquisition: "flow.left.kind", preset_mismatch: "flow.left.preset", duplicate: "flow.left.copy", duplicate_name: "flow.left.name", not_in_plan: "flow.left.plan", unreadable: "flow.left.unreadable",
  };
  /** @type {Record<string, string>} */
  const ENDED = {
    complete: "flow.state.complete", partial: "flow.state.partial", stopped: "flow.state.stopped", failed: "flow.state.failed", invalid: "flow.state.failed", error: "flow.state.failed",
    done: "flow.state.done", "not processed": "flow.state.skipped", planned: "flow.state.skipped",
  };
  /** The words of the page for the codes of the engine. A code it does not know shows as it is. */
  const say = {
    preset: (/** @type {string} */ id) => PRESETS[id] ? I18N.t(PRESETS[id]) : id,
    role: (/** @type {string} */ role) => role === "t0" ? I18N.t("flow.role.start") : ["sample", "blank", "dark", "infusion", "std", "qc"].includes(role) ? I18N.t("export.int.role." + role) : role,
    state: (/** @type {string} */ state) => ENDED[state] ? I18N.t(ENDED[state]) : state,
    /** @param {any} f a file of `left_out` @param {string} preset the one asked for: with `auto` no other preset can take the file */
    left: (f, preset) => {
      const key = f.reason === "preset_mismatch" && preset === "auto" ? "flow.left.preset.none" : f.reason === "unreadable" && f.detail ? "flow.left.unreadable.why" : LEFT[f.reason];
      return I18N.t("flow.left.out", { file: f.file, why: key ? I18N.t(key, { other: f.detail || "?" }) : f.reason });
    },
    /** The polarity a plan detects with: the one of its files, or the answer of the user for files that declare none. @param {any} plan @returns {number | undefined} */
    polarity: plan => plan?.plan.steps.find((/** @type {any} */ s) => s.step.startsWith("features.detect@"))?.params?.polarity,
    /** Two groups that differ only by the polarity take it in their name. @param {any} doc flowbatch/1 @param {any[]} plans */
    signs(doc, plans) {
      const of = new Map(doc.groups.map((/** @type {any} */ g) => [g, say.polarity(plans.find(p => p.id === g.group))]));
      for (const p of doc.pairs || []) for (const g of doc.groups) if (g.group === p.positive || g.group === p.negative) of.set(g, g.group === p.positive ? 1 : -1);
      for (const [g, sign] of of) if (sign && [...of].some(([x, other]) => x.preset === g.preset && other === -sign)) g.sign = sign > 0 ? "positive" : "negative";
    },
    /** The name of a group: its preset and its polarity, with its number only when another group has the same name. @param {any} g @param {any[]} all */
    group(g, all) {
      const name = (/** @type {any} */ x) => [x.preset && say.preset(x.preset), x.sign && I18N.t("flow.file." + x.sign)].filter(Boolean).join(", "), own = name(g);
      return all.length < 2 || (own && all.filter(x => name(x) === own).length < 2) ? own : [I18N.t("flow.group", { n: String(g.group).replace(/^g(?=\d+$)/, "") }), own].filter(Boolean).join(", ");
    },
    /** What tells a group from the others during the run, in the fewest words: nothing, the polarity, or its name. @param {string} id @param {any[]} plans */
    side(id, plans) {
      if (plans.length < 2) return "";
      const all = plans.map(p => { const v = say.polarity(p); return { group: p.id, preset: p.preset, sign: v ? v > 0 ? "positive" : "negative" : "" }; }), g = all.find(x => x.group === id);
      if (!g) return "";
      return all.every(x => x.sign && (x === g || x.sign !== g.sign)) ? I18N.t(g.sign === "positive" ? "flow.group.positive" : "flow.group.negative") : say.group(g, all);
    },
    /** The engine says why it chose the preset. The files say the same, except for a DIA file read as MS1. @param {any} g */
    reason: g => /^\S+ at \S+ resolution$|^preset \S+ chosen$/.test(g.reason || "") ? "" : g.reason || "",
  };
  /** The note of the engine on a group that could be searched in a library and has none. @param {string} note */
  const unsearched = note => note.startsWith("no library given");
  /** What a run without a library lacks, and the way to choose one. @param {() => void} choose */
  function noLibrary(choose) {
    const line = node("p", I18N.t("flow.libs.without") + " ");
    line.append(U.button(I18N.t("flow.libs.choose"), choose));
    return line;
  }
  /** @param {string} one @param {string} many @param {number} n */
  const count = (one, many, n) => I18N.t(n === 1 ? one : many, { n });

  /** the step of the page a step of the plan belongs to @param {string} id */
  const stage = id => /** @type {any} */ (window).FLOW.stageOf(id);

  /** Why a card has no step: the MRM table aligns its own peaks, so «Align» has no step but does have a result. A key of the texts, and the one of the reason.
   * @param {string} id the card @param {any[]} steps the steps of the plans */
  const absent = (id, steps) => id === "align" && steps.some(s => /^features\.mrm(@|$)/.test(s.step)) ? ["flow.step.joined", "flow.step.joined.why"] : ["flow.step.none", ""];

  /** @param {boolean} [shut] no panel is open at first @param {boolean} [setup] the cards of the settings, which stack on a narrow container */
  function row(shut, setup) {
    const box = node("div"), list = node("div"), panels = new Map(), tabs = new Map(), waiting = new Map();
    list.className = "flow-steps";
    list.setAttribute("role", "tablist");
    list.setAttribute("aria-label", I18N.t("flow.step.list"));
    box.append(list);
    /** @param {string} id @param {boolean} [focus] */
    function open(id, focus) {
      for (const [k, tab] of tabs) {
        tab.setAttribute("aria-selected", String(k === id));
        tab.tabIndex = k === (id || STEPS[0]) ? 0 : -1;
        panels.get(k).hidden = k !== id;
      }
      if (focus) tabs.get(id).focus();
      it.onopen?.(id);
      for (const job of waiting.get(id) || []) void job();
      waiting.delete(id);
    }
    for (const id of STEPS) {
      const tab = node("button"), panel = node("div");
      tab.type = "button";
      tab.id = "flow-step-" + id;
      tab.setAttribute("role", "tab");
      tab.setAttribute("aria-controls", "flow-panel-" + id);
      tab.append(node("span", I18N.t(NAMES[id])), node("strong"), node("small"));
      tab.onclick = () => open(id);
      panel.id = "flow-panel-" + id;
      panel.className = "flow-panel";
      panel.setAttribute("role", "tabpanel");
      panel.setAttribute("aria-labelledby", tab.id);
      tabs.set(id, tab);
      panels.set(id, panel);
      list.append(tab);
      box.append(panel);
    }
    // The setup grid stacks by container width, independently of the viewport.
    if (setup) new ResizeObserver((_, observer) => {
      if (!list.isConnected) return observer.disconnect();
      const stacked = tabs.get(STEPS[0]).offsetTop !== tabs.get(STEPS[1]).offsetTop;
      list.setAttribute("aria-orientation", stacked ? "vertical" : "horizontal");
    }).observe(list);
    list.onkeydown = (/** @type {KeyboardEvent} */ e) => {
      const at = STEPS.findIndex(id => tabs.get(id) === document.activeElement);
      const vertical = list.getAttribute("aria-orientation") === "vertical";
      const next = vertical ? "ArrowDown" : "ArrowRight", previous = vertical ? "ArrowUp" : "ArrowLeft";
      const to = e.key === next ? at + 1 : e.key === previous ? at - 1 : e.key === "Home" ? 0 : e.key === "End" ? STEPS.length - 1 : -9;
      if (at < 0 || to === -9) return;
      e.preventDefault();
      open(STEPS[(to + STEPS.length) % STEPS.length], true);
    };
    /** @type {any} */ const it = {
      box, open, list,
      /** Whether the choice of a step is on its card, in the place of the value. @param {string} id @param {boolean} on */
      picked(id, on) { tabs.get(id).classList.toggle("picked", on); },
      panel: (/** @type {string} */ id) => panels.get(id),
      /** Work that waits for the first time a panel opens. @param {string} id @param {() => Promise<void>} job */
      whenOpen(id, job) { if (panels.get(id).hidden) waiting.set(id, [...waiting.get(id) || [], job]); else void job(); },
      /** @param {string} id @param {string} value @param {string} [note] */
      say(id, value, note = "") {
        const [, v, n] = tabs.get(id).children;
        v.textContent = value;
        n.textContent = note;
      },
    };
    open(shut ? "" : "files");
    return it;
  }

  /** the text of a value in a `--set` line; null for one that a line cannot hold @param {any} v */
  function word(v) {
    if (Array.isArray(v)) return v.length === 2 && v.every(x => typeof x === "number") ? v.join(",") : null;
    return v == null || typeof v === "object" ? null : String(v);
  }

  /** What an edit of a form changed, as `--set` lines kept by their name.
   * @param {any} F @param {any} step @param {any} was @param {any} now @param {Map<string, string>} sets @returns {boolean} false if a value needs the canvas */
  function record(F, step, was, now, sets) {
    let fits = true;
    for (const k of ["algorithm", "preset"]) {
      if (was[k] === now[k]) continue;
      const v = now[k] ?? step["default_" + k];
      if (v) sets.set(now.id + "." + k, v); else sets.delete(now.id + "." + k);
    }
    const a = was.params || {}, b = now.params || {}, defaults = F.defaults(now, step), measured = new Map(F.declared(step, F.effective(now, step).algorithm));
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) {
      if (JSON.stringify(a[k]) === JSON.stringify(b[k])) continue;
      const key = now.id + "." + k;
      if (b[k] == null && measured.get(k)?.["x-estimate"]) { sets.delete(key); continue; }   // the program measures it again: the default is not its value
      const v = b[k] ?? defaults[k], text = word(v);
      if (text !== null) sets.set(key, text);
      else if (v == null) sets.delete(key);   // automatic again
      else fits = false;
    }
    return fits;
  }

  /** The box of the forms of a panel. An edit counts at its `change`, not at every key: until then the field is marked and `forms` leaves it alone.
   * @param {any} view */
  function formBox(view) {
    const box = node("div");
    box.className = "flow-forms";
    box.addEventListener("input", (/** @type {any} */ e) => { e.stopPropagation(); e.target.dataset.typed = "1"; });
    box.addEventListener("change", (/** @type {any} */ e) => { delete e.target.dataset.typed; view.late = null; });      // the edit asks for new forms
    box.addEventListener("focusout", (/** @type {any} */ e) => { delete e.target.dataset.typed; const draw = view.late; view.late = null; if (draw) setTimeout(draw); });
    return box;
  }

  /** The forms of the plan in their panels. The first group that has a step shows it; an edit goes to every group.
   * @param {any} F @param {any[]} steps the registry @param {any} view @param {any[]} plans @param {Map<string, string>} sets @param {() => void} changed
   * @param {any} tolerance the field that asks for the m/z tolerance of every step (flow-button-tolerance.js) */
  function forms(F, steps, view, plans, sets, changed, tolerance) {
    // a field taken away with text in it gives no `change` in Firefox and Safari, and the text is lost: the new forms wait until the field is left
    view.late = null;
    if (view.box.contains(document.activeElement) && document.activeElement?.matches("[data-typed]")) { view.late = () => forms(F, steps, view, plans, sets, changed, tolerance); return; }
    // an edit draws the forms again: the focus stays on the same control, which can be the one after the field just left
    const controls = () => /** @type {HTMLElement[]} */ ([...view.box.querySelectorAll(".flow-forms :is(button,input,select,summary)")]);
    const seen = new Set(), at = controls().indexOf(/** @type {any} */ (document.activeElement));
    const more = new Set([...view.box.querySelectorAll("details[data-more][open]")].map(d => d.dataset.more));
    const open = new Set(["find", "align", "identify"].filter(id => view.panel(id).querySelector(".flow-rest[open]")));
    const hosts = Object.fromEntries(["find", "align", "identify"].map(id => {
      let host = view.panel(id).querySelector(".flow-forms");
      if (!host) { host = formBox(view); view.panel(id).append(host); }
      host.replaceChildren();
      if (plans.length > 1) host.append(node("p", I18N.t("flow.step.groups", { n: plans.length })));
      return [id, host];
    }));
    const byId = new Map(steps.map(s => [s.id, s]));
    for (const { plan } of plans) for (const inst of plan.steps) {
      const host = hosts[stage(inst.step)], step = steps.find(s => s.id === inst.step.split("@")[0]);
      if (!host || !step || seen.has(inst.id)) continue;
      seen.add(inst.id);
      if (!(step.algorithms || []).length && !Object.keys(step.params?.properties || {}).length) continue;
      const box = node("section"), was = structuredClone(inst), note = node("p");
      note.setAttribute("role", "status");
      box.append(node("h3", F.nameOf(inst.step.split("@")[0])[0]), F.form(inst, step, () => {
        note.textContent = record(F, step, was, inst, sets) ? "" : I18N.t("flow.step.canvas.only");
        if (!note.textContent) changed();
      }, {
        edited: (/** @type {string} */ name) => sets.has(inst.id + "." + name),
        hides: (/** @type {string} */ name) => tolerance.hides(inst.id + "." + name),
        first: step.id === "features.detect" ? FIND : undefined,
        reset: (/** @type {string} */ name) => { sets.delete(inst.id + "." + name); changed(); },   // automatic again: the engine writes its own value
      }, F.inDa(plan, byId), "page"), note);
      if (MAIN.test(inst.step)) { host.append(box); continue; }
      let rest = host.querySelector(".flow-rest");
      if (!rest) {
        rest = node("details");
        rest.className = "flow-rest";
        rest.open = open.has(stage(inst.step));
        rest.append(node("summary", I18N.t("flow.step.rest")));
        host.append(rest);
      }
      rest.append(box);
    }
    for (const host of Object.values(hosts)) { const rest = host.querySelector(".flow-rest"); if (rest) host.append(rest); }   // last, whatever the order of the plan
    for (const [id, host] of Object.entries(hosts)) {
      if (host.querySelector("section") || plans.length && id === "identify") continue;   // Identify has its libraries, which say what is missing
      const why = plans.length ? absent(id, plans.flatMap(p => p.plan.steps))[1] : "flow.canvas.card.why";
      if (why) host.append(node("p", I18N.t(why)));
    }
    for (const d of view.box.querySelectorAll("details[data-more]")) if (more.has(d.dataset.more)) d.open = true;
    if (at >= 0) controls()[at]?.focus();
  }

  /** What Identify looks for when asked: the step of the plan and its word on the card. */
  const CARD = [["formula.ms1@", "flow.formulas.card"], ["table.background@", "flow.traits.card.background"], ["table.halogen@", "flow.traits.card.halogen"], ["table.trend@", "flow.course.card.trend"], ["table.plausible@", "flow.course.card.odd"], ["screen.suspects@", "flow.suspects.card"]];
  /** How many settings of a step the user changed. @param {any[]} all the steps of the plans @param {Map<string, string>} sets @param {string} id the card @param {any} tolerance as in `forms` */
  function changed(all, sets, id, tolerance) {
    const ids = new Set(all.filter(s => stage(s.step) === id).map(s => s.id));
    return [...sets.keys()].filter(k => ids.has(k.split(".")[0]) && !tolerance.repeats(k)).length;
  }
  const edits = (/** @type {number} */ n) => count("flow.step.changed.one", "flow.step.changed", n);
  /** The cards before the run.
   * @param {any} view @param {any} preview @param {any[]} plans @param {Map<string, string>} sets @param {number} libraries @param {string} molecule
   * @param {Set<string>} own the groups that run the plan of the canvas @param {any} tolerance as in `forms` */
  function plan(view, preview, plans, sets, libraries, molecule, own, tolerance) {
    // a file with both polarities is in two groups
    const files = [...new Map(preview.doc.groups.flatMap((/** @type {any} */ g) => g.files).map((/** @type {any} */ f) => [f.file, f])).values()], roles = new Map();
    for (const f of files) roles.set(f.role, (roles.get(f.role) || 0) + 1);
    view.say("files", count("flow.step.count.one", "flow.step.count", files.length), [...roles].map(([role, n]) => n + " " + say.role(role)).join(", "));
    const all = plans.filter(p => !own.has(p.id)).flatMap(p => p.plan.steps), some = own.size ? I18N.t("flow.canvas.card") : "";
    if (own.size && !all.length) {
      for (const id of ["find", "align", "identify"]) view.say(id, some);
      view.say("export", I18N.t("flow.step.export.now"));
      return;
    }
    for (const id of ["find", "align"]) {
      const n = changed(all, sets, id, tolerance);
      view.say(id, !all.some(s => stage(s.step) === id) ? I18N.t(absent(id, all)[0]) : n ? edits(n) : I18N.t("flow.step.auto"), some);
    }
    view.say("identify", libraries ? count("flow.step.libraries.one", "flow.step.libraries", libraries) : I18N.t("flow.step.no.library"),
      [molecule, ...CARD.map(([step, word]) => all.some(s => s.step.startsWith(step)) && I18N.t(word)), all.some(s => s.step.startsWith(U.lists.STEP)) && I18N.t("flow.lists.card")].filter(Boolean).join(", "));
    view.say("export", I18N.t("flow.step.export.now"));
  }

  /** The engine calls a signal without a name "Unknown". @param {any} r a row of attrib/1 */
  const named = r => !!r.name && r.name !== "Unknown";

  /** The cards after the run, from the attribution tables of the groups.
   * @param {any} view @param {any} doc the batch @param {any[]} tables @param {number} outputs */
  function found(view, doc, tables, outputs) {
    const done = doc.groups.flatMap((/** @type {any} */ g) => g.files).filter((/** @type {any} */ f) => f.state === "done"), rows = tables.flatMap(t => t.rows), left = tables.reduce((n, t) => n + (t.leftOut || 0), 0);
    view.say("files", count("flow.step.count.one", "flow.step.count", new Set(done.map((/** @type {any} */ f) => f.file)).size));
    view.say("find", count("flow.step.signals.one", "flow.step.signals", rows.length));
    view.say("align", I18N.t("flow.step.everywhere", { n: rows.filter(r => r.files && r.detected === r.files).length }), left ? I18N.t("flow.rows.card", { n: left }) : "");
    const resolved = tables.filter(t => !t.parentMissing), proposed = resolved.some(t => t.proposed);
    const eligible = resolved.flatMap(t => t.rows);
    const searched = proposed || eligible.some(r => r.tp && r.tp !== "none"), products = eligible.filter(r => r.tp === "tp").length, returned = tables.reduce((n, t) => n + (t.returned || 0), 0);
    view.say("identify", I18N.t("flow.step.named", { n: rows.filter(named).length }), [doc.groups.some((/** @type {any} */ g) => g.notes?.some(unsearched)) && I18N.t("flow.step.no.library"), resolved.length < tables.length && I18N.t("flow.dig.parentMissing"), searched && (proposed ? I18N.t("flow.goal.card", { n: products }) : count("flow.tp.card.products.one", "flow.tp.card.products", products)), returned && I18N.t("flow.programs.card", { n: returned })].filter(Boolean).join(", "));
    view.say("export", I18N.t("flow.step.outputs", { n: outputs }));
  }
  /** What each step did, for the reader of the results: its algorithm and the values the plan states.
   * @param {any} F @param {any} view @param {any[]} plans */
  function used(F, view, plans) {
    for (const p of plans) for (const inst of p.plan.steps) {
      const id = stage(inst.step), line = node("p");
      if (id === "export") continue;
      const values = Object.entries(inst.params || {}).map(([k, v]) => k + " " + (word(v) ?? "…"));
      line.append(node("strong", F.nameOf?.(inst.step.split("@")[0])[0] || inst.step), document.createTextNode(" " + [inst.algorithm, ...values].filter(Boolean).join(", ")));
      view.panel(id).append(line);
    }
    for (const id of ["find", "align", "identify"]) if (!view.panel(id).childElementCount) view.panel(id).append(node("p", I18N.t(id === "identify" ? "flow.step.identify.none" : absent(id, plans.flatMap(p => p.plan.steps))[1])));
  }
  U.words = say;
  U.steps = { row, used, unsearched, noLibrary, forms, plan, changed, edits, found, named, record, stage, word, absent, names: NAMES };
})();
