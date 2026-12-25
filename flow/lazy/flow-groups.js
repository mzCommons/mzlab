// @ts-check
// Flow (administrator mode): the rows of one RT gathered under a group in the feature table view, from the edges of features.companions (`companions/1`, unit mass).
// A group is the rows linked by `companion_of` (each row names its parent; the chain ends at a row without one); nothing is removed or summed: the view only
// orders the rows, shows one row per group when asked, and names the members. The map draws the members of a group with one shape (mappa-feat.js).
// The formula groups of tp_table (`formula_groups` of tptab/1, written by the engine) work the same way: one row per formula, every peak and the summed areas one click away.
(() => {
  "use strict";
  const G = /** @type {any} */ (globalThis), F = G.FLOW;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => (G.I18N ? G.I18N.t(k, p) : k);

  /** row id -> the id that ends its chain of `companion_of`, for the rows linked to at least one other (a loop stops where it started) @param {any} doc companions/1 @returns {Map<number, number> | null} */
  F.rtGroups = doc => {
    if (!doc || !Array.isArray(doc.id) || !Array.isArray(doc.companion_of)) return null;
    /** @type {Map<number, number | null>} */ const up = new Map(doc.id.map((/** @type {number} */ id, /** @type {number} */ i) => [id, doc.companion_of[i] ?? null]));
    /** @type {Map<number, number>} */ const root = new Map(), size = new Map();
    for (const id of up.keys()) {
      let r = id; const seen = new Set([r]);
      for (let n = up.get(r); n != null && up.has(n) && !seen.has(n); n = up.get(r)) { r = n; seen.add(r); }
      root.set(id, r); size.set(r, (size.get(r) || 0) + 1);
    }
    for (const [id, r] of root) if ((size.get(r) || 0) < 2) root.delete(id);
    return root;
  };

  /** the column «Group» and the tab «Group» for PIPET.mount: the group number, its member count and the class they share (or «mixed») on the tallest ion; «↳ G3» on the others */
  F.groupHooks = () => ({
    extraCols: [{ key: "group", label: T("flow.grp.col"), sort: (/** @type {any} */ r) => (r.grp == null ? 1e9 : r.grp * 2 + (r.ghead ? 0 : 1)), cell: (/** @type {any} */ r) => cellText(r), text: (/** @type {any} */ r) => cellText(r) }],
    extraTabs: [{ key: "group", label: T("flow.grp.col"), fill: (/** @type {HTMLElement} */ panel, /** @type {any} */ r) => {
      const { el } = F;
      if (r.grp == null) { panel.append(el("p", { class: "fl-note", text: T("flow.grp.none") })); return; }
      const m = /** @type {any[]} */ (r.gmembers || []);
      panel.append(el("p", { text: T("flow.grp.n", { g: r.grp, n: m.length }) }),
        el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": T("flow.grp.col") }, el("table", { class: "flx-table" },
          el("thead", {}, el("tr", {}, ...["ID", "m/z", "RT (min)", T("flow.grp.max")].map(h => el("th", { scope: "col", text: h })))),
          el("tbody", {}, ...m.map((/** @type {any} */ x) => el("tr", {}, el("td", { text: String(x.id) + (x.ghead ? " ★" : "") }), el("td", { text: Number(x.mz).toFixed(4) }), el("td", { text: Number(x.rt).toFixed(2) }), el("td", { text: Math.max(0, ...x.areas).toPrecision(3) })))))));
    } }],
  });
  /** tptab/1 → the formula groups of two or more shown rows, as `formula_groups` of the engine wrote them (id, formula, rows, rt), each with the times of the table (the time 0 first, when the
   * record has it), the series of each time (empty with one) and the area of the group at each time (the member rows' `series` added up: the engine keeps the areas in the rows; null when a member was not measured there, because the sum would be too small); null when there are none @param {any} tp @returns {any[] | null} */
  F.formulaGroups = tp => {
    const gs = tp && Array.isArray(tp.formula_groups) ? tp.formula_groups.filter((/** @type {any} */ g) => g && Array.isArray(g.rows) && g.rows.length > 1) : [];
    if (!gs.length) return null;
    const zero = (/** @type {any} */ x) => (x && x.t0_areas) || [], n0 = zero((tp.rows || [])[0]).length;
    const by = new Map((tp.rows || []).map((/** @type {any} */ r) => [r.id, [...zero(r), ...(r.series || [])]])), times = n0 ? [...Array(n0).fill(0), ...tp.times] : tp.times || [];
    const names = tp.time_series ? [...Array.from({ length: n0 }, (_, k) => (tp.t0_series || [])[k] || ""), ...tp.time_series] : [];
    return gs.map((/** @type {any} */ g) => ({ ...g, times, names, series: times.map((/** @type {number} */ _, /** @type {number} */ k) => g.rows.reduce((/** @type {number | null} */ sum, /** @type {number} */ id) => { const a = (by.get(id) || [])[k]; return sum === null || a === null ? null : sum + (Number(a) || 0); }, 0)) }));
  };

  /** the column «Formula» and the tab «Formula» for PIPET.mount: on the tallest peak of a formula its number, formula and peaks; «↳ F3» on the others; the tab lists every peak and the summed area in time */
  F.formulaHooks = () => ({
    extraCols: [{ key: "fgroup", label: T("flow.fgrp.col"), sort: (/** @type {any} */ r) => (r.fgrp == null ? 1e9 : r.fgrp * 2 + (r.fhead ? 0 : 1)), cell: (/** @type {any} */ r) => fCell(r), text: (/** @type {any} */ r) => fCell(r) }],
    extraTabs: [{ key: "fgroup", label: T("flow.fgrp.col"), fill: (/** @type {HTMLElement} */ panel, /** @type {any} */ r) => {
      const { el } = F, g = r.fdoc, tab = (/** @type {string} */ label, /** @type {string[]} */ head, /** @type {string[][]} */ rows) => el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": label }, el("table", { class: "flx-table" },
        el("thead", {}, el("tr", {}, ...head.map(h => el("th", { scope: "col", text: h })))), el("tbody", {}, ...rows.map(c => el("tr", {}, ...c.map(t => el("td", { text: t })))))));
      if (!g) { panel.append(el("p", { class: "fl-note", text: T("flow.fgrp.none") })); return; }
      const m = /** @type {any[]} */ (r.fmembers || []), when = /** @type {number[]} */ (g.times || []), ser = /** @type {(number | null)[]} */ (g.series || []), who = /** @type {string[]} */ (g.names || []);
      panel.append(el("p", { text: T("flow.fgrp.n", { f: g.id, formula: g.formula, n: m.length }) }),
        tab(T("flow.fgrp.col"), ["ID", "m/z", "RT (min)", T("flow.grp.max")], m.map(x => [String(x.id) + (x.fhead ? " ★" : ""), Number(x.mz).toFixed(4), Number(x.rt).toFixed(2), fArea(Math.max(0, ...x.areas))])),
        ...(when.length && ser.length ? [el("p", { class: "fl-note", text: T("flow.fgrp.sum") }), tab(T("flow.fgrp.sum"), ["Time (min)", ...(who.length ? [T("flow.kin.col.series")] : []), T("flow.fgrp.area")], when.map((t, i) => [String(t), ...(who.length ? [who[i] || ""] : []), ser[i] === null ? T("flow.report.why.unmeasured") : fArea(Number(ser[i]) || 0)]))] : []));
    } }],
  });
  /** an area as a whole number, with four figures when it is small (some instruments write intensities under 1) */
  const fArea = (/** @type {number} */ v) => String(v < 1000 ? Number(v.toPrecision(4)) : Math.round(v));
  const fCell = (/** @type {any} */ r) => (r.fgrp == null ? "" : r.fhead ? T("flow.fgrp.head", { g: r.fgrp, formula: r.fdoc ? r.fdoc.formula : "", n: r.fsize }) : "↳ F" + r.fgrp);
  const cellText = (/** @type {any} */ r) => (r.grp == null ? "" : r.ghead ? T("flow.grp.head", { g: r.grp, n: r.gsize, cls: r.gcls ?? T("flow.grp.mixed") }).trim() : "↳ G" + r.grp);
})();
