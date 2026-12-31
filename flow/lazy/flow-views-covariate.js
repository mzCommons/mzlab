// @ts-check
// Flow (administrator mode): the view of a covariate/1 (table.covariate): one line per feature and stratum with n, missing, rho, its interval, p, q and why a line is only
// descriptive; the points of a line open below its count (one per unit, or, for a variable measured inside the units, one per unit and time with a path for each unit).
// It only shows what the step wrote; every text is a `flow.covariate.*` key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = /** @type {any} */ (globalThis).I18N; return I ? I.t(k, p) : k; };
  const finite = (/** @type {any} */ n) => n !== null && n !== undefined && Number.isFinite(Number(n));
  const fx = (/** @type {any} */ n, /** @type {number} */ d) => (finite(n) ? Number(n).toFixed(d) : "");
  const small = (/** @type {any} */ n) => (!finite(n) ? "" : Number(n) !== 0 && Math.abs(Number(n)) < 0.001 ? Number(n).toExponential(1) : Number(n).toFixed(3));
  /** @type {Record<string, string>} */
  const WHY = { few_units: "flow.covariate.why.fewUnits", constant_variable: "flow.covariate.why.constantVariable", constant_response: "flow.covariate.why.constantResponse", times_differ: "flow.covariate.why.timesDiffer", follows_time: "flow.covariate.why.followsTime" };
  /** @type {Record<string, string>} */
  const OUT = { control: "flow.covariate.out.control", unconfirmed_phase: "flow.covariate.out.phase", no_unit: "flow.covariate.out.noUnit", no_variable: "flow.covariate.out.noVariable", variable_changes_within_unit: "flow.covariate.out.changes" };
  const why = (/** @type {Record<string, string>} */ map, /** @type {string} */ k) => (map[k] ? T(map[k]) : k);
  /** why a line is only descriptive, with the number behind it; inside the units "few" is about their times */
  const note = (/** @type {any} */ s) => {
    if (!s.descriptive) return "";
    if (s.descriptive === "few_units" && s.n_observations !== undefined) return T("flow.covariate.why.fewPaths");
    const said = why(WHY, s.descriptive);
    return s.descriptive === "follows_time" && finite(s.variable_time_rho) ? `${said} (${fx(s.variable_time_rho, 2)})` : said;
  };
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
    { key: "note", label: "flow.covariate.col.note", num: false, text: l => note(l.s) },
  ];

  /** a text variable: the share of the ranks between its categories takes the place of rho, and there is no interval */
  const EFFECT = { key: "effect", label: "flow.covariate.col.effect", num: true, text: (/** @type {any} */ l) => fx(l.s.effect, 2), sort: (/** @type {any} */ l) => l.s.effect };
  const colsOf = (/** @type {boolean} */ category) => (category ? COLS.filter(k => k.key !== "interval").map(k => (k.key === "rho" ? EFFECT : k)) : COLS);

  const NS = "http://www.w3.org/2000/svg";
  const sv = (/** @type {string} */ tag, /** @type {Record<string, any>} */ attrs, /** @type {string} */ text = "") => {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
    if (text) e.textContent = text;
    return e;
  };
  /** colour and dashes of unit `i`: the colour alone never tells two units apart */
  const look = (/** @type {number} */ i) => {
    const colours = typeof PAL !== "undefined" && PAL.length ? PAL : ["var(--accent)"];
    return { colour: colours[i % colours.length], dash: ["", "7 3", "2 3", "10 3 2 3"][i % 4] };
  };
  const stroked = (/** @type {SVGElement} */ e, /** @type {number} */ i) => { const { colour, dash } = look(i); e.style.stroke = colour; if (dash) e.setAttribute("stroke-dasharray", dash); return e; };
  const unitName = (/** @type {any} */ u) => String(u).split("|").join(", ");
  const short = (/** @type {number} */ n) => String(Number(n.toPrecision(3)));

  /** one path for each unit: the signal against the variable, its points joined in time order @param {any[]} list @param {string} variable @param {string} response */
  const paths = (list, variable, response) => {
    const { el } = F, W = 360, H = 220, L = 56, R = 12, TOP = 18, B = 34;
    const units = [...new Set(list.map(p => String(p[0])))], xs = list.map(p => Number(p[1])), ys = list.map(p => Number(p[2]));
    const range = (/** @type {number[]} */ v) => { const lo = Math.min(...v), hi = Math.max(...v); return lo < hi ? [lo, hi] : [lo - 1, hi + 1]; };
    const [x0, x1] = range(xs), [y0, y1] = range(ys);
    const x = (/** @type {number} */ v) => L + 4 + (W - L - R - 8) * (v - x0) / (x1 - x0), y = (/** @type {number} */ v) => H - B - 4 - (H - TOP - B - 8) * (v - y0) / (y1 - y0);
    const svg = sv("svg", { viewBox: `0 0 ${W} ${H}`, width: W, height: H, role: "img", "aria-label": T("flow.covariate.chart", { variable, response, n: units.length }) });
    svg.setAttribute("style", "width:min(300px,80vw);height:auto;display:block");
    const axis = sv("path", { d: `M${L} ${TOP}V${H - B}H${W - R}`, fill: "none" });
    axis.style.stroke = "var(--line)";
    svg.append(axis, sv("text", { x: 2, y: 11, class: "flx-tick" }, response), sv("text", { x: (L + W - R) / 2, y: H - 4, "text-anchor": "middle", class: "flx-tick" }, variable),
      sv("text", { x: x(x0), y: H - B + 14, "text-anchor": "start", class: "flx-tick" }, short(x0)), sv("text", { x: x(x1), y: H - B + 14, "text-anchor": "end", class: "flx-tick" }, short(x1)),
      sv("text", { x: L - 4, y: y(y0), "text-anchor": "end", class: "flx-tick" }, short(y0)), sv("text", { x: L - 4, y: y(y1) + 8, "text-anchor": "end", class: "flx-tick" }, short(y1)));
    units.forEach((unit, i) => {
      const own = list.filter(p => String(p[0]) === unit);
      svg.append(stroked(sv("polyline", { points: own.map(p => `${x(p[1])},${y(p[2])}`).join(" "), fill: "none", "stroke-width": 1.5 }), i));
      own.forEach((p, k) => {
        // the first time is a hollow dot: the direction of the path
        const dot = sv("circle", { cx: x(p[1]), cy: y(p[2]), r: k ? 3 : 4 });
        dot.style.stroke = look(i).colour;
        dot.style.fill = k ? look(i).colour : "var(--panel)";
        dot.append(sv("title", {}, [unitName(unit), p[3] === null || p[3] === undefined ? "" : `${p[3]} min`, `${variable} ${p[1]}`, `${response} ${Number(p[2]).toPrecision(5)}`].filter(Boolean).join(", ")));
        svg.append(dot);
      });
    });
    const keys = el("ul", { "data-covariate": "keys", style: "display:flex;flex-wrap:wrap;gap:4px 12px;margin:4px 0;padding:0;list-style:none" }, ...units.map((unit, i) => {
      const mark = sv("svg", { viewBox: "0 0 24 8", width: 24, height: 8, "aria-hidden": "true" });
      mark.append(stroked(sv("line", { x1: 0, y1: 4, x2: 24, y2: 4, "stroke-width": 2 }), i));
      return el("li", { style: "display:flex;align-items:center;gap:4px" }, mark, el("span", { text: unitName(unit) }));
    }));
    return el("figure", { "data-covariate": "paths", style: "margin:4px 0" }, svg, keys, el("figcaption", { class: "fl-note", text: T("flow.covariate.chartNote") }));
  };

  /** the points of one line, built when first opened @param {any} doc @param {any} line */
  const points = (doc, line) => {
    const { el } = F, list = /** @type {any[]} */ (line.s.points || []), within = doc.design === "within";
    const box = el("details", {}, el("summary", { text: String(line.s.n_units), "aria-label": T("flow.covariate.points", { n: line.s.n_units, id: line.row.id }) }));
    box.addEventListener("toggle", () => {
      // the other cells of an opened line stay at its top, beside the figure
      for (const cell of box.closest("tr")?.children || []) /** @type {HTMLElement} */ (cell).style.verticalAlign = box.open ? "top" : "";
      if (!box.open || box.querySelector("table")) return;
      const variable = String(doc.variable), response = T(doc.quantity === "height" ? "flow.covariate.col.height" : "flow.covariate.col.area");
      if (within && list.length) box.append(paths(list, variable, response));
      const head = [T("flow.covariate.col.unit"), ...(within ? [T("flow.covariate.col.time")] : []), variable, response];
      const num = (/** @type {any} */ v) => el("td", { class: "num", text: String(v) });
      box.append(el("table", { class: "flx-table" }, el("thead", {}, el("tr", {}, ...head.map(h => el("th", { scope: "col", text: h })))),
        el("tbody", {}, ...list.map(p => el("tr", {}, el("td", { text: unitName(p[0]) }), ...(within ? [num(finite(p[3]) ? p[3] : "")] : []), num(doc.categories ? doc.categories[p[1]] : p[1]), num(finite(p[2]) ? Number(p[2]).toPrecision(5) : ""))))));
    });
    return box;
  };

  /** the view of a covariate/1 document @param {HTMLElement} host @param {any} doc @param {string} label */
  F.openCovariate = (host, doc, label) => {
    const { el } = F;
    const lines = /** @type {any[]} */ (Array.isArray(doc.rows) ? doc.rows : []).flatMap(row => (row.strata || []).map((/** @type {any} */ s) => ({ row, s })));
    const excluded = /** @type {any[]} */ (doc.excluded || []), unmatched = /** @type {any[]} */ (doc.unmatched || []), choices = /** @type {any[]} */ (doc.choices || []);
    // `doc.unit` names the column of the independent unit, not a unit of measure
    host.append(el("p", { class: "fl-note", "data-covariate": "counts", text: T("flow.covariate.counts", { variable: doc.variable, unit: doc.unit, samples: doc.samples, excluded: excluded.length, unmatched: unmatched.length }) }),
      el("p", { class: "fl-note", text: T(doc.categories ? "flow.covariate.limitCategory" : doc.design === "within" ? "flow.covariate.limitWithin" : "flow.covariate.limit") }));
    const left = [...excluded.map(x => T("flow.covariate.excluded", { file: x.file, reason: why(OUT, x.reason) })), ...unmatched.map(f => T("flow.covariate.unmatched", { file: f }))];
    const listed = (/** @type {string} */ title, /** @type {string[]} */ items, /** @type {string} */ mark) => {
      if (items.length) host.append(el("details", { "data-covariate": mark }, el("summary", { text: title }), el("ul", {}, ...items.map(t => el("li", { text: t })))));
    };
    listed(T("flow.covariate.left", { n: left.length }), left, "left");
    listed(T("flow.covariate.choices"), choices.map(c => `${c.key}: ${JSON.stringify(c.value)}. ${c.reason}`), "choices");
    const apart = choices.some(c => (c.key === "polarities" || c.key === "methods") && c.value === "apart");
    const renamed = (/** @type {any} */ k) => (k.key === "rho" && doc.design === "within" ? "flow.covariate.col.rhoWithin" : k.key === "stratum" && apart ? "flow.covariate.col.stratumApart" : k.label);
    const worded = colsOf(!!doc.categories).map(k => ({ ...k, label: renamed(k) }));
    F.sortable(host, { cols: worded.map(k => (k.key === "n" ? { ...k, cell: (/** @type {any} */ l) => points(doc, l) } : k)), lines, id: l => String(l.row.id), mark: "covariate", label,
      keys: { rows: "flow.covariate.rows", showAll: "flow.covariate.showAll", sortedUp: "flow.covariate.sortedUp", sortedDown: "flow.covariate.sortedDown", label: "flow.covariate.label" } });
  };
})();
