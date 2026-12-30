// @ts-check
// What the evidence says of a product, in the page of one compound (flow-button-structures.js). The ions of the parent MS2 read against the MS2 of the product: kept, moved by the change of formula or not seen, and the
// reason a missing ion may only be missing. A closed part under the spectra. The classes and the causes are the engine's (`ion_evidence` of `tp-structures/1`); nothing is decided here.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided;
  const t = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.ions.${key}`, params);
  /** A word of the engine with a text, or the word itself when this page does not know it yet. @param {string} group @param {string} word */
  const word = (group, word) => { const key = `flow.ions.${group}.${word}`; const text = I18N.t(key); return text === key ? word.replaceAll("_", " ") : text; };
  const mz = (/** @type {number} */ v) => v.toFixed(4);

  /** @param {any} e `ion_evidence` of the engine @returns {{ line: string, rows: string[][] } | null} */
  function lines(e) {
    if (!e?.ions?.length || !["comparable", "incomparable", "unassessable"].includes(e.status)) return null;
    const why = e.reasons.map((/** @type {string} */ r) => word("reason", r)).join(", ");
    const line = t(e.status, { why });
    const rows = e.ions.map((/** @type {any} */ i) => [
      mz(i.parent_mz), t(i.outcome === "shifted" ? "shifted" : i.outcome),
      i.product_mz === undefined ? "" : mz(i.product_mz) + (i.ppm === undefined ? "" : " (" + (i.ppm < 0 ? "\u2212" : "+") + Math.abs(i.ppm).toFixed(1) + " ppm)"),
      i.outcome === "shifted" ? (i.shift < 0 ? "\u2212" : "+") + Math.abs(i.shift).toFixed(4) : "",
      i.outcome === "unobserved" ? [word("cause", i.cause), ["reproducibly_missing", "disagreement"].includes(i.consensus) ? word("consensus", i.consensus) : ""].filter(Boolean).join(", ") : i.competing ? t("competing", { n: i.competing }) : ""]);
    return { line, rows };
  }

  /** The closed part, or null when the engine has nothing to compare. @param {any} e @param {(label: string, text: () => Record<string, string>) => HTMLElement} copy */
  function block(e, copy) {
    const read = lines(e);
    if (!read) return null;
    const count = (/** @type {string} */ k) => e.ions.filter((/** @type {any} */ i) => i.outcome === k).length;
    const whole = document.createElement("details"), head = document.createElement("summary"), say = document.createElement("p"), table = document.createElement("table");
    whole.className = "tp-ions flow-conditions";
    head.textContent = t("title", { kept: count("retained"), shifted: count("shifted"), lost: count("unobserved") });
    say.className = "tp-said tp-ions-status";
    say.textContent = read.line;
    table.className = "tp-peaks";
    const top = table.createTHead().insertRow();
    for (const h of ["parent", "outcome", "product", "shift", "note"]) { const c = document.createElement("th"); c.textContent = t("col." + h); top.append(c); }
    const body = table.createTBody();
    for (const r of read.rows) {
      const tr = body.insertRow();
      for (const [i, v] of r.entries()) { const c = tr.insertCell(); c.textContent = v; if (i === 0 || i === 3) c.className = "num"; }
    }
    const scroll = document.createElement("div");
    scroll.className = "tp-scroll";
    scroll.tabIndex = 0;
    scroll.setAttribute("role", "region");
    scroll.setAttribute("aria-label", t("title", { kept: count("retained"), shifted: count("shifted"), lost: count("unobserved") }));
    scroll.append(table);
    // what is copied carries the reading of the acquisition: a table without it would say more than the engine does
    const text = () => ({ "text/plain": [read.line, ...read.rows.map(r => r.filter(Boolean).join("\t"))].join("\n") });
    whole.append(head, say, scroll, copy(t("copy"), text));
    return whole;
  }


  const td = (/** @type {string} */ key, /** @type {any} */ params) => I18N.t(`flow.detail.${key}`, params);
  /** A word of the engine with a text, or the word itself when this page does not know it. @param {string} group @param {string} word @param {any} [params] */
  const wordOf = (group, word, params) => { const key = `flow.detail.${group}.${word}`; const text = I18N.t(key, params); return text === key ? word.replaceAll("_", " ") : text; };
  /** One-based atoms, as the drawing counts them. @param {number[]} atoms */
  const atomText = atoms => I18N.t("flow.tps.atoms", { ids: atoms.map(i => i + 1).join(", ") });

  /** The lines of the record, one for each thing it says. @param {any} d `detail` of the engine @returns {{ lines: string[], rows: string[] }} */
  function detailLines(d) {
    const level = d.level === "answer" && d.structure ? td("levelStructure") : wordOf("level", d.level);
    const place = d.level === "answer" ? atomText(d.zone) : d.level === "hypothesis" ? d.zone.map(atomText).join(" / ") : "";
    const head = [
      td("delta", { delta: (d.delta < 0 ? "\u2212" : "+") + Math.abs(d.delta).toFixed(4) }),
      td("formula." + d.composition.from, { formula: d.composition.formula }),
      [level, place, d.reason ? wordOf("reason", d.reason) : ""].filter(Boolean).join(": ")];
    const rows = d.alternatives.map((/** @type {any} */ x) => [x.smiles, wordOf("status", x.status),
      ...x.reasons.map((/** @type {string} */ r) => wordOf("why", r, { mz: x.ion ? x.ion.mz.toFixed(4) : "" }))].join(" \u2014 "));
    if (d.more) rows.push(td("more", { n: d.more }));
    return { lines: head, rows };
  }

  /** The closed part, or null for a record this page cannot read. @param {any} d @param {(label: string, text: () => Record<string, string>) => HTMLElement} copy */
  function detailBlock(d, copy) {
    if (!d || !d.composition || !Array.isArray(d.alternatives)) return null;
    const read = detailLines(d), whole = document.createElement("details"), head = document.createElement("summary"), list = document.createElement("ul");
    whole.className = "tp-detail flow-conditions";
    head.textContent = td("title");
    for (const text of [...read.lines, ...read.rows]) { const li = document.createElement("li"); li.textContent = text; list.append(li); }
    // the first lines are the facts, the others the structures: one list keeps the order a reader follows
    const text = () => ({ "text/plain": [...read.lines, ...read.rows].join("\n") });
    whole.append(head, list, copy(td("copy"), text));
    return whole;
  }

  U.ions = { block, detail: detailBlock };
})();
