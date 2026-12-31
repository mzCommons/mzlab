// @ts-check
// Flow (administrator mode): the view of a removal/1 (table.removal): one line per feature and file with its reactor, phase, times, area and the three removals in percent;
// the two files a percentage compares open under it. It only shows what the step wrote; every text is a `flow.removal.*` key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = /** @type {any} */ (globalThis).I18N; return I ? I.t(k, p) : k; };
  const finite = (/** @type {any} */ n) => n !== null && n !== undefined && Number.isFinite(Number(n));
  const fx = (/** @type {any} */ n, /** @type {number} */ d) => (finite(n) ? Number(n).toFixed(d) : "");
  /** @type {Record<string, string>} */
  const PHASE = { initial: "flow.removal.phase.initial", adsorption: "flow.removal.phase.adsorption", adsorbed: "flow.removal.phase.adsorbed", light: "flow.removal.phase.light", parallel_dark: "flow.removal.phase.dark", blank: "flow.removal.phase.blank" };
  /** @type {Record<string, string>} */
  const OUT = { not_in_samples: "flow.removal.out.notInSamples", no_confirmed_phase: "flow.removal.out.phase", no_reactor: "flow.removal.out.noReactor" };
  const why = (/** @type {Record<string, string>} */ map, /** @type {string} */ k) => (map[k] ? T(map[k]) : k);
  /** a percentage with the two files it compares, opened below it @param {any} r @param {string} name */
  const ratio = (r, name) => {
    if (!r) return F.el("span", {});
    return F.el("details", {}, F.el("summary", { text: fx(r.percent, 1), "aria-label": `${name}: ${fx(r.percent, 1)} %` }), F.el("span", { text: T("flow.removal.between", { from: r.baseline, to: r.endpoint }) }));
  };
  const percent = (/** @type {string} */ key, /** @type {string} */ label, /** @type {string} */ field) => ({ key, label, num: true, sort: (/** @type {any} */ l) => (l.o[field] ? l.o[field].percent : null), cell: (/** @type {any} */ l) => ratio(l.o[field], T(label)), text: () => "" });
  /** @type {any[]} */
  const COLS = [
    { key: "order", label: "flow.removal.col.id", num: false, text: (/** @type {any} */ l) => String(l.row.id), sort: (/** @type {any} */ l) => l.order },
    { key: "mz", label: "flow.removal.col.mz", num: true, text: (/** @type {any} */ l) => fx(l.row.mz, 4), sort: (/** @type {any} */ l) => l.row.mz },
    { key: "rt", label: "flow.removal.col.rt", num: true, text: (/** @type {any} */ l) => fx(l.row.rt_min, 2), sort: (/** @type {any} */ l) => l.row.rt_min },
    { key: "file", label: "flow.removal.col.file", num: false, text: (/** @type {any} */ l) => String(l.o.file) },
    { key: "reactor", label: "flow.removal.col.reactor", num: false, text: (/** @type {any} */ l) => String(l.o.reactor) },
    { key: "phase", label: "flow.removal.col.phase", num: false, text: (/** @type {any} */ l) => why(PHASE, l.o.phase) },
    { key: "dark", label: "flow.removal.col.adsorptionMin", num: true, text: (/** @type {any} */ l) => (finite(l.o.adsorption_min) ? String(l.o.adsorption_min) : ""), sort: (/** @type {any} */ l) => l.o.adsorption_min },
    { key: "light", label: "flow.removal.col.irradiationMin", num: true, text: (/** @type {any} */ l) => (finite(l.o.irradiation_min) ? String(l.o.irradiation_min) : ""), sort: (/** @type {any} */ l) => l.o.irradiation_min },
    { key: "area", label: "flow.removal.col.area", num: true, text: (/** @type {any} */ l) => (finite(l.o.area) ? Number(l.o.area).toPrecision(5) : ""), sort: (/** @type {any} */ l) => l.o.area },
    percent("ads", "flow.removal.col.adsorption", "apparent_adsorption"),
    percent("lit", "flow.removal.col.light", "light_removal"),
    percent("tot", "flow.removal.col.total", "total_removal"),
    { key: "note", label: "flow.removal.col.note", num: false, text: (/** @type {any} */ l) => (l.o.reconstructed ? T("flow.removal.filled") : "") },
  ];

  /** the view of a removal/1 document @param {HTMLElement} host @param {any} doc @param {string} label */
  F.openRemoval = (host, doc, label) => {
    const { el } = F;
    const lines = /** @type {any[]} */ (Array.isArray(doc.rows) ? doc.rows : []).flatMap(row => (row.observations || []).map((/** @type {any} */ o) => ({ row, o, order: 0 })));
    lines.forEach((l, i) => { l.order = i; });
    const excluded = /** @type {any[]} */ (doc.excluded || []), choices = /** @type {any[]} */ (doc.choices || []);
    host.append(el("p", { class: "fl-note", "data-removal": "limit", text: T("flow.removal.limit") }));
    const listed = (/** @type {string} */ title, /** @type {string[]} */ items, /** @type {string} */ mark) => {
      if (items.length) host.append(el("details", { "data-removal": mark }, el("summary", { text: title }), el("ul", {}, ...items.map(t => el("li", { text: t })))));
    };
    listed(T("flow.removal.left", { n: excluded.length }), excluded.map(x => T("flow.removal.excluded", { file: x.file, reason: why(OUT, x.reason) })), "left");
    listed(T("flow.removal.choices"), choices.map(c => `${c.key}: ${JSON.stringify(c.value)}. ${c.reason}`), "choices");
    F.sortable(host, { cols: COLS, lines, id: l => String(l.row.id), mark: "removal", label,
      keys: { rows: "flow.removal.rows", showAll: "flow.removal.showAll", sortedUp: "flow.removal.sortedUp", sortedDown: "flow.removal.sortedDown", label: "flow.removal.label" } });
  };
})();
