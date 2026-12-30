// @ts-check
// A feature table of mzMine, MS-DIAL or GNPS2 on the Flow page: what it holds and what it loses, before it becomes a result (`flowpkg/1`) that opens like a saved one.
// The readers and the loss report are the engine's (`flow-import/1`, crates/mzlab-feat/src/import/flow.rs). Docs: docs/agenti/flow-package.md
(() => {
  "use strict";
  const U = /** @type {any} */ (window).QTOOLS.guided;
  const { node, button } = U;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.import.${key}`, params);
  /** the programs of the main table, as they write their names @type {Record<string, string>} */
  const PROGRAMS = { mzmine: "mzMine", msdial: "MS-DIAL", mztab: "mzTab-M" };

  /** A list with a title; the names of an item open under it. @param {string} title @param {{ line: string, names?: string[] }[]} items */
  function list(title, items) {
    const box = node("section"), all = node("ul");
    for (const { line, names } of items) {
      const item = node("li");
      if (names?.length) {
        const more = node("details");
        more.append(node("summary", line), ...names.map(name => node("div", name)));
        item.append(more);
      } else item.textContent = line;
      all.append(item);
    }
    box.append(node("h3", title), all);
    return box;
  }
  /** The ion mode, asked only when the table does not state it. @param {(mode: string) => void} changed */
  function mode(changed) {
    const label = node("label", t("mode") + " "), pick = document.createElement("select");
    for (const [value, key] of [["", "unknown"], ["positive", "positive"], ["negative", "negative"]]) pick.add(new Option(t(key), value));
    pick.onchange = () => changed(pick.value);
    label.append(pick);
    return label;
  }
  /** What the files hold and what is lost. @param {HTMLElement} host @param {any} doc a flow-import/1 */
  function report(host, doc) {
    const lost = (/** @type {boolean} */ kept) => doc.loss.filter((/** @type {any} */ l) => l.kept === kept && l.code !== "polarity").map((/** @type {any} */ l) => ({ line: l.count + " " + l.text, names: l.names }));
    host.replaceChildren(node("p", t("found", { program: PROGRAMS[doc.program] || doc.program, n: doc.features, samples: doc.samples.length })));
    host.append(list(t("files"), doc.files.map((/** @type {any} */ f) => ({ line: f.name + (f.used ? "" : ", " + t("unused")) }))));
    for (const [key, items] of [["lost", lost(false)], ["kept", lost(true)]]) if (items.length) host.append(list(t(/** @type {string} */ (key)), /** @type {any[]} */ (items)));
  }

  /** The files become one saved result once the user has seen the report; null when the visit ends before.
   * @param {HTMLDialogElement} dialog @param {HTMLElement} body @param {File[]} files @returns {Promise<File | null>} */
  async function ask(dialog, body, files) {
    const read = await Promise.all(files.map(async f => [f.name, new Uint8Array(await f.arrayBuffer())])), packed = U.package.pack(read);
    const engine = (/** @type {string} */ what, /** @type {string} */ polarity) => U.package.ask({ op: "import", what, polarity, body: packed.slice() });
    const doc = JSON.parse((await engine("report", "")).info), main = doc.files.find((/** @type {any} */ f) => /^(mzmine-full|mzmine-quant|msdial|mztab)$/.test(f.kind)), view = node("div"), said = node("p");
    const lipids = doc.loss.some((/** @type {any} */ l) => l.code === "lipid_evidence"), stem = (main || files[0]).name.replace(/\.[^.]*$/, "");
    if (lipids) await /** @type {any} */ (window).TPLAZY.load("flow-button-lipids.js");
    let polarity = "";
    if (!dialog.open) return null;
    report(view, doc);
    said.setAttribute("role", "status");
    return new Promise(resolve => {
      const go = button(t("go"), async () => {
        go.disabled = true;
        said.textContent = t("going");
        try {
          const { bytes } = await engine("result", polarity);
          actions.remove();
          resolve(new File([bytes], stem + ".flowpkg"));
        } catch (error) { said.textContent = U.reason(error); go.disabled = false; }
      });
      go.className = "primary";
      const actions = node("div");
      actions.className = "flow-actions";
      actions.append(button(t("cancel"), () => dialog.close()), go);
      body.before(actions);
      body.replaceChildren(said, view);
      if (lipids) body.append(U.lipids.section(read, () => polarity, stem));
      if (!doc.polarity) view.before(mode(value => { polarity = value; }));
      dialog.addEventListener("close", () => resolve(null), { once: true });
    });
  }

  /** What the page adds to the rows of an imported table. @param {string | null} text its import.json @returns {{ program: string, ids: Map<number, string> } | null} */
  function origin(text) {
    if (!text) return null;
    const doc = JSON.parse(text);
    return { program: PROGRAMS[doc.program] || doc.program, ids: new Map(doc.rows.map((/** @type {any} */ r) => [r.id, r.external_id])) };
  }
  U.table = { ask, origin };
})();
