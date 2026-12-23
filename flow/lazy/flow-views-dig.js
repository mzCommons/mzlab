// @ts-check
// Flow (administrator mode): the view of the JSON of tp.dig_lr (the low-resolution Dig): the peak checks and shape gates of the run, one line per row (product, kind,
// m/z, RT, score, label, points with a peak, points the shape gates forced), then the points of the row chosen with their state, S/N and `shape_checks`. It only shows
// what the step wrote (the JSON stays the file of the run); every text is a `flow.dig.*` key.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW;
  const MAX_ROWS = 500;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = /** @type {any} */ (globalThis).I18N; return I ? I.t(k, p) : k; };
  const fx = (/** @type {any} */ n, /** @type {number} */ d) => (n === null || n === undefined || n === "" || !Number.isFinite(Number(n)) ? "" : Number(n).toFixed(d));
  const txt = (/** @type {any} */ v) => (v === null || v === undefined ? "" : String(v));
  /** the gates of `ShapeGates` by the name their checks carry: setting key and text key */
  const GATES = /** @type {Record<string, [string, string]>} */ ({ half_pts: ["min_half", "flow.dig.gate.half"], fwhm_s: ["max_fwhm", "flow.dig.gate.fwhm"], asym: ["max_asym", "flow.dig.gate.asym"] });
  /** a point the shape gates rejected: at least one check missed @param {any} p */
  const missed = p => Array.isArray(p.shape_checks) && p.shape_checks.some((/** @type {any} */ c) => c.pass === false);
  /** a Dig document: rows, settings and the parent check of `lr::summary` @param {any} d */
  F.isDig = d => !!d && Array.isArray(d.rows) && !!d.settings && typeof d.settings === "object" && "parent_ok" in d;

  /** one check in words: «Scans over half height 2 (at least 4): missed» @param {any} c */
  const checkText = c => {
    const name = GATES[c.name] ? T(GATES[c.name][1]) : String(c.name), value = c.value === null || c.value === undefined ? T("flow.dig.none") : String(c.value);
    const limit = c.limit === null || c.limit === undefined ? T("flow.dig.off") : T(c.op === ">=" ? "flow.dig.atLeast" : "flow.dig.atMost", { limit: c.limit });
    return T("flow.dig.check", { name, value, limit, verdict: T(c.pass ? "flow.dig.passed" : "flow.dig.missed") });
  };

  /** the line of the shape gates of the settings: every limit, or «off» when none is set @param {any} s */
  const gatesLine = s => {
    const on = Object.values(GATES).some(([k]) => Number(s[k]) > 0);
    if (!on) return T("flow.dig.gatesOff");
    const lim = (/** @type {string} */ k) => (Number(s[k]) > 0 ? String(s[k]) : T("flow.dig.off"));
    return T("flow.dig.gates", { min_half: lim("min_half"), max_fwhm: Number(s.max_fwhm) > 0 ? T("flow.dig.seconds", { v: s.max_fwhm }) : T("flow.dig.off"), max_asym: lim("max_asym") });
  };

  /** the table of the points of row `r` @param {HTMLElement} slot @param {any} r @param {boolean} gated */
  const points = (slot, r, gated) => {
    const { el } = F, pts = /** @type {any[]} */ (r.points || []), caption = T("flow.dig.points", { name: txt(r.tp_name) || txt(r.name), n: pts.length });
    const head = ["flow.dig.col.file", "flow.dig.col.role", "flow.dig.col.time", "flow.dig.col.area", "flow.dig.col.snr", "flow.dig.col.state", ...(gated ? ["flow.dig.col.shape"] : [])];
    const shape = (/** @type {any} */ p) => {
      const cs = /** @type {any[]} */ (p.shape_checks || []);
      return cs.length ? el("ul", { class: "fl-dig-checks" }, ...cs.map(c => el("li", { "data-check": String(c.name), "data-pass": String(!!c.pass), text: checkText(c) }))) : el("span", { text: T("flow.dig.notChecked") });
    };
    slot.replaceChildren(pts.length
      ? el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": caption, "data-dig": "points" }, el("table", { class: "flx-table" }, el("caption", { text: caption }),
        el("thead", {}, el("tr", {}, ...head.map(k => el("th", { scope: "col", text: T(k) })))),
        el("tbody", {}, ...pts.map(p => el("tr", { "data-file": txt(p.file), "data-state": txt(p.state), ...(missed(p) ? { "data-shape": "missed" } : {}) },
          el("td", { text: txt(p.file) }), el("td", { text: txt(p.role) }), el("td", { class: "num", text: fx(p.time, 2) }), el("td", { class: "num", text: fx(p.area, 0) }),
          el("td", { class: "num", text: fx(p.snr, 1) }), el("td", { text: txt(p.state) }), ...(gated ? [el("td", {}, shape(p))] : []))))))
      : el("p", { class: "fl-note", "data-dig": "points", text: T("flow.dig.noPoints", { name: txt(r.tp_name) || txt(r.name) }) }));
  };

  /** the view of a Dig document @param {HTMLElement} host @param {any} item */
  const open = async (host, item) => {
    const { el } = F;
    let doc = null;
    try { doc = JSON.parse(await item.text()); } catch (_) { /* told below */ }
    if (!F.isDig(doc)) { host.append(el("p", { class: "fl-note", role: "alert", text: T("flow.dig.wrong", { label: item.label }) })); return; }
    const rows = /** @type {any[]} */ (doc.rows), s = doc.settings, par = doc.parent || {}, gated = Object.values(GATES).some(([k]) => Number(s[k]) > 0);
    const forced = (/** @type {any} */ r) => (r.points || []).filter(missed).length;
    host.append(el("p", { class: "fl-note", "data-dig": "counts", text: T("flow.dig.counts", { rows: rows.length, candidates: rows.filter(r => r.kind === "candidate").length, unexpected: rows.filter(r => r.kind === "unexpected").length, mz: fx(par.mz, 4) }) }),
      ...(doc.parent_ok === false ? [el("p", { class: "fl-note", "data-dig": "parent", text: T("flow.dig.parentMissing") })] : []),
      el("p", { class: "fl-note", "data-dig": "checks", text: T("flow.dig.checks", { min_snr: s.min_snr, max_fwhm_s: s.max_fwhm_s, min_points: s.min_points }) }),
      el("p", { class: "fl-note", "data-dig": "gates", text: gatesLine(s) }),
      el("p", { class: "fl-note", text: T("flow.dig.files") }));
    if (!rows.length) { host.append(el("p", { class: "fl-note", "data-dig": "none", text: T("flow.dig.noRows") })); return; }
    // the row shown first: the first one with a point the shape gates forced, else the first row
    let pick = Math.max(0, rows.findIndex(r => forced(r) > 0)), all = false;
    const body = el("tbody", {}), caption = el("caption", { text: "" }), more = el("p", { class: "fl-note" }), slot = el("div", { "data-dig": "detail" });
    const head = ["flow.dig.col.product", "flow.dig.col.kind", "flow.dig.col.mz", "flow.dig.col.rt", "flow.dig.col.score", "flow.dig.col.label", "flow.dig.col.kPoints", ...(gated ? ["flow.dig.col.forced"] : [])];
    const draw = () => {
      const shown = all ? rows : rows.slice(0, MAX_ROWS);
      caption.textContent = T("flow.dig.rows", { shown: shown.length, total: rows.length });
      body.replaceChildren(...shown.map((r, i) => {
        const name = txt(r.tp_name) || txt(r.name);
        return el("tr", { "data-row": txt(r.id) },
          el("td", {}, el("button", { type: "button", class: "fl-b", "aria-pressed": String(i === pick), title: T("flow.dig.showPoints", { name }), text: name, onclick: () => { pick = i; draw(); } })),
          el("td", { text: T(r.kind === "candidate" ? "flow.dig.kind.candidate" : r.kind === "unexpected" ? "flow.dig.kind.unexpected" : txt(r.kind)) }),
          el("td", { class: "num", text: fx(r.mz, 4) }), el("td", { class: "num", text: fx(r.ref_rt, 2) }), el("td", { class: "num", text: txt(r.score) }), el("td", { text: txt(r.label) }),
          el("td", { class: "num", text: txt(r.k_points) }), ...(gated ? [el("td", { class: "num", text: String(forced(r)) })] : []));
      }));
      more.replaceChildren(...(shown.length < rows.length ? [F.btn("table", T("flow.dig.showAll", { total: rows.length }), () => { all = true; draw(); }, T("flow.dig.showAll", { total: rows.length }))] : []));
      points(slot, rows[pick], gated);
    };
    host.append(el("div", { class: "flx-tablewrap", tabindex: 0, role: "region", "aria-label": T("flow.dig.rowsLabel", { label: item.label }), "data-dig": "rows" },
      el("table", { class: "flx-table" }, caption, el("thead", {}, el("tr", {}, ...head.map(k => el("th", { scope: "col", text: T(k) })))), body)), more, slot);
    draw();
  };

  F.registerView({ id: "dig", get title() { return T("flow.dig.title"); }, types: ["report"], accepts: (/** @type {any} */ item) => /(^|\.)dig\.json$/i.test(item.label), open });
  F.openDig = open;      // a run names the file after its step (`<id>.json`): the run report view knows the document by what it holds and hands it here
  // the run report view takes any .json of the type: this one, which takes only a (.)dig.json, must be asked first
  F.VIEWS.unshift(/** @type {any} */ (F.VIEWS.pop()));
})();
