// @ts-check
// What the evidence supports for one product, in the page of one compound (flow-button-structures.js): the observed change of mass, the formula and where it comes from, the level
// (answer, tentative location or none), and every structure considered with the reason it is kept or left out. A closed part; its copy carries the same lines. The record is the
// engine's (`detail` of `tp-structures/1`): nothing is decided here, and no structure is put first unless the engine says the answer is one.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.detail.${key}`, params);
  /** A word of the engine with a text, or the word itself when this page does not know it. @param {string} group @param {string} word @param {any} [params] */
  const word = (group, word, params) => { const key = `flow.detail.${group}.${word}`; const text = I18N.t(key, params); return text === key ? word.replaceAll("_", " ") : text; };
  /** One-based atoms, as the drawing counts them. @param {number[]} atoms */
  const atomText = atoms => I18N.t("flow.tps.atoms", { ids: atoms.map(i => i + 1).join(", ") });

  /** The lines of the record, one for each thing it says. @param {any} d `detail` of the engine @returns {{ lines: string[], rows: string[] }} */
  function lines(d) {
    const level = d.level === "answer" && d.structure ? t("levelStructure") : word("level", d.level);
    const place = d.level === "answer" ? atomText(d.zone) : d.level === "hypothesis" ? d.zone.map(atomText).join(" / ") : "";
    const head = [
      t("delta", { delta: (d.delta < 0 ? "\u2212" : "+") + Math.abs(d.delta).toFixed(4) }),
      t("formula." + d.composition.from, { formula: d.composition.formula }),
      [level, place, d.reason ? word("reason", d.reason) : ""].filter(Boolean).join(": ")];
    const rows = d.alternatives.map((/** @type {any} */ x) => [x.smiles, word("status", x.status),
      ...x.reasons.map((/** @type {string} */ r) => word("why", r, { mz: x.ion ? x.ion.mz.toFixed(4) : "" }))].join(" \u2014 "));
    if (d.more) rows.push(t("more", { n: d.more }));
    return { lines: head, rows };
  }

  /** The closed part, or null for a record this page cannot read. @param {any} d @param {(label: string, text: () => Record<string, string>) => HTMLElement} copy */
  function block(d, copy) {
    if (!d || !d.composition || !Array.isArray(d.alternatives)) return null;
    const read = lines(d), whole = document.createElement("details"), head = document.createElement("summary"), list = document.createElement("ul");
    whole.className = "tp-detail flow-conditions";
    head.textContent = t("title");
    for (const text of [...read.lines, ...read.rows]) { const li = document.createElement("li"); li.textContent = text; list.append(li); }
    // the first lines are the facts, the others the structures: one list keeps the order a reader follows
    const text = () => ({ "text/plain": [...read.lines, ...read.rows].join("\n") });
    whole.append(head, list, copy(t("copy"), text));
    return whole;
  }

  U.detail = { block };
})();
