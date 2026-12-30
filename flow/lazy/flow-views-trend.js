// @ts-check
// Flow (administrator mode): the view of a trend/1 (table.trend): one line per feature with its rank, priority and the three parts of it, the direction, log2 fold, rho and
// the number of points of its condition, so a two-point trend is not over-read. Rank, priority, log2 fold and points sort. It only shows what the step wrote; every text is a `flow.trend.*` key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const MAX_ROWS = 500;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = /** @type {any} */ (globalThis).I18N; return I ? I.t(k, p) : k; };
  const fx = (/** @type {any} */ n, /** @type {number} */ d) => (n === null || n === undefined || !Number.isFinite(Number(n)) ? "" : Number(n).toFixed(d));
  const num = (/** @type {any} */ n) => (n === null || n === undefined || !Number.isFinite(Number(n)) ? -Infinity : Number(n));
  /** @type {Record<string, string>} */
  const DIR = { rising: "flow.trend.dir.rising", falling: "flow.trend.dir.falling", flat: "flow.trend.dir.flat" };
  /** @type {{ key: string, label: string, text: (r: any) => string, num: boolean, sort?: (r: any) => number }[]} */
  const COLS = [
    { key: "rank", label: "flow.trend.col.rank", text: r => String(r.rank), num: true, sort: r => r.rank },
    { key: "id", label: "flow.trend.col.id", text: r => String(r.id), num: false },
    { key: "mz", label: "flow.trend.col.mz", text: r => fx(r.mz, 4), num: true },
    { key: "rt", label: "flow.trend.col.rt", text: r => fx(r.rt_min, 2), num: true },
    { key: "priority", label: "flow.trend.col.priority", text: r => fx(r.priority, 3), num: true, sort: r => -num(r.priority) },
    { key: "trend", label: "flow.trend.col.trend", text: r => fx(r.parts && r.parts.trend, 2), num: true },
    { key: "intensity", label: "flow.trend.col.intensity", text: r => fx(r.parts && r.parts.intensity, 2), num: true },
    { key: "level", label: "flow.trend.col.level", text: r => (r.level === null || r.level === undefined ? "" : String(r.level)), num: false },
    { key: "condition", label: "flow.trend.col.condition", text: r => String(r.condition), num: false },
    { key: "direction", label: "flow.trend.col.direction", text: r => (DIR[r.direction] ? T(DIR[r.direction]) : String(r.direction)), num: false },
    { key: "log2fc", label: "flow.trend.col.log2fc", text: r => fx(r.log2fc, 2), num: true, sort: r => -Math.abs(num(r.log2fc)) },
    { key: "rho", label: "flow.trend.col.rho", text: r => fx(r.rho, 2), num: true },
    { key: "points", label: "flow.trend.col.points", text: r => String(r.n_points) + (r.few_points ? " *" : ""), num: true, sort: r => -r.n_points },
  ];

  /** the view of a trend/1 document @param {HTMLElement} host @param {any} doc @param {string} label */
  F.openTrend = (host, doc, label) => {
    const { el } = F, rows = /** @type {any[]} */ (Array.isArray(doc.rows) ? doc.rows : []), c = doc.counts || {}, p = doc.params || {};
    host.append(el("p", { class: "fl-note", "data-trend": "counts", text: T("flow.trend.counts", { rows: rows.length, rising: c.rising ?? 0, falling: c.falling ?? 0, flat: c.flat ?? 0 }) }),
      el("p", { class: "fl-note", "data-trend": "weights", text: T("flow.trend.weights", { w_trend: p.w_trend, w_intensity: p.w_intensity, w_level: p.w_level, min_fit: p.min_fit }) }));
    /** the sort in force: a column key and 1 / -1; rank ascending at first @type {{ key: string, dir: number } | null} */
    let sort = { key: "rank", dir: 1 }, all = false;
    const body = el("tbody", {}), caption = el("caption", { text: "" }), more = el("p", { class: "fl-note" }), heads = /** @type {Map<string, HTMLElement>} */ (new Map());
    const draw = () => {
      const col = sort && COLS.find(k => k.key === sort.key), order = rows.slice();
      if (col && col.sort && sort) { const f = col.sort, d = sort.dir; order.sort((a, b) => d * (f(a) - f(b))); }
      const shown = all ? order : order.slice(0, MAX_ROWS);
      caption.textContent = T("flow.trend.rows", { shown: shown.length, total: order.length });
      body.replaceChildren(...shown.map(r => el("tr", { "data-id": String(r.id) }, ...COLS.map(k => el("td", { class: k.num ? "num" : "", text: k.text(r) })))));
      more.replaceChildren(...(shown.length < order.length ? [F.btn("table", T("flow.trend.showAll", { total: order.length }), () => { all = true; draw(); }, T("flow.trend.showAll", { total: order.length }))] : []));
      for (const [k, th] of heads) th.setAttribute("aria-sort", sort && sort.key === k ? (sort.dir === 1 ? "ascending" : "descending") : "none");
    };
    const head = COLS.map(k => {
      const th = el("th", { scope: "col" });
      if (k.sort) {
        th.append(el("button", { type: "button", class: "fl-b", "data-sort": k.key, text: T(k.label), onclick: () => {
          sort = !sort || sort.key !== k.key ? { key: k.key, dir: 1 } : sort.dir === 1 ? { key: k.key, dir: -1 } : null;
          draw();
        } }));
        heads.set(k.key, th);
      } else th.textContent = T(k.label);
      return th;
    });
    host.append(el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": T("flow.trend.label", { label }), "data-trend": "rows" }, el("table", { class: "flx-table" }, caption, el("thead", {}, el("tr", {}, ...head)), body)), more,
      el("p", { class: "fl-note", text: T("flow.trend.few") }));
    draw();
  };
})();
