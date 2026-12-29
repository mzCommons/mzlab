// @ts-check
// The conditions of a study without times. Before the run: the condition of each treated file, proposed by the engine from the names until the user confirms or changes it (`cnd.conditions`,
// flow/auto_conditions.rs). After the run: in which conditions each signal is, and whether their controls show it too (conditions/1, `table.conditions`). Every verdict is the engine's.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.conditions.${key}`, params);
  /** @typedef {{ name: string, treated: string[], controls: string[] }} Condition */

  /** The conditions with their files, closed at first. @param {Condition[]} all @param {boolean} proposed from the names, not confirmed @param {...Node} more */
  function list(all, proposed, ...more) {
    const box = node("details"), items = node("ul");
    box.className = "flow-conditions";
    box.append(node("summary", t(all.length === 1 ? "one" : "count", { n: all.length }) + (proposed ? ", " + t("proposed") : "")), items, ...more);
    for (const c of all) items.append(node("li", (c.name || t("treated")) + ": " + c.treated.join(", ") + ". " + (c.controls.length ? t(c.blank ? "blank" : "control", { files: c.controls.join(", ") }) : I18N.t("flow.conditions.control.none"))));
    return box;
  }

  // ---- before the run
  const bare = (/** @type {string} */ name) => name.replace(/\.mzml$/i, "");
  /** the name of a file in a `--set` line, as `pattern` of auto_conditions.rs writes it @param {string} name */
  const written = name => name.trim().replace(/[,;=*]/g, "?");
  /** Whether a name of a line, with * and ?, is this file. @param {string} said @param {string} file */
  const names = (said, file) => new RegExp("^" + bare(said.trim()).replace(/[.+^${}()|[\]\\]/g, "\\$&").replace(/\*/g, ".*").replace(/\?/g, ".") + "$", "i").test(bare(file));
  /** The conditions of a plan: of its parameters, else the series of the samples. @param {any} p a plan with its samples @returns {{ all: Condition[], proposed: boolean, controls: string } | null} */
  function planned(p) {
    const step = p.plan?.steps?.find((/** @type {any} */ s) => s.step.startsWith("table.conditions@"));
    if (!step) return null;
    const samples = (typeof p.samples === "string" ? JSON.parse(p.samples) : p.samples)?.samples || [], given = step.params?.conditions, controls = step.params?.controls || "";
    const control = (/** @type {any} */ s) => /^(t0|blank|dark)/i.test(s.kind || "") || controls.split(",").some((/** @type {string} */ c) => c && names(c, s.file));
    /** @type {Map<string, any[]>} */ const of = new Map();
    if (given) for (const part of given.split(";")) {
      const at = part.indexOf("="), said = part.slice(at + 1).split(",");
      of.set(part.slice(0, at).trim(), samples.filter((/** @type {any} */ s) => said.some((/** @type {string} */ n) => names(n, s.file))));
    } else for (const s of samples) if (!control(s)) of.set(s.series || "", samples.filter((/** @type {any} */ x) => (x.series || "") === (s.series || "")));
    const own = new Set([...of].flatMap(([name, mine]) => name ? mine : [])), shared = samples.filter((/** @type {any} */ s) => control(s) && !own.has(s)), kind = (/** @type {any} */ s) => String(s.kind).slice(0, 2);
    const all = [...of].map(([name, mine]) => {
      const held = mine.filter(control), more = shared.filter((/** @type {any} */ s) => !held.some(h => kind(h) === kind(s)));      // for each role its own controls, else the shared ones
      return { name, treated: mine.filter(s => !control(s)).map(s => s.file), controls: [...new Set([...held, ...more])].map(s => s.file), own: held.map(s => s.file) };
    });
    return { all, proposed: step.params?.proposed === true, controls };
  }

  /** The conditions in the Files step. @param {Map<string, string>} sets @param {() => void} changed */
  U.conditionFields = (sets, changed) => {
    const box = node("div"), fields = /** @type {Map<string, HTMLInputElement>} */ (new Map());
    /** what the plan says: the condition of each file, the controls a condition has of its own, and the files that are controls by their name */
    let of = new Map(), own = new Map(), controls = "";
    box.className = "flow-proposal";
    box.oninput = e => e.stopPropagation();
    /** Writes the conditions of all the files: a condition has the controls that its files had. */
    const write = () => {
      /** @type {Map<string, Set<string>>} */ const all = new Map();
      for (const [file, was] of of) {
        const name = (fields.get(file)?.value.trim() || was || t("treated")).replace(/[=;]/g, " ");
        const mine = all.get(name) || new Set();
        all.set(name, mine.add(file));
        for (const c of own.get(was) || []) mine.add(c);
      }
      sets.set("cnd.conditions", [...all].map(([name, files]) => name + "=" + [...files].map(written).join(",")).join(";"));
      if (controls) sets.set("cnd.controls", controls); else sets.delete("cnd.controls");
      changed();
    };
    return {
      box,
      /** The field of one file. @param {string} file */
      field(file) {
        const input = document.createElement("input");
        input.type = "text";
        input.autocomplete = "off";
        input.hidden = true;
        input.className = "flow-condition";
        input.dataset.col = "flow-condition";      // walked like a column (campi.js)
        input.placeholder = t("field");
        input.setAttribute("aria-label", t("of", { file }));
        input.onchange = write;
        fields.set(file, input);
        return input;
      },
      /** @param {any} _ @param {any[]} plans */
      show(_, plans) {
        const found = plans.map(planned).filter(Boolean), proposed = found.some(f => f?.proposed), said = [];
        of = new Map(); own = new Map(); controls = [...new Set(found.map(f => f?.controls).filter(Boolean))].join(",");
        for (const f of found) for (const c of /** @type {any} */ (f).all) {
          for (const file of c.treated) of.set(file, c.name);
          own.set(c.name, [...own.get(c.name) || [], ...c.own]);
          const same = said.find(x => x.name === c.name);
          if (same) { same.treated.push(...c.treated); same.controls = [...new Set([...same.controls, ...c.controls])]; } else said.push({ ...c });
        }
        for (const [file, input] of fields) {
          input.hidden = !of.has(file);
          input.classList.toggle("flow-proposed", proposed);
          if (input !== document.activeElement || input.value === input.dataset.shown) input.value = of.get(file) || "";
          input.dataset.shown = of.get(file) || "";
        }
        const was = box.querySelector("details")?.open || false, held = box.contains(document.activeElement), confirm = proposed && U.button(t("confirm"), write);
        if (confirm) confirm.title = I18N.t("flow.conditions.confirm.tip");
        box.replaceChildren(...(said.length ? [list(said, proposed)] : []), ...(confirm ? [confirm] : []));
        const now = box.querySelector("details");
        if (now) now.open = was;
        if (held) (confirm || now?.querySelector("summary"))?.focus();      // the button went with the press
      },
    };
  };

  // ---- after the run
  /** The words of a state. @type {Record<string, string>} */
  const STATE = { treated_only: "only", present: "found", in_control: "in", control_not_measured: "unchecked", absent: "absent", not_measured: "missing" };
  const HERE = ["treated_only", "present", "in_control", "control_not_measured"], EACH = 16, HIGH = 24;
  /** What the run says of the conditions of a row. @param {any[]} files of the group @param {any[]} rows of the table, in its order */
  function found(files, rows) {
    const doc = JSON.parse(files.find(f => /\.json$/.test(f.name) && f.text.startsWith('{"schema":"conditions/1"'))?.text || "null"), of = new Map();
    // the file has a line for each row of the table it read, in its order; the products of a molecule are another table, matched by m/z and RT
    for (const [i, row] of doc ? rows.entries() : []) {
      const is = (/** @type {any} */ r) => r && U.rows.same({ mz: r.mz, rt: r.rt_min }, row), one = is(doc.rows[i]) ? doc.rows[i] : doc.rows.find(is);
      if (one) of.set(row, { only: one.treated_only === true, cells: one.cells.map((/** @type {any} */ c, /** @type {number} */ k) => ({ ...c, name: doc.conditions[k].name || t("treated"), blank: !!doc.conditions[k].blank })) });
    }
    return { doc, of: (/** @type {any} */ row) => of.get(row) };
  }
  /** The word of a key, said of the blank when the controls are blanks. @param {string} key @param {any} c @param {any} [params] */
  const about_ = (key, c, params) => t(c.blank ? key + ".blank" : key, params);
  const state = (/** @type {any} */ c) => c.state === "in_control" ? about_("state.in", c) : t("state." + STATE[c.state]);
  /** one condition in words: the state, the mean area, the files and the ratio to the control @param {any} c */
  const detail = c => [c.name + ": " + (c.state === "treated_only" && c.ratio != null ? about_("above", c) : state(c)), c.mean > 0 && t("area", { v: I18N.sciE(c.mean), k: c.n_found, n: c.n }),
    c.ratio != null ? about_("ratio", c, { v: c.ratio.toPrecision(3) }) : c.control === 0 && HERE.includes(c.state) && about_("ratio.none", c)].filter(Boolean).join("\n");
  const here = (/** @type {any} */ x) => x.cells.filter((/** @type {any} */ c) => HERE.includes(c.state));
  /** The conditions a row is in, each with its ratio to the control. @param {any} x of `found` */
  const words = x => here(x).map((/** @type {any} */ c) => c.name + " (" + (c.ratio != null ? about_("ratio", c, { v: c.ratio.toPrecision(3) }) : state(c)) + ")").join(", ");
  /** @param {string} tag @param {Record<string, string | number>} at */
  function mark(tag, at) {
    const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
    for (const [k, v] of Object.entries(at)) el.setAttribute(k, String(v));
    return el;
  }
  /** The mark of a state: full = in the treated files, ring with a bar = the control has it too, small ring = not found, dashed = not measured. @param {string} state @param {number} x */
  function sign(state, x) {
    const full = state === "treated_only" || state === "present", dot = mark("circle", { cx: x, cy: HIGH / 2, r: state === "absent" ? 2.5 : 5 });
    dot.setAttribute("class", full ? "on" : /not_measured/.test(state) ? "dashed" : "off");
    return state === "in_control" ? [dot, mark("path", { d: `M${x - 5} ${HIGH / 2}h10` })] : state === "control_not_measured" ? [dot, mark("path", { d: `M${x} ${HIGH / 2}h.01`, class: "dot" })] : [dot];
  }
  /** One mark for each condition, with the area and the ratio on demand. @param {any} x of `found` */
  function marks(x) {
    const wide = EACH * x.cells.length, svg = mark("svg", { width: wide, height: HIGH, viewBox: `0 0 ${wide} ${HIGH}`, role: "img", class: "flow-marks", "aria-label": words(x) || I18N.t("flow.conditions.state.absent") });
    for (const [i, c] of x.cells.entries()) svg.append(...sign(c.state, EACH * (i + .5)));
    U.course.inspect(svg, x.cells, "", (/** @type {any} */ c) => (x.cells.indexOf(c) + .5) / x.cells.length, false, detail);
    return svg;
  }
  /** The column of the table. @param {any} all of `found` @returns {{ head: HTMLElement, cell: (row: any) => HTMLElement }[]} */
  function columns(all) {
    if (!all.doc) return [];
    return [{ head: Object.assign(node("th", t("title")), { title: I18N.t("flow.conditions.title.tip") }), cell: row => {
      const cell = node("td"), x = all.of(row);
      if (!x) return cell;
      const on = here(x);
      cell.append(marks(x));
      if (on.length) cell.append(node("small", on.length > 2 ? t("some", { k: on.length, n: x.cells.length }) : on.map((/** @type {any} */ c) => c.name).join(", ")));
      return cell;
    } }];
  }
  /** The tabs of the table: the word and the rows of each. */
  const TABS = [[t("tab"), (/** @type {any} */ x) => !!x?.only]];
  /** The conditions of the run with the meaning of the marks, over the table; nothing without them. @param {{ doc: any }} all of `found` */
  function about({ doc }) {
    if (!doc) return "";
    const key = node("p");
    for (const state of Object.keys(STATE).filter(s => doc.conditions.some((/** @type {any} */ c) => c.counts[s]))) {
      const one = node("span"), svg = mark("svg", { width: EACH, height: HIGH, class: "flow-marks", "aria-hidden": "true" });
      svg.append(...sign(state, EACH / 2));
      const blank = doc.conditions.every((/** @type {any} */ c) => c.blank || !c.controls.length);
      one.append(svg, state === "treated_only" ? about_("only", { blank }, { v: doc.params.factor }) : state === "in_control" ? about_("state.in", { blank }) : t("state." + STATE[state]));
      key.append(one);
    }
    key.className = "flow-key";
    return list(doc.conditions, doc.params.proposed, key);
  }
  U.conditions = { found, columns, words, TABS, about };
})();
