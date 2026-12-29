// @ts-check
// The files of a run in the Files step: closed it says how many of the open files go in, open it has a tick for each one, its role and its time, and why the
// engine leaves one out. The ticks are the ones of the file list beside the page (flow-button-ticks.js).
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

  /** The tick of a file has the colour of the file, as in the list beside the page, and follows it. @param {HTMLElement} box @param {[string, HTMLInputElement][]} ticks */
  function colours(box, ticks) {
    const draw = () => {
      for (const [name, tick] of ticks) tick.style.accentColor = U.ticks.colour(name);
    };
    const again = () => { if (box.isConnected) draw(); else document.removeEventListener("filelist", again); };
    document.addEventListener("filelist", again);
    draw();
  }

  /** @param {any[]} files `{ name, acquisition, resolution, polarity }` @param {() => void} changed @param {any} conditions the field of the condition of a file (flow-button-conditions.js) */
  U.files = (files, changed, conditions) => {
    const box = node("details"), title = node("summary"), head = node("div"), list = node("div"), rows = new Map(), kinds = new Map(), heads = /** @type {ReturnType<typeof heading>[]} */ ([]);
    const on = (/** @type {any} */ f) => rows.get(f.name).input.checked;
    const draw = () => {
      const k = files.filter(on).length, n = files.length;
      title.textContent = k === n ? I18N.t(n === 1 ? "flow.files.one" : "flow.files.all", { n }) : I18N.t("flow.files.some", { k, n });
      for (const h of heads) h.draw();
    };
    /** Tells the list beside the page. */
    const write = () => { const names = (/** @type {boolean} */ yes) => files.filter(f => on(f) === yes).map(f => f.name); U.ticks.set(names(true), names(false)); };
    const edit = () => { write(); draw(); changed(); };
    box.className = "flow-files";
    box.open = true;
    head.className = "flow-files-head";
    list.className = "flow-files-list";
    box.append(title, head, list);
    const table = document.createElement("button");
    table.type = "button";
    table.className = "sec sm";
    table.textContent = I18N.t("files.samples.btn");
    table.onclick = () => document.getElementById("samptab")?.click();
    head.append(table);
    const listed = /** @type {Map<string, string[]>} */ (new Map());      // the names in the order of the list, kind by kind
    for (const f of files) listed.set(facts(f), [...listed.get(facts(f)) || [], f.name]);
    const several = U.several([...listed.values()].flat());
    list.before(conditions.box, several.box);
    for (const f of files) {
      const text = facts(f), row = node("div"), label = node("label"), input = document.createElement("input"), set = U.setting(f.name);
      input.type = "checkbox";
      input.checked = U.ticks.has(f.name);
      input.onchange = edit;
      row.className = "flow-file";
      input.setAttribute("aria-label", f.name);
      label.append(input);
      row.append(label, several.name(f.name), ...set.parts, conditions.field(f.name));
      rows.set(f.name, { row, input, set });
      kinds.set(text, [...kinds.get(text) || [], row]);
    }
    let first = true;
    for (const [text, mine] of kinds) {
      const h = heading(text, mine.map((/** @type {HTMLElement} */ r) => r.querySelector("input")), edit);
      heads.push(h);
      const top = node("div");
      top.className = "flow-heads";
      top.append(h.label, ...(first ? [node("span", I18N.t("flow.setup.role")), node("span", I18N.t("flow.setup.time"))] : []));
      first = false;
      list.append(top, ...mine);
    }
    colours(box, files.map(f => [f.name, rows.get(f.name).input]));
    box.oninput = e => e.stopPropagation();      // `edit` has already asked for the plan
    draw();
    U.ticks.follow(() => {
      if (!box.isConnected) return false;
      const other = files.filter(f => on(f) !== U.ticks.has(f.name));
      for (const f of other) rows.get(f.name).input.checked = !on(f);
      if (other.length) { draw(); changed(); }
      return true;
    });
    return {
      box, head, on,
      /** Every file goes in. */
      reset() { for (const r of rows.values()) r.input.checked = true; write(); draw(); },
      /** The role and the time of each file in the plan; a file the engine leaves out has none. @param {any} doc flowbatch/1 @param {any[]} plans the groups of flowauto/1 */
      show(doc, plans) {
        const times = new Map(plans.flatMap(p => (typeof p.samples === "string" ? JSON.parse(p.samples) : p.samples)?.samples || []).map(s => [s.file, s.time_min ?? null]));
        const role = new Map(doc.groups.flatMap((/** @type {any} */ g) => g.files).map((/** @type {any} */ f) => [f.file, f.role]));
        for (const [name, r] of rows) r.set.show(role.get(name) || "", times.get(name) ?? null);
      },
    };
  };
})();
