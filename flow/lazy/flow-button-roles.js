// @ts-check
// The role and the time of a file, or of several at once, in the Files step of Flow, and what the search of the products lacks. A role changed here is changed in the sample table of
// Data, which stays the only place that holds it.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** the steps written here, in the one history of the program: the keys of this page take back these only */
  const made = new WeakSet(), last = () => HISTORY?.stack.v.at(-1);
  /** Data lists the run of a maker (`RUN.raw`, `RUN.d`, `RUN.wiff`) as `RUN.mzML` while the page names it as on the disk: the sample table knows only the first. @param {string} file */
  const dataName = file => /** @type {any} */ (globalThis).FLOW?.inData?.(file) ?? file;
  /** Writes a role or a time of one or more files in the sample table, as one step to undo. The page then asks for the plan again (event `samples`). @param {string[]} files @param {{ role?: string, time?: number | null }} what */
  const write = (files, what) => {
    const before = last(), each = () => { for (const file of files.map(dataName)) if (!RUOLI.edit(file, what)) /** @type {any} */ (window).samplesEdit([{ file, ...what }]); };
    if (files.length > 1) COMMANDS.run("samples.meta", COMMANDS.GLOBAL, each); else each();
    const step = last();
    if (step && step !== before) made.add(step);
  };
  const ROLES = ["sample", "t0", "blank", "dark", "infusion", "std", "qc"];
  /** Ctrl+Z and its opposite for a role or a time changed here, while the settings are on the page. A text field keeps the keys while its text is not the one the plan has. @param {KeyboardEvent} e */
  U.undoKeys = e => {
    const k = e.key.toLowerCase(), at = /** @type {HTMLInputElement} */ (e.target);
    if (!(e.ctrlKey || e.metaKey) || e.altKey || !(k === "z" || (k === "y" && !e.metaKey && !e.shiftKey)) || document.documentElement.classList.contains("flow-canvas")) return;
    if (at.matches?.("input:not([type=checkbox],[type=radio],[type=file]), textarea") && at.dataset.shown !== at.value) return;
    const mine = (/** @type {any} */ step) => made.has(step);
    if (k === "y" || e.shiftKey ? HISTORY?.redo(mine) : HISTORY?.undo(mine)) e.preventDefault();
  };
  /** The role and the time of one file. */
  U.setting = (/** @type {string} */ file) => {
    const role = document.createElement("select"), time = minutes(I18N.t("flow.roles.time", { file })), unit = node("span", I18N.t("flow.roles.min")), out = node("small");
    for (const r of ROLES) role.add(new Option(I18N.t("load.role." + r), r));
    role.setAttribute("aria-label", I18N.t("flow.roles.role", { file }));
    time.dataset.col = "flow-time";      // ↑ ↓ and Enter walk the times of the list (campi.js)
    role.selectedIndex = -1;      // no role until the plan says it: the first one of the list would read as an answer
    // the table gives back the time a file had before a role without one; only a time zero that becomes a sample loses it
    role.onchange = () => write([file], { role: role.value, ...(role.value === "sample" && time.dataset.min === "0" ? { time: null } : {}) });
    time.onchange = () => { const v = read(time); if (!Number.isNaN(v)) write([file], { role: "sample", time: v }); };
    return {
      parts: [role, time, unit, out],
      /** @param {string} is the role in the plan, "" for a file left out @param {number | null} value the time in minutes */
      show(is, value) {
        const known = [...role.options].some(o => o.value === is), timed = is === "sample" || is === "t0";
        role.hidden = !known;
        time.hidden = unit.hidden = !timed;
        out.textContent = known ? "" : is ? U.words.role(is) : I18N.t("flow.files.left");
        if (known) role.value = is;
        const min = value == null ? "" : String(value), old = time.dataset.min === min;
        time.dataset.min = min;
        // a plan asked before the last text does not know it: a time being typed, or refused, stays
        if (timed && old && time.value !== time.dataset.shown && (time === document.activeElement || time.getAttribute("aria-invalid") === "true")) return;
        time.value = time.dataset.shown = value == null ? "" : I18N.num(value);
        time.setAttribute("aria-invalid", "false");
      },
    };
  };

  /** What the search of the products lacks, said before Start, with the way to give it. `missing` of flowauto/1 names the role. */
  U.need = () => {
    const box = node("div"), text = node("p"), label = node("label", I18N.t("flow.roles.control.pick")), pick = document.createElement("select"), go = U.button(I18N.t("flow.roles.anyway"), () => {});
    label.append(pick);
    box.className = "flow-need";
    box.setAttribute("role", "group");
    box.hidden = true;
    box.append(text, label, go);
    box.oninput = e => e.stopPropagation();
    pick.onchange = () => { if (pick.value) write([pick.value], { role: "t0" }); };
    return {
      box,
      /** @param {any[]} groups of flowbatch/1 @param {() => void} start starts the run @returns {() => void} what Start does: the run, or this box if something is missing */
      show(groups, start) {
        const g = groups.find(x => x.tp?.missing);
        box.hidden = !g;
        if (!g) return start;
        text.textContent = I18N.t(g.tp.missing === "control" ? "flow.roles.control" : "flow.roles.treated");
        label.hidden = g.tp.missing !== "control";
        pick.replaceChildren(new Option(I18N.t("flow.roles.control.choose"), ""), ...g.files.map((/** @type {any} */ f) => new Option(f.file)));
        go.onclick = start;
        return () => { box.scrollIntoView({ block: "nearest" }); (label.hidden ? go : pick).focus(); };
      },
    };
  };

  /** The field of a time in minutes. @param {string} name */
  function minutes(name) {
    const time = document.createElement("input");
    time.type = "text";
    time.inputMode = "decimal";
    time.autocomplete = "off";
    time.setAttribute("aria-label", name);
    return time;
  }
  /** The number in a time field, null when it is empty; a text that is no time marks the field and gives NaN. @param {HTMLInputElement} time */
  function read(time) {
    const v = parseDecimal(time.value, false), bad = v !== null && !Number.isFinite(v);
    time.setAttribute("aria-invalid", String(bad));
    time.title = bad ? I18N.t("flow.roles.bad") : "";
    return bad ? NaN : v;
  }
  /** One role or time for several files: their names are buttons that select them (Shift takes a range), apart from the ticks, which choose the files of the run. @param {string[]} files in the order of the list */
  function several(files) {
    const box = node("div"), count = node("output"), role = document.createElement("select"), time = minutes(I18N.t("flow.several.time")), names = /** @type {Map<string, HTMLButtonElement>} */ (new Map());
    let from = "";      // the name a click with Shift starts from
    const chosen = () => files.filter(f => names.get(f)?.getAttribute("aria-pressed") === "true");
    const draw = () => {
      const n = chosen().length;
      count.textContent = I18N.t("flow.several.count", { n });
      for (const x of [role, time, go]) { x.disabled = !n; x.title = n ? "" : I18N.t("flow.several.none"); }
      time.disabled ||= !["", "sample"].includes(role.value);
      go.disabled ||= !role.value && !time.value.trim();
    };
    const press = (/** @type {string[]} */ some, /** @type {boolean} */ yes) => { for (const f of some) names.get(f)?.setAttribute("aria-pressed", String(yes)); draw(); };
    const go = U.button(I18N.t("flow.several.apply"), () => {
      const some = chosen(), v = time.disabled ? null : read(time);
      if (Number.isNaN(v)) return time.focus();
      write(some, { role: role.value || "sample", ...(v === null ? {} : { time: v }) });
      role.value = time.value = "";
      time.setAttribute("aria-invalid", "false");
      press(some, false);
      names.get(some[0])?.focus();
    });
    box.className = "flow-several";
    box.hidden = files.length < 2;
    box.setAttribute("role", "group");
    box.setAttribute("aria-label", I18N.t("flow.several.title"));
    role.add(new Option(I18N.t("flow.setup.role"), ""));
    for (const r of ROLES) role.add(new Option(I18N.t("load.role." + r), r));
    role.setAttribute("aria-label", I18N.t("flow.several.role"));
    role.onchange = draw;
    time.placeholder = I18N.t("flow.roles.min");
    time.oninput = draw;
    time.onkeydown = e => { if (e.key === "Enter" && !go.disabled) { e.preventDefault(); go.click(); } };
    box.append(count, role, time, go);
    return {
      box,
      /** The name of a file, the button that selects it. @param {string} file */
      name(file) {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "flow-name";
        b.textContent = file;
        b.title = I18N.t("flow.several.tip");
        b.setAttribute("aria-pressed", "false");
        b.onclick = e => {
          const yes = b.getAttribute("aria-pressed") !== "true", i = files.indexOf(file), j = e.shiftKey && from ? files.indexOf(from) : i;
          from = file;
          press(files.slice(Math.min(i, j), Math.max(i, j) + 1), yes);
        };
        b.onkeydown = e => { if (e.key === "Escape" && chosen().length) { e.stopPropagation(); press(files, false); } };
        names.set(file, b);
        draw();
        return b;
      },
    };
  }
  U.several = several;
})();
