// @ts-check
// Flow (administrator mode): the view of a kinetics-series/1 (quant.kinetics): per ion and series the normalised points against time, the fitted curve with the band of the 95 % interval of k,
// k and half-life in the caption, the UV factor of each file as a strip, and the flagged points (forced, zero, UV off) and the points not used (on the time axis, reason on hover) drawn apart.
// Every number is read from the document; only the curve is drawn from A, k and k_ci (s, k1, k2 for formation-decay). The run report view hands the document here (flow-report.js). Texts: flow.kin.* keys.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const NS = "http://www.w3.org/2000/svg";
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = G.I18N; return I ? I.t(k, p) : k; };
  const fx = (/** @type {any} */ n, /** @type {number} */ d) => (n === null || n === undefined || n === "" || !Number.isFinite(Number(n)) ? "–" : Number(n).toFixed(d));
  const sig = (/** @type {any} */ n) => (n === null || n === undefined || !Number.isFinite(Number(n)) ? "–" : Number(Number(n).toPrecision(4)).toString());
  const p4 = (/** @type {any} */ n) => (n === null || n === undefined || !Number.isFinite(Number(n)) ? "–" : Number(n).toPrecision(4));
  // the reasons and notes the step writes, as keys written out so the catalog check sees them
  const WHY = /** @type {Record<string, string>} */ ({ no_peak: "flow.kin.why.noPeak", no_uv_peak: "flow.kin.why.noUvPeak", no_time: "flow.kin.why.noTime", t0_not_used: "flow.kin.why.t0NotUsed",
    role_not_used: "flow.kin.why.roleNotUsed", too_few_times: "flow.kin.why.tooFewTimes", no_signal: "flow.kin.why.noSignal", no_parent_k: "flow.kin.why.noParentK" });
  const NOTE = /** @type {Record<string, string>} */ ({ rising: "flow.kin.note.rising", k_zero: "flow.kin.note.kZero" });
  const MARK = /** @type {Record<string, string>} */ ({ used: "flow.kin.mark.used", forced: "flow.kin.mark.forced", zero: "flow.kin.mark.zero", uvoff: "flow.kin.mark.uvoff", skipped: "flow.kin.mark.skipped" });
  const word = (/** @type {Record<string, string>} */ m, /** @type {any} */ v) => (m[String(v)] ? T(m[String(v)]) : String(v));
  // one shape and colour per kind of point (shape is the cue that does not need colour)
  const SHAPE = /** @type {Record<string, { d: string, fill: string, stroke: string }>} */ ({
    used: { d: "M-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0", fill: "var(--gv1)", stroke: "var(--gv1)" },
    forced: { d: "M0 -5L5 0L0 5L-5 0z", fill: "none", stroke: "var(--gv2)" },
    zero: { d: "M-4 -4h8v8h-8z", fill: "none", stroke: "var(--gv5)" },
    uvoff: { d: "M0 -5L5 4H-5z", fill: "var(--warn)", stroke: "var(--ink)" },
    skipped: { d: "M-4 -4L4 4M4 -4L-4 4", fill: "none", stroke: "var(--bad)" },
  });

  /** the kind of a point: not used, forced integration, no peak taken as zero, a file whose UV factor is off, or a plain used point @param {any} p @param {any} file */
  const kindOf = (p, file) => (!p.used || p.value === null || p.value === undefined ? "skipped" : p.state === "forced" ? "forced" : p.area === null || p.area === undefined ? "zero" : file && file.uv_off ? "uvoff" : "used");

  /** kinetics-series/1 → one panel per fit with its points and the files of its series (pure: no DOM) @param {any} doc */
  F.readKinetics = doc => {
    const files = /** @type {any[]} */ (doc.files || []), byName = new Map(files.map(f => [f.file, f])), points = /** @type {any[]} */ (doc.points || []);
    const panels = (doc.fits || []).map((/** @type {any} */ fit) => {
      const mine = points.filter(p => p.id === fit.id && p.series === fit.series).map(p => ({ ...p, kind: kindOf(p, byName.get(p.file)) }));
      const strip = mine.map(p => byName.get(p.file)).filter(f => f && f.factor !== null && f.factor !== undefined);
      return { fit, points: mine, strip };
    });
    const skipped = points.filter(p => !p.used || p.value === null).length;
    return { panels, files, skipped, ids: new Set(points.map(p => p.id)).size, series: new Set(points.map(p => p.series)).size };
  };

  /** the caption of a fit @param {any} f */
  F.kineticsCaption = f => {
    const ci = f.k2_ci || f.k_ci || [], r2 = fx(f.r2, 4), n = f.n;
    if (f.error) return T("flow.kin.notFitted", { id: f.id, series: f.series, why: word(WHY, f.error), n, missing: f.n_missing });
    const head = f.model === "formation_decay"
      ? T("flow.kin.fitFd", { id: f.id, series: f.series, k1: p4(f.k1), src: f.k1_source, k2: p4(f.k2), lo: p4(ci[0]), hi: p4(ci[1]), tmax: fx(f.t_max, 1), r2, n })
      : T("flow.kin.fit", { id: f.id, series: f.series, k: p4(f.k), lo: p4(ci[0]), hi: p4(ci[1]), half: fx(f.half_life, 2), r2, n });
    const ratio = f.tmax_over_half_life;
    const more = [ratio === null || ratio === undefined ? "" : T(f.still_rising ? "flow.kin.halvesMin" : "flow.kin.halves", { n: fx(ratio, 2) }), f.note ? word(NOTE, f.note) : "", f.reliable === false ? T("flow.kin.unreliable") : ""].filter(Boolean);
    return more.length ? `${head}; ${more.join("; ")}` : head;
  };

  /** the time the curve counts from: 0, or the first time of a series that starts late @param {any} f @returns {number} */
  const zeroOf = f => Number(f.t_zero) || 0;

  /** the fitted curve at time t, with k (k2) replaced by `kk` for the band; null when the fit has no curve @param {any} f @param {number} at @param {number} [kk] */
  const curveAt = (f, at, kk) => {
    const t = at - zeroOf(f);
    if (f.error || t < 0) return null;
    if (f.model === "formation_decay") { const k1 = f.k1, k2 = kk ?? f.k2; return Math.abs(k2 - k1) < 1e-12 ? f.s * k1 * t * Math.exp(-k1 * t) : f.s * k1 / (k2 - k1) * (Math.exp(-k1 * t) - Math.exp(-k2 * t)); }
    return Number.isFinite(f.A) && Number.isFinite(f.k) ? f.A * Math.exp(-(kk ?? f.k) * t) : null;
  };

  const sv = (/** @type {string} */ tag, /** @type {Record<string, any>} */ attrs, /** @type {string} */ title = "") => {
    const e = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
    if (title) { const t = document.createElementNS(NS, "title"); t.textContent = title; e.append(t); }
    return e;
  };
  const ticks = (/** @type {number} */ a, /** @type {number} */ b, /** @type {number} */ n) => {
    const raw = (b - a) / Math.max(1, n), mag = 10 ** Math.floor(Math.log10(raw || 1)), step = [1, 2, 5, 10].map(m => m * mag).find(s => s >= raw) || mag, out = [];
    for (let v = Math.ceil(a / step) * step; v <= b + step * 1e-9; v += step) out.push(Math.round(v / step) * step);
    return out;
  };

  /** the line of the curve (or of one end of the band) through 80 times @param {any} f @param {(t: number) => number} x @param {(v: number) => number} y @param {number} hi @param {number} [kk] */
  const path = (f, x, y, hi, kk) => {
    const out = [], from = zeroOf(f);
    for (let i = 0; i <= 80; i++) { const t = from + (hi - from) * i / 80, v = curveAt(f, t, kk); if (v !== null && Number.isFinite(v)) out.push(`${x(t).toFixed(1)},${y(v).toFixed(1)}`); }
    return out;
  };

  /** the chart of one panel: points, curve, band, the time axis with the points not used, the UV strip below @param {HTMLElement} host @param {any} panel @param {boolean} uv */
  const chart = (host, panel, uv) => {
    const { el } = F, f = panel.fit, W = 640, L = 64, R = 12, T0 = 12, PH = 220, SH = uv && panel.strip.length ? 34 : 0, B = 40, H = T0 + PH + B + SH, caption = F.kineticsCaption(f);
    const times = panel.points.map((/** @type {any} */ p) => Number(p.time_min) || 0), hi = Math.max(1, ...times) * 1.04;
    const vals = panel.points.filter((/** @type {any} */ p) => p.value !== null).map((/** @type {any} */ p) => Number(p.value));
    const top = Math.max(1, ...vals, curveAt(f, zeroOf(f)) || 0, ...(f.model === "formation_decay" && f.t_max ? [curveAt(f, f.t_max) || 0] : [])) * 1.1;
    const x = (/** @type {number} */ t) => L + t / hi * (W - L - R), y = (/** @type {number} */ v) => T0 + (1 - v / top) * PH, base = T0 + PH;
    const svg = sv("svg", { viewBox: `0 0 ${W} ${H}`, class: "flx-sticks", role: "img", "aria-label": caption, "data-kin": "chart" });
    svg.append(sv("line", { x1: L, y1: base, x2: W - R, y2: base, class: "flx-ax" }), sv("line", { x1: L, y1: T0, x2: L, y2: base, class: "flx-ax" }));
    for (const t of ticks(0, hi, 6)) { const e = sv("text", { x: x(t), y: base + 14, "text-anchor": "middle", class: "flx-tick" }); e.textContent = String(t); svg.append(e); }
    for (const t of ticks(0, top, 4)) { const e = sv("text", { x: L - 5, y: y(t) + 4, "text-anchor": "end", class: "flx-tick" }); e.textContent = sig(t); svg.append(e); }
    const xt = sv("text", { x: (L + W - R) / 2, y: base + 30, "text-anchor": "middle", class: "flx-tick" }); xt.textContent = T("flow.kin.xl");
    const yt = sv("text", { x: 12, y: T0 + PH / 2, "text-anchor": "middle", class: "flx-tick", transform: `rotate(-90 12 ${T0 + PH / 2})` }); yt.textContent = T("flow.kin.yl");
    svg.append(xt, yt);
    const ci = f.model === "formation_decay" ? f.k2_ci : f.k_ci;
    if (Array.isArray(ci) && ci.length === 2 && !f.error) {
      const a = path(f, x, y, hi, ci[0]), b = path(f, x, y, hi, ci[1]).reverse();
      if (a.length && b.length) svg.append(sv("polygon", { points: [...a, ...b].join(" "), fill: "var(--gv1)", "fill-opacity": 0.15, stroke: "none", "data-kin": "band" }, T("flow.kin.band")));
    }
    const line = path(f, x, y, hi);
    if (line.length) svg.append(sv("polyline", { points: line.join(" "), fill: "none", stroke: "var(--gv1)", "stroke-width": 1.6, "data-kin": "curve" }, caption));
    for (const p of panel.points) {
      const s = SHAPE[p.kind], at = p.kind === "skipped" ? base : y(Number(p.value));
      const tip = p.kind === "skipped" ? T("flow.kin.pointOut", { file: p.file, t: fx(p.time_min, 1), why: word(WHY, p.reason) })
        : `${T("flow.kin.point", { file: p.file, t: fx(p.time_min, 1), v: sig(p.value), area: sig(p.area), f: fx(p.factor, 3) })}${p.kind === "used" ? "" : " (" + T(MARK[p.kind]) + ")"}`;
      const g = sv("g", { transform: `translate(${x(Number(p.time_min) || 0).toFixed(1)} ${at.toFixed(1)})`, "data-kind": p.kind }, tip);
      g.append(sv("path", { d: s.d, fill: s.fill, stroke: s.stroke, "stroke-width": 1.6 }));
      svg.append(g);
    }
    if (SH) strip(svg, panel, x, base + B, W - R);
    const box = el("figure", { class: "flx-one", "data-kin": "panel", "data-id": f.id, "data-series": f.series });
    box.append(el("figcaption", { class: "fl-note", text: caption }), svg);
    host.append(box);
    data(box, svg, panel, caption);
  };

  /** the UV factor of each file of the panel as small bars around 1 (flagged files in the warning colour) @param {SVGElement} svg @param {any} panel @param {(t: number) => number} x @param {number} y0 @param {number} right */
  const strip = (svg, panel, x, y0, right) => {
    const mid = y0 + 14, lab = sv("text", { x: 4, y: mid + 4, class: "flx-tick" }); lab.textContent = T("flow.kin.strip");
    svg.append(lab, sv("line", { x1: 64, y1: mid, x2: right, y2: mid, class: "flx-prec" }));
    const span = Math.max(0.05, ...panel.strip.map((/** @type {any} */ f) => Math.abs(f.factor - 1)));
    for (const f of panel.strip) {
      const h = (f.factor - 1) / span * 12, tip = T("flow.kin.stripPoint", { file: f.file, t: fx(f.time_min, 1), f: fx(f.factor, 3) }) + (f.uv_off ? ` (${T("flow.kin.mark.uvoff")})` : "");
      svg.append(sv("rect", { x: x(Number(f.time_min) || 0) - 3, y: Math.min(mid, mid - h), width: 6, height: Math.max(1.5, Math.abs(h)), fill: f.uv_off ? "var(--warn)" : "var(--gv3)", "data-kin": f.uv_off ? "uv-off" : "uv" }, tip));
    }
  };

  /** the data table of a chart: TDATI when the page has it, else a table under the chart @param {HTMLElement} box @param {SVGElement} svg @param {any} panel @param {string} caption */
  const data = (box, svg, panel, caption) => {
    const head = [T("flow.kin.col.file"), T("flow.kin.col.time"), T("flow.kin.col.area"), T("flow.kin.col.factor"), T("flow.kin.col.value"), T("flow.kin.col.state"), T("flow.kin.col.used"), T("flow.kin.col.reason")];
    const rows = panel.points.map((/** @type {any} */ p) => [p.file, fx(p.time_min, 2), sig(p.area), fx(p.factor, 3), sig(p.value), `${p.state || ""}${p.kind === "used" ? "" : " · " + T(MARK[p.kind])}`, T(p.used ? "flow.kin.yes" : "flow.kin.no"), p.reason ? word(WHY, p.reason) : ""]);
    const tally = (/** @type {string} */ k) => panel.points.filter((/** @type {any} */ p) => p.kind === k).length;
    const sum = T("flow.kin.chart", { title: caption, used: tally("used"), flagged: tally("forced") + tally("zero") + tally("uvoff"), skipped: tally("skipped") });
    if (G.TDATI) { G.TDATI.addButton(svg, () => ({ title: caption, head, rows, rowHeader: false })); G.TDATI.describe(svg, sum); const b = /** @type {HTMLElement | undefined} */ (/** @type {any} */ (svg)._tdBtn); if (b) { b.style.minHeight = "32px"; b.style.minWidth = "32px"; } }
    else F.drawTable(box, { caption, head, rows, label: sum });
  };

  /** the marks of the charts, once @param {HTMLElement} host */
  const legend = host => {
    const { el } = F;
    host.append(el("ul", { class: "fl-note", "aria-label": T("flow.kin.legend"), style: "list-style:none;display:flex;flex-wrap:wrap;gap:4px 12px;padding:0;margin:4px 0" },
      ...Object.keys(SHAPE).map(k => { const m = sv("svg", { width: 14, height: 14, viewBox: "-7 -7 14 14", "aria-hidden": "true" }), s = SHAPE[k]; m.append(sv("path", { d: s.d, fill: s.fill, stroke: s.stroke, "stroke-width": 1.6 })); return el("li", {}, m, ` ${T(MARK[k])}`); })));
  };

  /** kinetics-series/1 → summary, legend, one chart per fit, the files with their UV factors, the choices and the warnings @param {HTMLElement} host @param {any} doc @param {string} label */
  const open = (host, doc, label) => {
    const { el } = F, r = F.readKinetics(doc), uv = doc.uv || {};
    host.append(el("p", { class: "fl-note", "data-kin": "summary", text: T("flow.kin.summary", { fits: r.panels.length, ids: r.ids, series: r.series, files: r.files.length, skipped: r.skipped }) }),
      el("p", { class: "fl-note", "data-kin": "uv-note", text: uv.wired ? T("flow.kin.uvOn", { rt: fx(uv.rt_min, 2), ref: sig(uv.reference_area), tol: uv.tol_pct, mode: uv.mode }) : T("flow.kin.uvOff") }));
    const w = /** @type {string[]} */ (doc.warnings || []);
    if (w.length) host.append(el("ul", { class: "fl-note", "aria-label": T("flow.kin.warnings"), "data-kin": "warnings" }, ...w.map(k => el("li", { text: F.message ? F.message({ key: k, params: {} }) : k }))));
    legend(host);
    for (const p of r.panels) chart(host, p, !!uv.wired);
    const made = /** @type {any[]} */ (doc.products || []), at = (/** @type {any} */ v, /** @type {string} */ k) => !v ? "" : `${v.at_least.includes(k) ? "≥ " : ""}${fx(v[k], 2)}`;
    if (made.length) F.drawTable(host, { caption: T("flow.kin.products"), label: T("flow.kin.products"),
      head: [T("flow.kin.col.product"), T("flow.kin.col.median"), T("flow.kin.col.min"), T("flow.kin.col.max"), T("flow.kin.col.nSeries"), T("flow.kin.col.rising")],
      rows: made.map(x => { const v = x.tmax_over_half_life; return [x.id, at(v, "median"), at(v, "min"), at(v, "max"), `${v ? v.n : 0} / ${x.n_series}`, v ? String(v.n_still_rising) : ""]; }) });
    F.drawTable(host, { caption: T("flow.kin.files", { label }), label: T("flow.kin.files", { label }),
      head: [T("flow.kin.col.file"), T("flow.kin.col.kind"), T("flow.kin.col.series"), T("flow.kin.col.time"), T("flow.kin.col.uvArea"), T("flow.kin.col.factor"), T("flow.kin.col.uvOff"), T("flow.kin.col.used"), T("flow.kin.col.reason")],
      rows: r.files.map((/** @type {any} */ f) => [f.file, f.kind, f.series, fx(f.time_min, 2), sig(f.uv_area), fx(f.factor, 3), T(f.uv_off ? "flow.kin.yes" : "flow.kin.no"), T(f.used ? "flow.kin.yes" : "flow.kin.no"), f.reason ? word(WHY, f.reason) : ""]) });
    const c = /** @type {any[]} */ (doc.choices || []);
    if (c.length) F.drawTable(host, { caption: T("flow.kin.choices", { label }), label: T("flow.kin.choices", { label }), head: [T("flow.kin.col.key"), T("flow.kin.col.subject"), T("flow.kin.col.value"), T("flow.kin.col.reason")], rows: c.map(x => [x.key, x.file || x.subject || "", String(x.value), x.reason]) });
  };
  F.openKinetics = (/** @type {HTMLElement} */ host, /** @type {any} */ doc, /** @type {string} */ label) => {
    if (!doc || doc.format !== "kinetics-series/1") { host.append(F.el("p", { class: "fl-note", role: "alert", text: T("flow.kin.wrong", { label }) })); return; }
    open(host, doc, label);
  };

  // the block of a «First-order rate» node: the document the last run in this browser kept in OPFS (mzlab/flow/<id>.json, flow-web-quant.js)
  F.extraResults.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const id = (node.ids || []).find((/** @type {string} */ i) => { const inst = F.instanceOf(S.plan, i); return inst && String(inst.step).split("@")[0] === "quant.kinetics"; });
    if (!id) return null;
    const slot = F.el("div", { class: "fl-results", "data-kin": "kept" }), name = id + ".json";
    (async () => {
      let d = await navigator.storage.getDirectory();
      for (const p of ["mzlab", "flow"]) d = await d.getDirectoryHandle(p);
      const h = await d.getFileHandle(name), item = { type: "report", label: name, text: async () => (await h.getFile()).text() };
      slot.append(F.btn("file", T("flow.kin.open", { name }), () => { S.results = S.results || {}; S.results[id] = [...(S.results[id] || []).filter((/** @type {any} */ r) => r.label !== name), item]; F.openResult(item); }, name));
    })().catch(() => { /* nothing kept yet */ });
    return slot;
  });
})();
