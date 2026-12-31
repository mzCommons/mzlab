// @ts-check
// Flow (administrator mode): the view of a competition/1 (quant.competition): the rate of every run against the probe concentration, blank and sample with their own mark and line, the fitted
// curve (saturation) or line (slope) of each matrix, K or the slope, the scavenging rates and their difference with the interval, then the equations, units, skipped runs, choices and warnings.
// Every number is read from the document; only the curve is drawn from rmax and K, or from the slope. The run report view hands the document here (flow-report.js). Texts: flow.comp.* keys.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const { svgEl: sv, ticks } = F;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = G.I18N; return I ? I.t(k, p) : k; };
  const num = (/** @type {any} */ n) => (n === null || n === undefined || !Number.isFinite(Number(n)) ? "–" : Number(Number(n).toPrecision(4)).toString());
  const range = (/** @type {any} */ p) => (Array.isArray(p) ? T("flow.comp.range", { lo: num(p[0]), hi: num(p[1]) }) : "–");
  const MATRIX = /** @type {Record<string, string>} */ ({ blank: "flow.comp.blank", sample: "flow.comp.sample" });
  const MODEL = /** @type {Record<string, string>} */ ({ saturation: "flow.comp.model.saturation", slope: "flow.comp.model.slope", plateau: "flow.comp.model.plateau", unresolved: "flow.comp.model.unresolved" });
  const word = (/** @type {Record<string, string>} */ m, /** @type {any} */ v) => (m[String(v)] ? T(m[String(v)]) : String(v));
  // the matrices differ by shape and by dash, not by colour alone
  const STYLE = /** @type {Record<string, { d: string, colour: string, dash: string }>} */ ({
    blank: { d: "M-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0", colour: "var(--gv1)", dash: "" },
    sample: { d: "M-4 -4h8v8h-8z", colour: "var(--gv2)", dash: "6 4" },
  });
  const styleOf = (/** @type {string} */ m) => STYLE[m] || STYLE.blank;

  /** the rate the fit of a matrix gives at a concentration; null when the document holds no curve for it (plateau, unresolved) @param {any} m @param {number} c */
  const curveAt = (m, c) => (m.model === "saturation" ? m.rmax * c / (c + m.k) : m.model === "slope" ? m.slope * c : null);

  /** the chart: rate against concentration, with the interval of every run @param {HTMLElement} host @param {any} doc @param {string} label */
  const chart = (host, doc, label) => {
    const { el } = F, u = doc.units || {}, runs = /** @type {any[]} */ (doc.runs || []), matrices = /** @type {any[]} */ (doc.matrices || []);
    if (!runs.length) return;
    const W = 640, L = 72, R = 12, T0 = 12, PH = 260, B = 40, H = T0 + PH + B;
    const hi = Math.max(...runs.map(r => Number(r.concentration) || 0)) * 1.05 || 1;
    const top = Math.max(0, ...runs.map(r => Number(r.interval ? r.interval[1] : r.rate) || 0), ...matrices.map(m => curveAt(m, hi) || 0)) * 1.08 || 1;
    const x = (/** @type {number} */ c) => L + c / hi * (W - L - R), y = (/** @type {number} */ v) => T0 + (1 - Math.min(Math.max(v, 0), top) / top) * PH, base = T0 + PH;
    const title = T("flow.comp.chart", { label });
    const svg = sv("svg", { viewBox: `0 0 ${W} ${H}`, class: "flx-sticks", role: "img", "aria-label": title, "data-comp": "chart" });
    svg.append(sv("line", { x1: L, y1: base, x2: W - R, y2: base, class: "flx-ax" }), sv("line", { x1: L, y1: T0, x2: L, y2: base, class: "flx-ax" }));
    for (const t of ticks(0, hi, 6)) { const e = sv("text", { x: x(t), y: base + 14, "text-anchor": "middle", class: "flx-tick" }); e.textContent = String(t); svg.append(e); }
    for (const t of ticks(0, top, 4)) { const e = sv("text", { x: L - 5, y: y(t) + 4, "text-anchor": "end", class: "flx-tick" }); e.textContent = num(t); svg.append(e); }
    const xt = sv("text", { x: (L + W - R) / 2, y: base + 30, "text-anchor": "middle", class: "flx-tick" }); xt.textContent = T("flow.comp.xl", { unit: u.concentration || "" });
    const yt = sv("text", { x: 12, y: T0 + PH / 2, "text-anchor": "middle", class: "flx-tick", transform: `rotate(-90 12 ${T0 + PH / 2})` }); yt.textContent = T("flow.comp.yl", { unit: u.rate || "" });
    svg.append(xt, yt);
    for (const m of matrices) {
      const s = styleOf(m.matrix), pts = [];
      for (let i = 0; i <= 100; i++) { const c = hi * i / 100, v = curveAt(m, c); if (v !== null && Number.isFinite(v) && v <= top) pts.push(`${x(c).toFixed(1)},${y(v).toFixed(1)}`); }
      if (pts.length > 1) svg.append(sv("polyline", { points: pts.join(" "), fill: "none", stroke: s.colour, "stroke-width": 1.6, "stroke-dasharray": s.dash, "data-comp": "curve", "data-matrix": m.matrix }, T("flow.comp.curve", { matrix: word(MATRIX, m.matrix), model: word(MODEL, m.model) })));
    }
    for (const r of runs) {
      const s = styleOf(r.matrix), cx = x(Number(r.concentration) || 0);
      if (r.interval) svg.append(sv("line", { x1: cx, y1: y(r.interval[0]), x2: cx, y2: y(r.interval[1]), stroke: s.colour, "stroke-width": 1, "data-comp": "interval" }));
      const g = sv("g", { transform: `translate(${cx.toFixed(1)} ${y(r.rate).toFixed(1)})`, "data-comp": "run", "data-matrix": r.matrix },
        T("flow.comp.point", { run: r.run, matrix: word(MATRIX, r.matrix), c: num(r.concentration), cu: u.concentration || "", rate: num(r.rate), ru: u.rate || "" }));
      g.append(sv("path", { d: s.d, fill: s.colour, stroke: s.colour }));
      svg.append(g);
    }
    const key = el("ul", { class: "fl-note", "aria-label": T("flow.comp.legend"), style: "list-style:none;display:flex;flex-wrap:wrap;gap:4px 12px;padding:0;margin:4px 0" },
      ...matrices.map(m => { const s = styleOf(m.matrix), i = sv("svg", { width: 30, height: 14, viewBox: "-15 -7 30 14", "aria-hidden": "true" });
        i.append(sv("line", { x1: -14, y1: 0, x2: 14, y2: 0, stroke: s.colour, "stroke-width": 1.6, "stroke-dasharray": s.dash }), sv("path", { d: s.d, fill: s.colour, stroke: s.colour })); return el("li", {}, i, ` ${word(MATRIX, m.matrix)}`); }));
    const box = el("figure", { class: "flx-one", "data-comp": "figure" });
    box.append(el("figcaption", { class: "fl-note", text: title }), key, svg);
    host.append(box);
    const head = [T("flow.comp.col.run"), T("flow.comp.col.matrix"), T("flow.comp.col.conc", { unit: u.concentration || "" }), T("flow.comp.col.n"), T("flow.comp.col.rate", { unit: u.rate || "" }), T("flow.comp.col.se"), T("flow.comp.col.interval")];
    const rows = runs.map(r => [r.run, word(MATRIX, r.matrix), num(r.concentration), String(r.n), num(r.rate), num(r.se), range(r.interval)]);
    if (G.TDATI) { G.TDATI.addButton(svg, () => ({ title, head, rows, rowHeader: false })); G.TDATI.describe(svg, title); const b = /** @type {HTMLElement | undefined} */ (/** @type {any} */ (svg)._tdBtn); if (b) { b.style.minHeight = "32px"; b.style.minWidth = "32px"; } }
    else F.drawTable(box, { caption: title, head, rows, label: title });
  };

  /** one row per matrix (K or slope, scavenging rate), then the difference of the two @param {HTMLElement} host @param {any} doc */
  const results = (host, doc) => {
    const { el } = F, u = doc.units || {}, matrices = /** @type {any[]} */ (doc.matrices || []);
    F.drawTable(host, { caption: T("flow.comp.fits"), label: T("flow.comp.fits"),
      head: [T("flow.comp.col.matrix"), T("flow.comp.col.runs"), T("flow.comp.col.model"), T("flow.comp.col.k", { unit: u.concentration || "" }), T("flow.comp.col.kInterval"),
        T("flow.comp.col.slope", { unit: u.slope || "" }), T("flow.comp.col.slopeInterval"), T("flow.comp.col.scav", { unit: u.scavenging || "" }), T("flow.comp.col.scavInterval")],
      rows: matrices.map(m => [word(MATRIX, m.matrix), String(m.n), word(MODEL, m.model), num(m.k), range(m.k_interval), num(m.slope), range(m.slope_interval), num(m.scavenging), range(m.scavenging_interval)]) });
    const d = doc.difference;
    const say = !d ? T("flow.comp.noDifference") : d.difference === undefined ? T("flow.comp.noProbeK")
      : T("flow.comp.difference", { d: num(d.difference), lo: num(d.interval[0]), hi: num(d.interval[1]), unit: u.scavenging || "", blank: num(d.scavenging[0]), sample: num(d.scavenging[1]),
        how: T(d.maximum === "shared" ? "flow.comp.shared" : "flow.comp.separate") });
    host.append(el("p", { class: "fl-note", "data-comp": "difference", text: say }));
  };

  /** a titled list, when it holds something @param {HTMLElement} host @param {string} key @param {string} title @param {string[]} lines */
  const list = (host, key, title, lines) => {
    const { el } = F;
    if (lines.length) host.append(el("p", { class: "fl-note", text: title }), el("ul", { class: "fl-note", "aria-label": title, "data-comp": key }, ...lines.map(t => el("li", { text: t }))));
  };

  /** competition/1 → warnings, chart, fits and difference, equations, units, skipped runs, choices @param {HTMLElement} host @param {any} doc @param {string} label */
  F.openCompetition = (/** @type {HTMLElement} */ host, /** @type {any} */ doc, /** @type {string} */ label) => {
    const { el } = F;
    if (!doc || doc.format !== "competition/1") { host.append(el("p", { class: "fl-note", role: "alert", text: T("flow.comp.wrong", { label }) })); return; }
    const u = doc.units || {}, p = doc.params || {};
    list(host, "warnings", T("flow.comp.warnings"), (doc.warnings || []).map((/** @type {string} */ k) => (F.message ? F.message({ key: k, params: {} }) : k)));
    chart(host, doc, label);
    results(host, doc);
    list(host, "equations", T("flow.comp.equations"), Object.values(doc.equations || {}).map(String));
    host.append(el("p", { class: "fl-note", "data-comp": "units", text: T("flow.comp.units", { c: u.concentration || "", t: u.time || "", k: u.probe_k || "" }) }));
    if (p.probe_k > 0) host.append(el("p", { class: "fl-note", "data-comp": "probe", text: T("flow.comp.probe", { k: num(p.probe_k), unit: u.probe_k || "", source: p.probe_source || "" }) }));
    list(host, "skipped", T("flow.comp.skipped"), (doc.skipped || []).map(String));
    if (doc.points_without_area) host.append(el("p", { class: "fl-note", "data-comp": "noArea", text: T("flow.comp.noArea", { n: doc.points_without_area }) }));
    list(host, "choices", T("flow.comp.choices"), (doc.choices || []).map(String));
  };

  // the block of a «Competition kinetics» node: the document the last run in this browser kept in OPFS (mzlab/flow/<id>.json, flow-web-quant.js)
  F.extraResults.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const id = (node.ids || []).find((/** @type {string} */ i) => { const inst = F.instanceOf(S.plan, i); return inst && String(inst.step).split("@")[0] === "quant.competition"; });
    if (!id) return null;
    const slot = F.el("div", { class: "fl-results", "data-comp": "kept" }), name = id + ".json";
    (async () => {
      let d = await navigator.storage.getDirectory();
      for (const p of ["mzlab", "flow"]) d = await d.getDirectoryHandle(p);
      const h = await d.getFileHandle(name), item = { type: "report", label: name, text: async () => (await h.getFile()).text() };
      slot.append(F.btn("file", T("flow.comp.open", { name }), () => { S.results = S.results || {}; S.results[id] = [...(S.results[id] || []).filter((/** @type {any} */ r) => r.label !== name), item]; F.openResult(item); }, name));
    })().catch(() => { /* nothing kept yet */ });
    return slot;
  });
})();
