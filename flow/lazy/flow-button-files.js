// @ts-check
// The files of a run in the Files step: closed it says how many of the open files go in, open it has a tick for each one, the role the engine gives it and why it
// leaves one out. The side panel keeps the list of Data as it is: there a tick shows a file in the charts, so it does not choose the files of a run.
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
      const text = facts(f), row = node("label"), input = document.createElement("input"), role = node("small");
      input.type = "checkbox";
      input.checked = true;
      input.onchange = edit;
      row.append(input, node("span", f.name), role);
      rows.set(f.name, { row, input, role });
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
      /** The role of each file in the plan, and the files the engine leaves out with the reason. @param {any} doc flowbatch/1 */
      show(doc) {
        for (const r of rows.values()) r.role.textContent = "";
        for (const g of doc.groups) for (const f of g.files) if (rows.has(f.file)) rows.get(f.file).role.textContent = U.words.role(f.role);
        for (const f of doc.left_out || []) if (rows.has(f.file)) rows.get(f.file).role.textContent = I18N.t("flow.files.left");
      },
    };
  };
})();
