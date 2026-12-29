// @ts-check
// The m/z tolerance of the Flow page, asked once: the same value goes to the steps that find the signals, align them and fill the gaps, each as a `--set` line. A step that has a value of its own
// (typed in Advanced) keeps it, and its field stays in the form.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** The parameter of each step: in ppm for accurate masses, in Da at unit resolution, where the detection has none. @type {Record<string, Record<string, string>>} */
  const NAMES = {
    ppm: { "features.detect": "mz_tol", "features.align": "ppm", "features.gapfill": "ppm" },
    Da: { "features.align": "tol_da", "features.gapfill": "tol_da" },
  };
  const LIMITS = { ppm: [1, 100], Da: [.05, 1] };

  /** @param {any} F @param {any[]} known the steps of the registry @param {Map<string, string>} sets @param {() => void} changed */
  function field(F, known, sets, changed) {
    const box = node("div"), line = node("div"), label = node("label", I18N.t("flow.tolerance")), input = document.createElement("input"), unit = node("span"), byId = new Map(known.map(s => [s.id, s]));
    /** the names of the lines this field writes, the one of the detection first */ let keys = /** @type {string[]} */ ([]);
    box.className = "flow-rows flow-one-row";
    box.hidden = true;      // until there is a plan whose steps can take the value
    input.type = "number"; input.step = "any"; input.id = "flow-tolerance";
    label.htmlFor = input.id;
    unit.id = "flow-tolerance-unit";
    input.setAttribute("aria-describedby", unit.id);
    line.append(label, input, unit);
    box.append(line);
    box.oninput = (/** @type {Event} */ e) => e.stopPropagation();      // a change asks for the plan, once the value is whole
    /** The value two steps or more share: a single one was typed for its step. */
    const shared = () => keys.map(k => sets.get(k)).find((v, i, all) => v != null && all.indexOf(v) !== i);
    /** The lines that are this field's to write. */
    const mine = () => { const v = shared(); return keys.filter(k => !sets.has(k) || sets.get(k) === v); };
    input.onchange = () => {
      if (!input.reportValidity()) return;
      for (const k of mine()) if (input.value) sets.set(k, String(input.valueAsNumber)); else sets.delete(k);
      changed();
    };
    return {
      box,
      /** @param {any} doc flowbatch/1 @param {any[]} plans */
      show(doc, plans) {
        const own = new Set(doc.groups.filter((/** @type {any} */ g) => g.own_plan).map((/** @type {any} */ g) => g.group)), mz = plans.filter(p => !own.has(p.id) && p.plan.steps.some((/** @type {any} */ s) => s.step.startsWith("features.detect@")));
        const kinds = new Set(mz.map(p => F.inDa(p.plan, byId) ? "Da" : "ppm")), kind = /** @type {"ppm" | "Da"} */ (kinds.has("ppm") ? "ppm" : "Da"), two = kinds.size > 1;
        box.hidden = !mz.length;
        const steps = mz[0]?.plan.steps.map((/** @type {any} */ s) => ({ s, name: NAMES[kind][s.step.split("@")[0]] })).filter((/** @type {any} */ x) => x.name) || [];
        keys = two ? [] : steps.map((/** @type {any} */ x) => x.s.id + "." + x.name);
        const open = !two && mine().length > 0;
        input.disabled = !open;
        unit.textContent = kind;
        [input.min, input.max] = LIMITS[kind].map(String);
        const first = steps[0], given = first && { ...first.s.preset ? F.effective(first.s, byId.get(first.s.step.split("@")[0])).preset?.params : {}, ...first.s.params }[first.name];      // what the plan writes itself
        input.placeholder = String(given ?? I18N.t("flow.tolerance.measured"));
        if (document.activeElement !== input) input.value = shared() ?? "";
        line.title = I18N.t(two ? "flow.tolerance.two" : open ? "flow.tolerance.tip" : "flow.tolerance.own");
      },
      /** Whether this field stands for the one of a form. @param {string} key */
      hides: key => keys.includes(key) && mine().includes(key),
      /** Whether a line repeats the value of an earlier step. @param {string} key */
      repeats: key => keys.indexOf(key) > 0 && mine().includes(key),
    };
  }
  U.tolerance = field;
})();
