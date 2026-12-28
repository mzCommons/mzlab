// @ts-check
// Flow: the view of a deriva/1 (table.drift): the areas the correction left as they were, with the reason of each (PIPEQCL of mzFinder's scripts draws the list, also beside the feature table).
// A web run keeps the document in OPFS (flow-web-drift.js): the node of the step gets a button that opens it.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (window);

  /** the deriva/1 of a text, null when it is another document @param {string} text */
  F.driftDoc = text => { try { const d = JSON.parse(text); return d && d.schema === "deriva/1" ? d : null; } catch (_) { return null; } };

  F.registerView({ id: "drift", title: "Drift correction", types: ["table"], accepts: (/** @type {any} */ item) => /\.json$/i.test(item.label), open: async (/** @type {HTMLElement} */ host, /** @type {any} */ item) => {
    const doc = F.driftDoc(await item.text());
    if (!doc) { host.append(F.el("p", { class: "fl-note", role: "alert", text: `${item.label} is not a result of «Correct drift».` })); return; }
    const box = G.PIPEQCL.mount(host, G.PIPEQCL.drift(doc), { key: "drift", num: 2 });
    if (box) box.open = true;
    else if (doc.uncorrected) host.append(F.el("p", { class: "fl-note", text: "Every measured area was corrected." }));      // a file of an earlier version has no list: nothing is said about its areas
  } });

  F.extraResults.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const id = (node.ids || []).find((/** @type {string} */ i) => { const inst = F.instanceOf(S.plan, i); return inst && String(inst.step).split("@")[0] === "table.drift"; });
    if (!id || G.MZLAB_DESKTOP) return null;      // the app lists the files of its run by itself
    const slot = F.el("div", { class: "fl-results", "data-drift": "kept" });
    F.keptText(id).then((/** @type {any} */ made) => {
      if (made) slot.append(F.btn("file", `Open ${made.label}`, () => F.openResult({ type: "table", ...made }), made.label));
    });
    return slot;
  });
})();
