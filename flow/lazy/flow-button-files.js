// @ts-check
// The files of a run in the Files step: closed it says how many of the open files go in, open it has a tick for each one, its role and its time, and why the
// engine leaves one out. A role changed here is changed in the sample table of Data, which stays the only place that holds it. The side panel keeps the list of Data as it is: there a tick shows a file in the charts, so it does not choose the files of a run.
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node } = U;
  /** Whether the scans of an acquisition hold MS2 spectra to search; a list of transitions has none and needs none. @type {Record<string, string>} */
  const MS2 = { full: "flow.file.no.ms2", sim: "flow.file.no.ms2", dda: "flow.file.ms2", dia: "flow.file.ms2", epi: "flow.file.ms2", "ms2-targeted": "flow.file.ms2" };
  /** Whether a file has spectra for a library search @param {any} f */
  U.hasMs2 = f => MS2[f.acquisition] === "flow.file.ms2";
  /** What the engine read in a file, in words @param {any} f */
  function facts(f) {
    const resolution = f.resolution === "hr" ? I18N.t("flow.file.high") : f.resolution === "lr" ? I18N.t("flow.file.unit") : f.resolution;
    const kind = f.acquisition === "full" ? I18N.t("flow.file.full") : String(f.acquisition).toUpperCase();
    return [kind, resolution, ...(f.polarity_from === "ei" ? [I18N.t("flow.file.ei")] : f.polarity.map((/** @type {number} */ p) => I18N.t(p < 0 ? "flow.file.negative" : "flow.file.positive"))), MS2[f.acquisition] && I18N.t(MS2[f.acquisition])].filter(Boolean).join(", ");
  }
  /** The tick of a set of files of the same kind. @param {string} text @param {HTMLInputElement[]} mine @param {() => void} changed */
  function heading(text, mine, changed) {
    const label = node("label"), all = document.createElement("input");
    label.className = "flow-kind";
    all.type = "checkbox";
    all.onchange = () => { for (const c of mine) c.checked = all.checked; changed(); };
    label.append(all, node("b", text));
    return { label, draw() { const on = mine.filter(c => c.checked).length; all.checked = on === mine.length; all.indeterminate = on > 0 && on < mine.length; } };
  }

  /** Writes a role or a time in the sample table, as one step to undo. The page then asks for the plan again (event `samples`). @param {string} file @param {{ role?: string, time?: number | null }} what */
  const write = (file, what) => RUOLI.edit(file, what) || /** @type {any} */ (window).samplesEdit([{ file, ...what }]);
  /** The role and the time of one file. @param {string} file */
  function setting(file) {
    const role = document.createElement("select"), time = document.createElement("input"), unit = node("span", I18N.t("flow.roles.min")), out = node("small");
    for (const r of ["sample", "t0", "blank", "dark", "infusion", "std", "qc"]) role.add(new Option(I18N.t("load.role." + r), r));
    role.setAttribute("aria-label", I18N.t("flow.roles.role", { file }));
    role.onchange = () => write(file, role.value === "sample" ? { role: "sample", time: time.dataset.min && time.dataset.min !== "0" ? Number(time.dataset.min) : null } : { role: role.value });
    time.type = "text";
    time.inputMode = "decimal";
    time.autocomplete = "off";
    time.setAttribute("aria-label", I18N.t("flow.roles.time", { file }));
    time.onchange = () => {
      const v = parseDecimal(time.value, false), bad = Number.isNaN(v);
      time.setAttribute("aria-invalid", String(bad));
      time.title = bad ? I18N.t("flow.roles.bad") : "";
      if (!bad) write(file, { role: "sample", time: v });
    };
    return {
      parts: [role, time, unit, out],
      /** @param {string} is the role in the plan, "" for a file left out @param {number | null} minutes */
      show(is, minutes) {
        const known = [...role.options].some(o => o.value === is), timed = is === "sample" || is === "t0";
        role.hidden = !known;
        time.hidden = unit.hidden = !timed;
        out.textContent = known ? "" : is ? U.words.role(is) : I18N.t("flow.files.left");
        if (known) role.value = is;
        time.dataset.min = minutes == null ? "" : String(minutes);
        time.value = minutes == null ? "" : I18N.num(minutes);
        time.setAttribute("aria-invalid", "false");
      },
    };
  }

  /** What the search of the products lacks, said before Start, with the way to give it. `missing` of flowauto/1 names the role. */
  U.need = () => {
    const box = node("div"), text = node("p"), label = node("label", I18N.t("flow.roles.control.pick")), pick = document.createElement("select"), go = U.button(I18N.t("flow.roles.anyway"), () => {});
    label.append(pick);
    box.className = "flow-need";
    box.setAttribute("role", "group");
    box.hidden = true;
    box.append(text, label, go);
    box.oninput = e => e.stopPropagation();
    pick.onchange = () => { if (pick.value) write(pick.value, { role: "t0" }); };
    return {
      box,
      /** @param {any[]} groups of flowbatch/1 @param {() => void} start starts all the same @returns {boolean} whether something is missing */
      show(groups, start) {
        const g = groups.find(x => x.tp?.missing);
        box.hidden = !g;
        if (!g) return false;
        text.textContent = I18N.t(g.tp.missing === "control" ? "flow.roles.control" : "flow.roles.treated");
        label.hidden = g.tp.missing !== "control";
        pick.replaceChildren(new Option(I18N.t("flow.roles.control.choose"), ""), ...g.files.map((/** @type {any} */ f) => new Option(f.file)));
        go.onclick = start;
        return true;
      },
      focus() { box.scrollIntoView({ block: "nearest" }); (label.hidden ? go : pick).focus(); },
    };
  };

  /** @param {any[]} files `{ name, acquisition, resolution, polarity }` @param {() => void} changed */
  U.files = (files, changed) => {
    const box = node("details"), title = node("summary"), rows = new Map(), kinds = new Map(), heads = /** @type {ReturnType<typeof heading>[]} */ ([]);
    const on = (/** @type {any} */ f) => rows.get(f.name).input.checked;
    const draw = () => {
      const k = files.filter(on).length, n = files.length;
      title.textContent = k === n ? I18N.t(n === 1 ? "flow.files.one" : "flow.files.all", { n }) : I18N.t("flow.files.some", { k, n });
      for (const h of heads) h.draw();
    };
    const edit = () => { draw(); changed(); };
    box.className = "flow-files";
    box.append(title);
    for (const f of files) {
      const text = facts(f), row = node("div"), label = node("label"), input = document.createElement("input"), set = setting(f.name);
      input.type = "checkbox";
      input.checked = true;
      input.onchange = edit;
      row.className = "flow-file";
      label.append(input, node("span", f.name));
      row.append(label, ...set.parts);
      rows.set(f.name, { row, input, set });
      kinds.set(text, [...kinds.get(text) || [], row]);
    }
    for (const [text, mine] of kinds) {
      const h = heading(text, mine.map((/** @type {HTMLElement} */ r) => r.querySelector("input")), edit);
      heads.push(h);
      box.append(h.label, ...mine);
    }
    box.oninput = e => e.stopPropagation();      // `edit` has already asked for the plan
    draw();
    return {
      box, on,
      off: () => files.filter(f => !on(f)).map(f => f.name),
      /** @param {string[]} [names] the files to leave out */
      set(names = []) { for (const [name, r] of rows) r.input.checked = !names.includes(name); draw(); },
      /** The role and the time of each file in the plan; a file the engine leaves out has none. @param {any} doc flowbatch/1 @param {any[]} plans the groups of flowauto/1 */
      show(doc, plans) {
        const times = new Map(plans.flatMap(p => (typeof p.samples === "string" ? JSON.parse(p.samples) : p.samples)?.samples || []).map(s => [s.file, s.time_min ?? null]));
        const role = new Map(doc.groups.flatMap((/** @type {any} */ g) => g.files).map((/** @type {any} */ f) => [f.file, f.role]));
        for (const [name, r] of rows) r.set.show(role.get(name) || "", times.get(name) ?? null);
      },
    };
  };
})();
