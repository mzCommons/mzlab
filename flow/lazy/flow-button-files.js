// @ts-check
// The files of Flow in the side panel of Data: a tick for the ones that go into the run, the role the engine gives to each one and why it leaves one out.
// The page asks for the list when its settings or its results open; the visit takes it away when it ends, and the panel shows the list of Data again.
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
    if (!f.acquisition) return "";                     // a result: the page knows only the names and the roles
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
    label.append(all, node("b", text), node("small", String(mine.length)));
    return { label, all, draw() { const on = mine.filter(c => c.checked).length; all.checked = on === mine.length; all.indeterminate = on > 0 && on < mine.length; } };
  }

  /** The way to the list where the panel is closed or a sheet: hidden while the list is in view (app-phone.css). */
  U.filesButton = () => {
    const b = U.button(I18N.t("flow.files.show"), () => /** @type {any} */ (window).BARRA?.show("file"));
    b.className = "flow-files-show";
    return b;
  };

  /** @param {any[]} files `{ name, acquisition?, resolution?, polarity? }` @param {(() => void) | null} changed null: a run or its results, whose files are fixed */
  U.files = (files, changed) => {
    const box = node("div"), rows = new Map(), kinds = new Map(), heads = /** @type {ReturnType<typeof heading>[]} */ ([]);
    const draw = () => heads.forEach(h => h.draw());
    const edit = () => { draw(); changed?.(); };
    box.id = "flow-files";
    for (const f of files) {
      const text = facts(f);
      if (!kinds.has(text)) kinds.set(text, []);
      const row = node("label"), input = document.createElement("input"), role = node("small");
      row.className = "flow-file";
      row.title = f.name;
      input.type = "checkbox";
      input.checked = true;
      input.onchange = edit;
      row.append(input, node("span", f.name), role);
      rows.set(f.name, { row, input, role });
      kinds.get(text).push(row);
    }
    for (const [text, mine] of kinds) {
      if (text) {
        const h = heading(text, mine.map((/** @type {HTMLElement} */ r) => r.querySelector("input")), edit);
        heads.push(h);
        box.append(h.label);
      }
      box.append(...mine);
    }
    if (!changed) lock();
    function lock() {
      for (const input of box.querySelectorAll("input")) input.disabled = true;
      box.title = I18N.t("flow.files.locked");
    }
    document.getElementById("flow-files")?.remove();
    document.getElementById("sb-panel-file")?.append(box);
    return {
      lock, remove() { box.remove(); },
      on: (/** @type {any} */ f) => rows.get(f.name).input.checked,
      off: () => files.filter(f => !rows.get(f.name).input.checked).map(f => f.name),
      /** @param {string[]} [names] the files to leave out */
      set(names = []) { for (const [name, r] of rows) r.input.checked = !names.includes(name); draw(); },
      /** The role of each file in the plan, and the files the engine leaves out with the reason. @param {any} doc flowbatch/1 */
      show(doc) {
        for (const [name, r] of rows) { r.role.textContent = ""; r.row.title = name; delete r.row.dataset.left; }
        for (const g of doc.groups) for (const f of g.files) if (rows.has(f.file)) rows.get(f.file).role.textContent = U.words.role(f.role);
        for (const f of doc.left_out || []) {
          const r = rows.get(f.file);
          if (!r) continue;
          r.role.textContent = I18N.t("flow.files.left");
          r.row.title = U.words.left(f);
          r.row.dataset.left = "1";
        }
        draw();
      },
    };
  };
})();
