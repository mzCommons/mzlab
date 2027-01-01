// @ts-check
// Two reports of Flow as tables: blanks and carry-over, and the batch quality with its run chart. Every number and every reason is the engine's
// (flow_reports/blank.rs, quality.rs): nothing is computed here. An injection opens its trace with flow-evidence.js.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, { node, button } = U, SIZE = 25, NS = "http://www.w3.org/2000/svg";
  const t = (/** @type {string} */ key) => I18N.t(`flow.report.${key}`);
  /** @typedef {{ uid: string, row?: string }} Injection a cell that names one injection, or several; `row` when it is not the row of the line */
  /** @typedef {string | number | null | undefined | Injection | Injection[]} Cell */
  /** @typedef {{ cells: Cell[], row: string, flagged?: boolean, series?: any }} Line */
  /** @typedef {{ files: Map<string, any>, names: Map<string, string>, place: Map<string, any> }} Ctx */

  const shown = (/** @type {any} */ v) => v === null || v === undefined || v === "" ? "—" : typeof v === "number" ? String(Number(v.toPrecision(6))) : String(v);
  /** The ticks at `lo`, the middle and `hi` as [value, label]: three digits, more while a label would sit off its place, so a narrow range (a retention time, an m/z) never reads one number three times. */
  const ticks = (/** @type {number} */ lo, /** @type {number} */ hi) => {
    const at = [lo, (lo + hi) / 2, hi];
    let digits = 3;
    while (digits < 15 && at.some(v => Math.abs(Number(v.toPrecision(digits)) - v) > (hi - lo) / 50)) digits++;
    return at.map(v => /** @type {[number, string]} */ ([v, String(Number(v.toPrecision(digits)))]));
  };
  /** the words of a reason of the engine; a code without words is shown as it is @param {string} code */
  const why = code => { const key = `flow.report.why.${code}`, words = I18N.t(key); return words === key ? code.replaceAll("_", " ") : words; };
  const whys = (/** @type {string[]} */ codes) => [...new Set(codes || [])].map(why).join("; ");
  const nameOf = (/** @type {Ctx} */ c, /** @type {string} */ uid) => c.files.get(uid)?.file ?? uid;
  const plain = (/** @type {Ctx} */ c, /** @type {Cell} */ v) => Array.isArray(v) ? v.map(i => nameOf(c, i.uid)).join("; ") : v && typeof v === "object" ? nameOf(c, v.uid) : v === null || v === undefined ? "" : String(v);

  /** one injection: a button that opens its trace at the m/z of the signal, or its QC trace when the signal has no m/z; the bare name when the file is not open
   * @param {Ctx} c @param {string} uid @param {string} row @param {HTMLElement} status */
  function injection(c, uid, row, status) {
    const name = nameOf(c, uid), at = U.evidence.at(name, c.place.get(row));
    const kind = U.evidence.kinds(at)[0];
    if (!kind) return node("span", name);
    const b = button(name, async () => { status.textContent = (await U.evidence.open({ kind, ...at })) ? "" : t("openFailed"); });
    b.title = t(kind === "xic" ? "openXic" : "openQc") + " · " + name;
    return b;
  }

  /** @param {HTMLElement} td @param {Cell} v @param {Ctx} c @param {string} row @param {HTMLElement} status */
  function fill(td, v, c, row, status) {
    if (v === null || typeof v !== "object") { td.textContent = shown(v); return; }
    const all = Array.isArray(v) ? v : [v];
    if (!all.length) td.textContent = "—";
    for (const i of all) td.append(injection(c, i.uid, i.row ?? row, status));
  }

  /** A table with a filter and pages. The first column is the signal. `pick` makes it a button.
   * @param {HTMLElement} host @param {{ id: string, head: string[], lines: Line[], c: Ctx, pick?: (line: Line) => void, all?: boolean }} o `all`: open with every line, flagged or not */
  function table(host, { id, head, lines, c, pick, all = false }) {
    const box = node("details"), search = document.createElement("input"), count = node("p"), status = node("p"), frame = node("div");
    const only = document.createElement("input"), flags = lines.filter(l => l.flagged).length;
    let offset = 0, now = lines;
    const back = button(t("previous"), () => { offset -= SIZE; draw(); }), next = button(t("next"), () => { offset += SIZE; draw(); });
    const labels = head.map(t);
    for (const p of [count, status]) p.setAttribute("role", "status");
    search.type = "search";
    search.placeholder = t("filter");
    search.setAttribute("aria-label", `${t("filter")} · ${t(id)}`);
    only.type = "checkbox";
    only.checked = flags > 0 && !all;
    const label = node("label");
    label.className = "flow-check";
    label.append(only, node("span", t("onlyFlagged")));
    frame.tabIndex = 0;
    frame.style.overflow = "auto";
    frame.setAttribute("role", "region");
    frame.setAttribute("aria-label", t(id));
    const filter = () => {
      const q = search.value.toLowerCase().trim();
      now = lines.filter(l => (!only.checked || l.flagged) && (!q || [l.row, plain(c, l.cells[0])].some(v => v.toLowerCase().includes(q))));
      offset = 0;
      draw();
    };
    search.oninput = only.onchange = filter;
    box.append(node("summary", `${t(id)} · ${lines.length}${flags ? ` · ${flags} ${t("flagged")}` : ""}`));
    box.ontoggle = () => {
      if (!box.open || frame.childNodes.length) return;
      box.append(search, ...(flags ? [label] : []), count, status, frame, back, next);
      filter();
    };
    host.append(box);
    function draw() {
      const grid = document.createElement("table"), top = grid.createTHead().insertRow(), body = grid.createTBody();
      for (const name of labels) { const th = /** @type {HTMLTableCellElement} */ (node("th", name)); th.scope = "col"; top.append(th); }
      for (const l of now.slice(offset, offset + SIZE)) {
        const tr = body.insertRow(), th = /** @type {HTMLTableCellElement} */ (node("th"));
        th.scope = "row";
        th.append(pick ? button(plain(c, l.cells[0]), () => pick(l)) : plain(c, l.cells[0]));
        tr.append(th);
        for (const v of l.cells.slice(1)) fill(tr.insertCell(), v, c, l.row, status);
      }
      frame.replaceChildren(grid);
      count.textContent = `${now.length} / ${lines.length}`;
      back.disabled = offset === 0;
      next.disabled = offset + SIZE >= now.length;
      back.hidden = next.hidden = now.length <= SIZE;
    }
    return box;
  }

  const signal = (/** @type {Ctx} */ c, /** @type {string} */ row) => c.names.get(row) || row;

  /** @param {HTMLElement} host @param {any} payload @param {Ctx} c */
  function blank(host, payload, c) {
    /** @type {Line[]} */ const blanks = [], residuals = [];
    const share = (/** @type {any} */ n) => `${n.detected} ${t("of")} ${n.eligible}`;
    for (const r of payload.rows) for (const g of r.groups) {
      const known = r.known_background ? String(r.known_background.source ?? t("yes")) : "";
      for (const [type, b] of /** @type {[string, any][]} */ (Object.entries(g.blanks))) {
        // a type of blank the group has no usable injection of is one line in the JSON, not a line here
        if (!b.counts.eligible) continue;
        blanks.push({ row: r.row_uid, cells: [signal(c, r.row_uid), g.batch, g.method, t("blank." + type), share(b.counts), b.counts.area, share(g.sample), g.sample.area, b.sample_to_blank, noteOf(b.reason), known] });
      }
      for (const x of g.carryover) residuals.push({ row: r.row_uid, cells: [signal(c, r.row_uid), g.batch, g.method, { uid: x.file_uid }, t("blank." + x.blank_kind),
        x.previous_file_uid ? { uid: x.previous_file_uid } : null, x.position, x.carryover_pct, noteOf(x.reason)] });
    }
    host.append(node("p", `${t("statistic")} · ${t(payload.statistic)}. ${t("blankNote")}`));
    table(host, { id: "blanks", c, lines: blanks, head: ["signalName", "batch", "methodName", "blankType", "blankCount", "blankArea", "sampleCount", "sampleArea", "ratio", "note", "background"] });
    table(host, { id: "carryover", c, lines: residuals, head: ["signalName", "batch", "methodName", "file", "blankType", "previousFile", "position", "residualPct", "note"] });
  }
  const noteOf = (/** @type {string} */ code) => code ? why(code) : "";

  /** @param {HTMLElement} host @param {any} payload @param {Ctx} c */
  function quality(host, payload, c) {
    /** @type {Line[]} */ const series = [], points = [], gaps = [];
    for (const s of payload.series) {
      const head = [signal(c, s.row_uid), s.batch, s.method, s.matrix, s.instrument, s.qc_kind], row = s.row_uid;
      const reasons = [...s.reasons, ...s.points.flatMap((/** @type {any} */ p) => p.reasons), ...s.intervals.flatMap((/** @type {any} */ v) => v.reasons)];
      series.push({ row, series: s, flagged: reasons.length > 0, cells: [...head, s.points.length, s.cv_pct, s.limit_version, whys(reasons)] });
      for (const p of s.points) points.push({ row, series: s, flagged: p.reasons.length > 0,
        cells: [...head, { uid: p.control.file_uid }, p.control.order, p.observed, p.corrected, p.step_pct, p.rt, p.ppm, p.residual, whys(p.reasons)] });
      for (const v of s.intervals) gaps.push({ row, series: s, flagged: v.reasons.length > 0,
        cells: [...head, v.from && { uid: v.from.file_uid }, v.to && { uid: v.to.file_uid }, v.samples.map((/** @type {any} */ f) => ({ uid: f.file_uid })), whys(v.reasons)] });
    }
    const chart = node("div"), group = ["signalName", "batch", "methodName", "matrix", "instrument", "controlType"];
    const pick = (/** @type {Line} */ l) => { run(chart, l.series, c); /** @type {HTMLElement | null} */ (chart.querySelector("h5"))?.focus(); };
    host.append(node("p", t("qualityNote")), chart);
    table(host, { id: "series", c, pick, lines: series, head: [...group, "controls", "cv", "limitVersion", "reasons"] });
    table(host, { id: "controlPoints", c, pick, lines: points, head: [...group, "file", "injectionOrder", "observed", "corrected", "stepPct", "rt", "ppm", "residual", "reasons"] });
    table(host, { id: "intervals", c, pick, lines: gaps, head: [...group, "from", "to", "exposed", "reasons"] });
    const left = payload.unresolved_group_or_order || [];
    if (left.length) table(host, { id: "unresolved", c, lines: left.map((/** @type {any} */ f) => ({ row: "", cells: [nameOf(c, f.file_uid), f.order] })), head: ["file", "injectionOrder"] });
    const first = series.find(l => l.flagged) || series[0];
    if (first) run(chart, first.series, c);
  }

  const svg = (/** @type {string} */ tag, /** @type {Record<string, any>} */ at, /** @type {string} */ words = "") => {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(at)) e.setAttribute(k, String(v));
    if (words) e.textContent = words;
    return e;
  };
  // what one chart can show: the field of a control, and the second series drawn apart from it
  const METRICS = /** @type {[string, string][]} */ ([["observed", "corrected"], ["rt", ""], ["ppm", ""], ["residual", ""]]);

  /** the run chart of one signal in one group of controls @param {HTMLElement} host @param {any} s @param {Ctx} c */
  function run(host, s, c) {
    const title = node("h5", `${t("runChart")} · ${[signal(c, s.row_uid), s.batch, s.method, s.matrix, s.instrument, s.qc_kind].filter(Boolean).join(" · ")}`);
    title.tabIndex = -1;
    const has = METRICS.filter(m => m.some(k => k && s.points.some((/** @type {any} */ p) => p[k] !== null)));
    host.replaceChildren(title);
    if (!has.length) { host.append(node("p", t("noControls"))); return; }
    const pick = document.createElement("select"), label = node("label", t("metric") + " "), figure = node("div");
    for (const [k] of has) pick.append(new Option(t(k), k));
    pick.setAttribute("aria-label", t("metric"));
    label.append(pick);
    label.hidden = has.length < 2;
    pick.onchange = () => draw(figure, s, /** @type {[string, string]} */ (has.find(m => m[0] === pick.value)), c);
    host.append(label, figure);
    draw(figure, s, has[0], c);
  }

  /** @param {HTMLElement} host @param {any} s @param {[string, string]} metric @param {Ctx} c */
  function draw(host, s, [main, second], c) {
    const W = 640, H = 240, L = 72, R = 12, T = 12, B = 36, all = s.points, keys = second ? [main, second] : [main];
    const values = all.flatMap((/** @type {any} */ p) => keys.map(k => p[k])).filter((/** @type {any} */ v) => v !== null);
    const orders = [...all.map((/** @type {any} */ p) => p.control.order), ...s.intervals.flatMap((/** @type {any} */ v) => v.samples.map((/** @type {any} */ f) => f.order))];
    const span = (/** @type {number[]} */ v) => { let a = Infinity, b = -Infinity; for (const n of v) { a = Math.min(a, n); b = Math.max(b, n); } const m = (b - a || Math.abs(a) || 1) * 0.08; return [a - m, b + m]; };
    const [x0, x1] = span(orders), [y0, y1] = span(values);
    const x = (/** @type {number} */ v) => L + (v - x0) / (x1 - x0) * (W - L - R), y = (/** @type {number} */ v) => T + (y1 - v) / (y1 - y0) * (H - T - B);
    const pic = svg("svg", { viewBox: `0 0 ${W} ${H}`, role: "img", "aria-label": `${t("runChart")}: ${t(main)}. ${all.length} ${t("controls")}. ${t("chartTable")}` });
    pic.style.cssText = "width:100%;max-width:60rem;color:var(--ink)";
    // the samples between two controls the engine gave a reason for
    for (const v of s.intervals) if (v.reasons.length && v.samples.length) {
      const a = x(v.from ? v.from.order : v.samples[0].order), b = x(v.to ? v.to.order : v.samples[v.samples.length - 1].order), band = svg("rect", { x: Math.min(a, b), y: T, width: Math.max(Math.abs(b - a), 2), height: H - T - B, fill: "var(--bad)", opacity: 0.12 });
      band.append(svg("title", {}, `${t("exposed")}: ${v.samples.map((/** @type {any} */ f) => nameOf(c, f.file_uid)).join(", ")}. ${whys(v.reasons)}`));
      pic.append(band);
    }
    const line = { stroke: "currentColor", "stroke-width": 1 }, words = { fill: "currentColor", "font-size": 12 };
    pic.append(svg("path", { d: `M${L} ${T}V${H - B}H${W - R}`, fill: "none", ...line }));
    for (const [v, label] of ticks(y0, y1)) pic.append(svg("text", { x: L - 6, y: y(v) + 4, "text-anchor": "end", ...words }, label));
    for (const v of new Set([all[0].control.order, all[all.length - 1].control.order])) pic.append(svg("text", { x: x(v), y: H - B + 15, "text-anchor": "middle", ...words }, String(v)));
    pic.append(svg("text", { x: (L + W - R) / 2, y: H - 4, "text-anchor": "middle", ...words }, t("injectionOrder")));
    // the corrected series first, so that the observed one stays on top
    for (const k of keys.slice().reverse()) {
      let d = "", pen = "M";
      for (const p of all) { if (p[k] === null) { pen = "M"; continue; } d += `${pen}${x(p.control.order).toFixed(1)} ${y(p[k]).toFixed(1)}`; pen = "L"; }
      const colour = k === second ? "var(--muted)" : "var(--accent)", n = k === second;
      pic.append(svg("path", { d, fill: "none", stroke: colour, "stroke-width": 1.5, ...(n ? { "stroke-dasharray": "5 4" } : {}) }));
      for (const p of all) {
        if (p[k] === null) continue;
        const cx = x(p.control.order), cy = y(p[k]), mark = n ? svg("rect", { x: cx - 4, y: cy - 4, width: 8, height: 8, fill: "var(--panel)", stroke: colour, "stroke-width": 1.6 }) : svg("circle", { cx, cy, r: 4, fill: colour });
        mark.append(svg("title", {}, `${nameOf(c, p.control.file_uid)}: ${t(k)} ${shown(p[k])}${p.reasons.length ? `. ${whys(p.reasons)}` : ""}`));
        if (!n && p.reasons.length) pic.append(svg("circle", { cx, cy, r: 8, fill: "none", stroke: "var(--bad)", "stroke-width": 2 }));
        pic.append(mark);
      }
    }
    for (const p of all) {
      if (p[main] !== null) continue;
      const cx = x(p.control.order), cy = H - B - 8, cross = svg("path", { d: `M${cx - 4} ${cy - 4}l8 8m0 -8l-8 8`, fill: "none", stroke: "var(--bad)", "stroke-width": 2 });
      cross.append(svg("title", {}, `${nameOf(c, p.control.file_uid)}: ${t("noValue")}`));
      pic.append(cross);
    }
    const keysUsed = keys.filter(k => all.some((/** @type {any} */ p) => p[k] !== null));
    host.replaceChildren(pic, node("p", [...keysUsed.map(k => `${k === second ? "□" : "●"} ${t(k)}`), `○ ${t("flaggedPoint")}`, `× ${t("noValue")}`, `▒ ${t("exposedBand")}`].join(" · ")));
  }

  // a view of another file adds itself here and builds on the same table
  U.reportViews = /** @type {Record<string, (host: HTMLElement, payload: any, c: Ctx) => void>} */ ({ blank, quality });
  U.reportKit = { table, signal, why, whys, svg, shown, nameOf, ticks };
  /** The view of a report, in `host`. @param {HTMLElement} host @param {string} id @param {any} payload @param {any} inputs the `inputs` of flow-reports/1 @param {any} doc the attrib/1 of the run */
  U.reportTables = (host, id, payload, inputs, doc) => {
    // the table of the run comes last: its rows win over those of the other tables
    const all = [...Object.values(inputs.tables || {}), inputs];
    U.reportViews[id](host, payload, { files: new Map(all.flatMap(i => i.files.map((/** @type {any} */ f) => [f.file_uid, f]))),
      names: new Map(all.flatMap(i => i.rows.map((/** @type {any} */ r) => [r.row_uid, r.name]))), place: new Map((doc?.rows || []).map((/** @type {any} */ r) => [r.row_uid, r])) });
  };
})();
