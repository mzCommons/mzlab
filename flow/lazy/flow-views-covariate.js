// @ts-check
// Flow (administrator mode): the view of a covariate/1 (table.covariate): one line per feature and stratum with n, missing, rho, its interval, p, q and why a line is only
// descriptive; the points of a line (one per independent unit) open below its count. It only shows what the step wrote; every text is a `flow.covariate.*` key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = /** @type {any} */ (globalThis).I18N; return I ? I.t(k, p) : k; };
  const finite = (/** @type {any} */ n) => n !== null && n !== undefined && Number.isFinite(Number(n));
  const fx = (/** @type {any} */ n, /** @type {number} */ d) => (finite(n) ? Number(n).toFixed(d) : "");
  const small = (/** @type {any} */ n) => (!finite(n) ? "" : Number(n) !== 0 && Math.abs(Number(n)) < 0.001 ? Number(n).toExponential(1) : Number(n).toFixed(3));
  /** @type {Record<string, string>} */
  const WHY = { few_units: "flow.covariate.why.fewUnits", constant_variable: "flow.covariate.why.constantVariable", constant_response: "flow.covariate.why.constantResponse", times_differ: "flow.covariate.why.timesDiffer" };
  /** @type {Record<string, string>} */
  const OUT = { control: "flow.covariate.out.control", unconfirmed_phase: "flow.covariate.out.phase", no_unit: "flow.covariate.out.noUnit", no_variable: "flow.covariate.out.noVariable", variable_changes_within_unit: "flow.covariate.out.changes" };
  const why = (/** @type {Record<string, string>} */ map, /** @type {string} */ k) => (map[k] ? T(map[k]) : k);
  /** `sort`: the value a column orders by; a missing value goes last in both directions
   * @type {{ key: string, label: string, num: boolean, text: (l: any) => string, sort?: (l: any) => any }[]} */
  const COLS = [
    { key: "rank", label: "flow.covariate.col.rank", num: true, text: l => String(l.row.rank), sort: l => l.row.rank },
    { key: "id", label: "flow.covariate.col.id", num: false, text: l => String(l.row.id) },
    { key: "mz", label: "flow.covariate.col.mz", num: true, text: l => fx(l.row.mz, 4), sort: l => l.row.mz },
    { key: "rt", label: "flow.covariate.col.rt", num: true, text: l => fx(l.row.rt_min, 2), sort: l => l.row.rt_min },
    { key: "stratum", label: "flow.covariate.col.stratum", num: false, text: l => String(l.s.stratum).split("|").filter(Boolean).join(", ") },
    { key: "n", label: "flow.covariate.col.n", num: true, text: l => String(l.s.n_units), sort: l => l.s.n_units },
    { key: "missing", label: "flow.covariate.col.missing", num: true, text: l => String(l.s.missing), sort: l => l.s.missing },
    { key: "rho", label: "flow.covariate.col.rho", num: true, text: l => fx(l.s.rho, 2), sort: l => l.s.rho },
    { key: "interval", label: "flow.covariate.col.interval", num: true, text: l => (Array.isArray(l.s.interval) ? `${fx(l.s.interval[0], 2)} / ${fx(l.s.interval[1], 2)}` : "") },
    { key: "p", label: "flow.covariate.col.p", num: true, text: l => small(l.s.p), sort: l => l.s.p },
    { key: "q", label: "flow.covariate.col.q", num: true, text: l => small(l.s.q), sort: l => l.s.q },
    { key: "note", label: "flow.covariate.col.note", num: false, text: l => (l.s.descriptive ? why(WHY, l.s.descriptive) : "") },
  ];

  /** a text variable: the share of the ranks between its categories takes the place of rho, and there is no interval */
  const EFFECT = { key: "effect", label: "flow.covariate.col.effect", num: true, text: (/** @type {any} */ l) => fx(l.s.effect, 2), sort: (/** @type {any} */ l) => l.s.effect };
  const colsOf = (/** @type {boolean} */ category) => (category ? COLS.filter(k => k.key !== "interval").map(k => (k.key === "rho" ? EFFECT : k)) : COLS);

  /** the points of one line, built when first opened @param {any} doc @param {any} line */
  const points = (doc, line) => {
    const { el } = F, list = /** @type {any[]} */ (line.s.points || []);
    const box = el("details", {}, el("summary", { text: String(line.s.n_units), "aria-label": T("flow.covariate.points", { n: line.s.n_units, id: line.row.id }) }));
    box.addEventListener("toggle", () => {
      if (!box.open || box.querySelector("table")) return;
      const head = [T("flow.covariate.col.unit"), doc.unit ? `${doc.variable} (${doc.unit})` : String(doc.variable), T(doc.quantity === "height" ? "flow.covariate.col.height" : "flow.covariate.col.area")];
      box.append(el("table", { class: "flx-table" }, el("thead", {}, el("tr", {}, ...head.map(h => el("th", { scope: "col", text: h })))),
        el("tbody", {}, ...list.map(p => el("tr", {}, el("td", { text: String(p[0]) }), el("td", { class: "num", text: String(doc.categories ? doc.categories[p[1]] : p[1]) }), el("td", { class: "num", text: finite(p[2]) ? Number(p[2]).toPrecision(5) : "" }))))));
    });
    return box;
  };

  /** the view of a covariate/1 document @param {HTMLElement} host @param {any} doc @param {string} label */
  F.openCovariate = (host, doc, label) => {
    const { el } = F;
    const lines = /** @type {any[]} */ (Array.isArray(doc.rows) ? doc.rows : []).flatMap(row => (row.strata || []).map((/** @type {any} */ s) => ({ row, s })));
    const excluded = /** @type {any[]} */ (doc.excluded || []), unmatched = /** @type {any[]} */ (doc.unmatched || []), choices = /** @type {any[]} */ (doc.choices || []);
    const variable = doc.unit ? `${doc.variable} (${doc.unit})` : String(doc.variable);
    host.append(el("p", { class: "fl-note", "data-covariate": "counts", text: T("flow.covariate.counts", { variable, samples: doc.samples, excluded: excluded.length, unmatched: unmatched.length }) }),
      el("p", { class: "fl-note", text: T(doc.categories ? "flow.covariate.limitCategory" : "flow.covariate.limit") }));
    const left = [...excluded.map(x => T("flow.covariate.excluded", { file: x.file, reason: why(OUT, x.reason) })), ...unmatched.map(f => T("flow.covariate.unmatched", { file: f }))];
    const listed = (/** @type {string} */ title, /** @type {string[]} */ items, /** @type {string} */ mark) => {
      if (items.length) host.append(el("details", { "data-covariate": mark }, el("summary", { text: title }), el("ul", {}, ...items.map(t => el("li", { text: t })))));
    };
    listed(T("flow.covariate.left", { n: left.length }), left, "left");
    listed(T("flow.covariate.choices"), choices.map(c => `${c.key}: ${JSON.stringify(c.value)}. ${c.reason}`), "choices");
    F.sortable(host, { cols: colsOf(!!doc.categories).map(k => (k.key === "n" ? { ...k, cell: (/** @type {any} */ l) => points(doc, l) } : k)), lines, id: l => String(l.row.id), mark: "covariate", label,
      keys: { rows: "flow.covariate.rows", showAll: "flow.covariate.showAll", sortedUp: "flow.covariate.sortedUp", sortedDown: "flow.covariate.sortedDown", label: "flow.covariate.label" } });
  };
})();
