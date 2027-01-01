// @ts-check
// Flow (administrator mode): the view of a calibration/1 (quant.curve): per analyte the standards against concentration with the fitted line, the residuals below, LOD/LOQ as marks on the
// concentration axis, the excluded standards drawn apart (reason on hover) and the standards without a response on the axis (never dropped), then the standards table with accuracy and the log.
// Every number is read from the document; only the line is drawn from a, b, c. The run report view hands the document here (flow-report.js). Texts: flow.cal.* keys.
// Clicking a standard (or its row) writes or removes its `analyte|sample|reason` entry in the `exclude` parameter of the step on the page: the plan changes, the view never refits.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const { svgEl: sv, ticks } = F;
  const T = (/** @type {string} */ k, /** @type {any} */ p) => { const I = G.I18N; return I ? I.t(k, p) : k; };
  const no = (/** @type {any} */ n) => n === null || n === undefined || n === "" || !Number.isFinite(Number(n));
  const fx = (/** @type {any} */ n, /** @type {number} */ d) => (no(n) ? "–" : Number(n).toFixed(d));
  const p4 = (/** @type {any} */ n) => (no(n) ? "–" : Number(Number(n).toPrecision(4)).toString());
  // the reasons, choices and LOD/LOQ methods the step writes, as keys written out so the catalog check sees them
  const WHY = /** @type {Record<string, string>} */ ({ excluded_by_user: "flow.cal.why.byUser", no_response: "flow.cal.why.noResponse", no_istd: "flow.cal.why.noIstd", weight_undefined: "flow.cal.why.weightUndefined",
    sum_row: "flow.cal.why.sumRow", no_sample: "flow.cal.why.noSample", peak_at_window_edge: "flow.cal.why.edge", peak_status: "flow.cal.why.peakStatus", snr_not_positive: "flow.cal.why.snrNotPositive",
    response_not_positive: "flow.cal.why.notPositive", not_in_standards: "flow.cal.why.notInStandards", unit_differs: "flow.cal.why.unitDiffers", internal_standard: "flow.cal.why.istd",
    lowest_nonzero_standard: "flow.cal.why.lowest", no_degrees_of_freedom: "flow.cal.why.noDof", slope_not_positive: "flow.cal.why.slopeNotPositive",
    unmatched_peak: "flow.cal.why.unmatchedPeak", several_peaks: "flow.cal.why.severalPeaks", dilution: "flow.cal.why.dilution", missing_concentration: "flow.cal.why.missingConcentration",
    ambiguous_root: "flow.cal.why.ambiguousRoot", unit_converted: "flow.cal.why.unitConverted",
    batches_together: "flow.cal.why.batchesTogether", no_batch: "flow.cal.why.noBatch",
    highest_standard_low: "flow.cal.why.highestLow", blank_high: "flow.cal.why.blankHigh", ion_ratio_failed: "flow.cal.why.ionRatio",
    no_recovery: "flow.cal.why.noRecovery", spike_outside_range: "flow.cal.why.spikeOutside",
    matrix_line: "flow.cal.why.matrixLine", no_matrix_effect: "flow.cal.why.noMatrixEffect",
    limit_few_points: "flow.cal.why.limitFewPoints", limit_low_standard_off: "flow.cal.why.limitLowOff", limit_extrapolated: "flow.cal.why.limitExtrapolated", limit_above_standards: "flow.cal.why.limitAbove" });
  const METHOD = /** @type {Record<string, string>} */ ({ "ich_3.3_s_yx_over_slope": "flow.cal.method.ich33", ich_10_s_yx_over_slope: "flow.cal.method.ich10",
    "ich_3.3_s_lowest_standard_over_slope": "flow.cal.method.ich33low", ich_10_s_lowest_standard_over_slope: "flow.cal.method.ich10low",
    sn_3_lowest_standard: "flow.cal.method.sn3", sn_10_lowest_standard: "flow.cal.method.sn10" });
  const MARK = /** @type {Record<string, string>} */ ({ used: "flow.cal.mark.used", excluded: "flow.cal.mark.excluded", absent: "flow.cal.mark.absent" });
  const word = (/** @type {Record<string, string>} */ m, /** @type {any} */ v) => (m[String(v)] ? T(m[String(v)]) : String(v));
  // one shape and colour per kind of standard (shape is the cue that does not need colour)
  const SHAPE = /** @type {Record<string, { d: string, fill: string, stroke: string }>} */ ({
    used: { d: "M-4 0a4 4 0 1 0 8 0a4 4 0 1 0 -8 0", fill: "var(--gv1)", stroke: "var(--gv1)" },
    excluded: { d: "M-4 -4h8v8h-8z", fill: "none", stroke: "var(--bad)" },
    absent: { d: "M-4 -4L4 4M4 -4L-4 4", fill: "none", stroke: "var(--bad)" },
  });

  /** calibration/1 → one panel per curve with its standards and the user's note of each exclusion (pure: no DOM) @param {any} doc */
  F.readCurve = doc => {
    const log = /** @type {any[]} */ (doc.log || []);
    const panels = (doc.curves || []).map((/** @type {any} */ c) => {
      const note = (/** @type {any} */ p) => { const l = log.find(l => l.analyte === c.analyte && l.sample === p.sample && l.reason === p.reason && l.note && (c.batch == null || l.batch === c.batch)); return l ? l.note : ""; };
      const points = (c.points || []).map((/** @type {any} */ p) => ({ ...p, kind: p.used ? "used" : no(p.y) ? "absent" : "excluded", note: p.used ? "" : note(p) }));
      return { curve: c, points };
    });
    const all = panels.flatMap((/** @type {any} */ p) => p.points);
    return { panels, log, failed: panels.filter((/** @type {any} */ p) => p.curve.error).length, excluded: all.filter((/** @type {any} */ p) => p.kind === "excluded").length, absent: all.filter((/** @type {any} */ p) => p.kind === "absent").length };
  };

  /** the entries of an `exclude` text as quant.curve splits them (curve_read.rs): `;`-separated, trimmed, empty items dropped @param {any} text @returns {string[]} */
  F.curveExcludes = text => String(text || "").split(";").map(s => s.trim()).filter(Boolean);
  /** analyte and sample of one entry (the reason is everything after the second `|`) @param {string} e */
  const who = e => { const [a = "", s = ""] = e.split("|").map(x => x.trim()); return { a, s, why: e.split("|").slice(2).join("|").trim() }; };
  /** `exclude` with `analyte|sample|reason` added (null when the reason is empty, or a name or the reason would not read back the same) @param {any} text @param {string} analyte @param {string} sample @param {string} reason */
  F.curveExcludeAdd = (text, analyte, sample, reason) => {
    const r = String(reason || "").trim(), e = `${analyte}|${sample}|${r}`;
    if (!r || /[;|]/.test(analyte + sample) || r.includes(";") || analyte !== analyte.trim() || sample !== sample.trim()) return null;
    return [...F.curveExcludes(text), e].join("; ");
  };
  /** `exclude` without the entries of exactly this analyte and sample (a `*` entry stays: it holds every analyte), null when nothing is left @param {any} text @param {string} analyte @param {string} sample */
  F.curveExcludeDrop = (text, analyte, sample) => F.curveExcludes(text).filter(e => { const w = who(e); return !(w.a === analyte && w.s === sample); }).join("; ") || null;

  /** the quant.curve step of the plan on the page that wrote `label`: the instance named by the file, else the only one; null = the view is read only @param {string} label */
  const curveStep = label => {
    const S = /** @type {any} */ (document.querySelector(".flx-list"))?.__flow || F.current;
    if (!S || !S.plan || !F.stepOf) return null;
    const all = (S.plan.steps || []).filter((/** @type {any} */ i) => String(i.step).split("@")[0] === "quant.curve"), id = String(label).replace(/^.*[\\/]/, "").replace(/\.json$/i, "");
    const inst = all.find((/** @type {any} */ i) => i.id === id) || (all.length === 1 ? all[0] : null), step = inst && F.stepOf(S.reg, inst);
    return inst && step ? { S, inst, step } : null;
  };

  /** the copy of `<id>.json` a web run in this browser kept in OPFS (mzlab/flow, flow-web-quant.js) as a result item; rejects when there is none @param {string} name */
  const kept = async name => {
    let d = await navigator.storage.getDirectory();
    for (const p of ["mzlab", "flow"]) d = await d.getDirectoryHandle(p);
    const h = await d.getFileHandle(name);
    return { type: "report", label: name, text: async () => (await h.getFile()).text() };
  };
  /** keeps a result item under its step, as the node's buttons do, and opens it @param {any} S @param {string} id @param {any} item */
  const show = (S, id, item) => { S.results = S.results || {}; S.results[id] = [...(S.results[id] || []).filter((/** @type {any} */ r) => r.label !== item.label), item]; return F.openResult(item); };

  /** the calibration/1 of the run that read the table `item` as its responses (matched by the run, never by name): the quant.curve step whose `responses` port the step holding
   * `item` in its results feeds, and its document there, else the copy this browser kept. null when the run has no such step or document @param {any} item */
  const curveOf = async item => {
    const S = /** @type {any} */ (document.querySelector(".flx-list"))?.__flow || F.current, res = (S && S.results) || {}, from = Object.keys(res).find(id => (res[id] || []).includes(item));
    const inst = from && ((S.plan && S.plan.steps) || []).find((/** @type {any} */ i) => String(i.step).split("@")[0] === "quant.curve" && F.refs(i, "responses").some((/** @type {any} */ r) => String(r).split(".")[0] === from));
    if (!inst) return null;
    const doc = (res[inst.id] || []).find((/** @type {any} */ r) => /\.json$/i.test(r.label)) || await kept(inst.id + ".json").catch(() => null);
    const cal = doc && JSON.parse(await doc.text());
    return cal && cal.format === "calibration/1" ? { S, id: inst.id, doc, cal } : null;
  };
  /** the link from a row of a table to the curve of its analyte, for the table view (flow-results.js): null when the table feeds no quant.curve step with a document; else the column
   * title and, per row, a button for the analyte named as quant.curve reads it (first non-empty of analyte, label, name, channel; curve_read.rs) when its curve is in the document
   * @param {any} item @param {string[]} head @returns {Promise<{ head: string, cell: (row: string[]) => HTMLElement | null } | null>} */
  F.curveLink = async (item, head) => {
    const cols = ["analyte", "label", "name", "channel"].map(n => head.findIndex(h => String(h).trim().toLowerCase() === n)).filter(i => i >= 0);
    const got = cols.length ? await curveOf(item).catch(() => null) : null;
    if (!got) return null;
    const have = new Set((got.cal.curves || []).map((/** @type {any} */ c) => String(c.analyte)));
    /** opens the view and moves to the analyte's panel, focused @param {string} a */
    const go = async a => {
      await show(got.S, got.id, got.doc);
      const box = /** @type {HTMLElement | undefined} */ ([...document.querySelectorAll(".flx-res [data-cal=panel]")].find(b => /** @type {HTMLElement} */ (b).dataset.analyte === a));
      if (box) { box.setAttribute("tabindex", "-1"); box.scrollIntoView({ block: "start" }); box.focus({ preventScroll: true }); }
    };
    return { head: T("flow.cal.linkCol"), cell: row => {
      const a = cols.map(c => String(row[c] || "").trim()).find(Boolean);
      if (!a || !have.has(a)) return null;
      const name = T("flow.cal.linkTo", { analyte: a, name: got.doc.label });
      return F.el("button", { type: "button", class: "fl-b", title: name, "aria-label": F.ariaName(name, T("flow.cal.link")), "data-cal": "link", "data-analyte": a, text: T("flow.cal.link"), onclick: () => { go(a); } });
    } };
  };

  /** the form of one clicked standard: exclude it with a reason, or restore the plan's entry for it; writes only `exclude` @param {HTMLElement} act @param {any} at @param {any} c @param {any} p */
  const ask = (act, at, c, p) => {
    const { el } = F, now = () => (at.inst.params || {}).exclude, say = el("p", { class: "fl-note", role: "status", "data-cal": "said" });
    const done = (/** @type {string} */ key, /** @type {any} */ v) => {
      F.setParam(at.inst, at.step, "exclude", v);
      act.replaceChildren(say); say.textContent = T(key, { sample: p.sample, analyte: c.analyte, exclude: now() || "–" });
      if (at.S.refresh) at.S.refresh(null); else document.querySelector(".flx-list")?.dispatchEvent(new CustomEvent("flow:changed", { bubbles: true }));
    };
    const cancel = el("button", { type: "button", class: "fl-b", "data-cal": "cancel", text: T("flow.cal.cancel"), onclick: () => act.replaceChildren() });
    const mine = F.curveExcludes(now()).filter(e => { const w = who(e); return w.a === c.analyte && w.s === p.sample; });
    const star = F.curveExcludes(now()).find(e => { const w = who(e); return w.a === "*" && w.s === p.sample; });
    if (mine.length) {
      act.replaceChildren(el("p", { class: "fl-note", text: T("flow.cal.inPlan", { sample: p.sample, analyte: c.analyte, why: mine.map(e => who(e).why || "–").join("; ") }) }),
        el("button", { type: "button", class: "fl-b", "data-cal": "restore", text: T("flow.cal.restore"), onclick: () => done("flow.cal.restored", F.curveExcludeDrop(now(), c.analyte, p.sample)) }), cancel);
    } else if (star) act.replaceChildren(el("p", { class: "fl-note", "data-cal": "star", text: T("flow.cal.star", { sample: p.sample, entry: star }) }), cancel);
    else if (p.kind === "used" || p.reason === "excluded_by_user") {
      const id = `flx-cal-why-${Math.random().toString(36).slice(2)}`, input = /** @type {HTMLInputElement} */ (el("input", { id, type: "text", required: "", "data-cal": "reason", autocomplete: "off" }));
      const err = el("p", { class: "fl-note", role: "alert", "data-cal": "err" });
      const go = () => { const v = F.curveExcludeAdd(now(), c.analyte, p.sample, input.value); if (v === null) { err.textContent = T(input.value.trim() ? "flow.cal.badReason" : "flow.cal.needReason"); input.focus(); return; } done("flow.cal.excludedNow", v); };
      input.addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); go(); } });
      act.replaceChildren(el("label", { for: id, class: "fl-note", text: T("flow.cal.askWhy", { sample: p.sample, analyte: c.analyte }) }), input,
        el("button", { type: "button", class: "fl-b", "data-cal": "exclude", text: T("flow.cal.exclude"), onclick: go }), cancel, err);
      input.focus();
    } else act.replaceChildren(el("p", { class: "fl-note", "data-cal": "byStep", text: T("flow.cal.byStep", { sample: p.sample, why: word(WHY, p.reason) }) }), cancel);
  };

  /** the line of a curve at concentration x, null without a fit @param {any} c @param {number} x */
  const lineAt = (c, x) => (c.error || no(c.a) || no(c.b) ? null : Number(c.a) + Number(c.b) * x + (no(c.c) ? 0 : Number(c.c)) * x * x);

  /** the LOD/LOQ of a curve as words: value with unit and method, or not computed @param {any[]} list @param {string} unit */
  const limits = (list, unit) => (list || []).map(l => T(no(l.value) ? "flow.cal.limitNone" : "flow.cal.limit", { v: p4(l.value), unit, method: word(METHOD, l.method) })).join("; ") || "–";

  /** the caption of a curve @param {any} c @param {number} total */
  F.curveCaption = (c, total) => {
    const name = c.batch ? `${c.analyte} (${c.batch})` : c.analyte;
    const who = c.istd ? T("flow.cal.withIstd", { analyte: name, istd: c.istd }) : name;
    if (c.error) return T("flow.cal.notFitted", { who, why: T(c.error), n: c.n, total });
    const eq = no(c.c) || Number(c.c) === 0 ? T("flow.cal.eqLinear", { a: p4(c.a), b: p4(c.b) }) : T("flow.cal.eqQuad", { a: p4(c.a), b: p4(c.b), c: p4(c.c) });
    const r = Array.isArray(c.range) ? c.range : [];
    return T("flow.cal.fit", { who, eq, r2: fx(c.r2, 4), n: c.n, total, syx: p4(c.s_yx), lo: p4(r[0]), hi: p4(r[1]), unit: c.unit, lod: limits(c.lod, c.unit), loq: limits(c.loq, c.unit) });
  };

  const text = (/** @type {SVGElement} */ svg, /** @type {Record<string, any>} */ at, /** @type {string} */ s) => { const e = sv("text", { class: "flx-tick", ...at }); e.textContent = s; svg.append(e); };

  /** the hover text of a standard @param {any} p @param {string} unit */
  const tip = (p, unit) => {
    const head = T("flow.cal.point", { sample: p.sample, level: p.level || "–", x: p4(p.x), unit, y: p4(p.y), w: p4(p.weight), res: p4(p.residual), acc: fx(p.accuracy_pct, 1) });
    if (p.kind === "used") return head;
    const why = word(WHY, p.reason) + (p.note ? ` (${p.note})` : "");
    return p.kind === "absent" ? T("flow.cal.pointOut", { sample: p.sample, level: p.level || "–", x: p4(p.x), unit, why }) : `${head}; ${T("flow.cal.excludedFor", { why })}`;
  };

  /** the chart of one curve: standards and line above, residuals below, LOD/LOQ on the concentration axis @param {HTMLElement} host @param {any} panel */
  const chart = (host, panel, at) => {
    const { el } = F, c = panel.curve, W = 640, L = 72, R = 12, T0 = 12, PH = 220, GAP = 34, RH = 90, B = 40, H = T0 + PH + GAP + RH + B;
    const caption = F.curveCaption(c, panel.points.length), unit = c.unit || "";
    const xs = panel.points.map((/** @type {any} */ p) => Number(p.x) || 0), hi = Math.max(1e-12, ...xs) * 1.04;
    const ys = panel.points.filter((/** @type {any} */ p) => !no(p.y)).map((/** @type {any} */ p) => Number(p.y)), ends = [lineAt(c, 0), lineAt(c, hi)].filter(v => v !== null).map(Number);
    const ylo = Math.min(0, ...ys, ...ends), yhi = Math.max(1e-12, ...ys, ...ends) * 1.08, pad = (yhi - ylo) * 0.02;
    const x = (/** @type {number} */ v) => L + v / hi * (W - L - R), y = (/** @type {number} */ v) => T0 + (1 - (v - ylo + pad) / (yhi - ylo + 2 * pad)) * PH, base = T0 + PH;
    const res = panel.points.filter((/** @type {any} */ p) => !no(p.residual)).map((/** @type {any} */ p) => Math.abs(Number(p.residual))), rmax = Math.max(1e-12, ...res) * 1.15;
    const r0 = base + GAP, rmid = r0 + RH / 2, ry = (/** @type {number} */ v) => rmid - v / rmax * (RH / 2), rbase = r0 + RH;
    const svg = sv("svg", { viewBox: `0 0 ${W} ${H}`, class: "flx-sticks", role: at ? "group" : "img", "aria-label": caption, "data-cal": "chart" });
    svg.append(sv("line", { x1: L, y1: base, x2: W - R, y2: base, class: "flx-ax" }), sv("line", { x1: L, y1: T0, x2: L, y2: base, class: "flx-ax" }),
      sv("line", { x1: L, y1: rmid, x2: W - R, y2: rmid, class: "flx-prec" }), sv("line", { x1: L, y1: r0, x2: L, y2: rbase, class: "flx-ax" }), sv("line", { x1: L, y1: rbase, x2: W - R, y2: rbase, class: "flx-ax" }));
    for (const t of ticks(0, hi, 6)) text(svg, { x: x(t), y: rbase + 14, "text-anchor": "middle" }, String(t));
    for (const t of ticks(ylo, yhi, 4)) text(svg, { x: L - 5, y: y(t) + 4, "text-anchor": "end" }, p4(t));
    for (const t of [-rmax / 1.15, 0, rmax / 1.15]) text(svg, { x: L - 5, y: ry(t) + 4, "text-anchor": "end" }, p4(t));
    text(svg, { x: (L + W - R) / 2, y: rbase + 30, "text-anchor": "middle" }, T("flow.cal.xl", { unit }));
    text(svg, { x: 12, y: T0 + PH / 2, "text-anchor": "middle", transform: `rotate(-90 12 ${T0 + PH / 2})` }, T(c.istd ? "flow.cal.ylRatio" : "flow.cal.yl"));
    text(svg, { x: 12, y: rmid, "text-anchor": "middle", transform: `rotate(-90 12 ${rmid})` }, T("flow.cal.rl"));
    // LOD and LOQ as dashed marks on the concentration axis of both plots, the method on hover
    for (const [kind, list] of [["lod", c.lod], ["loq", c.loq]]) for (const l of /** @type {any[]} */ (list || [])) {
      if (no(l.value) || Number(l.value) > hi) continue;
      const lx = x(Number(l.value)).toFixed(1), t = T(kind === "lod" ? "flow.cal.lodMark" : "flow.cal.loqMark", { v: p4(l.value), unit, method: word(METHOD, l.method) });
      svg.append(sv("line", { x1: lx, y1: T0, x2: lx, y2: rbase, stroke: kind === "lod" ? "var(--gv5)" : "var(--gv2)", "stroke-dasharray": /^sn_/.test(l.method) ? "2 3" : "6 3", "stroke-width": 1.2, "data-cal": kind }, t));
    }
    const line = [];
    for (let i = 0; i <= 80; i++) { const v = hi * i / 80, w = lineAt(c, v); if (w !== null && Number.isFinite(w)) line.push(`${x(v).toFixed(1)},${y(w).toFixed(1)}`); }
    if (line.length) svg.append(sv("polyline", { points: line.join(" "), fill: "none", stroke: "var(--gv1)", "stroke-width": 1.6, "data-cal": "line" }, caption));
    const box = el("figure", { class: "flx-one", "data-cal": "panel", "data-analyte": c.analyte }), act = el("div", { "data-cal": "act" });
    const pick = (/** @type {any} */ p) => (at ? () => ask(act, at, c, p) : null);
    const hits = sv("g", { "data-cal": "hits" }); svg.append(hits);
    for (const p of panel.points) {
      const s = SHAPE[p.kind], t = tip(p, unit), px = x(Number(p.x) || 0).toFixed(1), go = pick(p);
      const mark = (/** @type {number} */ yy, /** @type {string} */ part) => {
        const g = sv("g", { transform: `translate(${px} ${yy.toFixed(1)})`, "data-kind": p.kind, "data-part": part, "data-sample": p.sample }, t);
        g.append(sv("path", { d: s.d, fill: s.fill, stroke: s.stroke, "stroke-width": 1.6 }));
        if (go) {
          // a 24 px hit area under every mark (marks on top, so close standards stay apart where they are drawn)
          const hit = sv("rect", { x: -12, y: -12, width: 24, height: 24, fill: "transparent", transform: `translate(${px} ${yy.toFixed(1)})`, "aria-hidden": "true" });
          hit.style.cursor = g.style.cursor = "pointer"; /** @type {SVGElement} */ (g.lastChild).setAttribute("pointer-events", "all"); hit.addEventListener("click", go); g.addEventListener("click", go); hits.append(hit);
          if (part === "point") clickable(g, go);
        }
        svg.append(g);
      };
      mark(p.kind === "absent" ? base : y(Number(p.y)), "point");
      if (!no(p.residual)) mark(ry(Number(p.residual)), "residual");
    }
    box.append(el("figcaption", { class: "fl-note", text: caption }), svg, act);
    host.append(box);
    data(box, svg, panel, caption);
    // each row of the standards table is the same standard as its mark
    if (at) box.querySelectorAll("table tbody tr").forEach((tr, k) => { const go = pick(panel.points[k]); if (go) { /** @type {HTMLElement} */ (tr).style.cursor = "pointer"; tr.addEventListener("click", go); clickable(/** @type {any} */ (tr), go, true); } });
  };
  /** Enter or Space on a focusable element acts as its click @param {Element} e @param {() => void} go @param {boolean} [row] */
  const clickable = (e, go, row) => {
    e.setAttribute("tabindex", "0"); if (!row) e.setAttribute("role", "button");
    e.addEventListener("keydown", ev => { const k = /** @type {KeyboardEvent} */ (ev).key; if (k === "Enter" || k === " ") { ev.preventDefault(); go(); } });
  };

  /** the standards table of a curve with accuracy: TDATI when the page has it, else a table under the chart @param {HTMLElement} box @param {SVGElement} svg @param {any} panel @param {string} caption */
  const data = (box, svg, panel, caption) => {
    const head = ["flow.cal.col.sample", "flow.cal.col.level", "flow.cal.col.x", "flow.cal.col.y", "flow.cal.col.weight", "flow.cal.col.used", "flow.cal.col.reason", "flow.cal.col.fit", "flow.cal.col.residual", "flow.cal.col.back", "flow.cal.col.accuracy", "flow.cal.col.state", "flow.cal.col.sn"].map(k => T(k, { unit: panel.curve.unit || "" }));
    const rows = panel.points.map((/** @type {any} */ p) => [p.sample, p.level || "", p4(p.x), p4(p.y), p4(p.weight), T(p.used ? "flow.cal.yes" : "flow.cal.no"), p.reason ? word(WHY, p.reason) + (p.note ? ` (${p.note})` : "") : "",
      p4(p.fit), p4(p.residual), p4(p.back), fx(p.accuracy_pct, 1), p.state || "", p4(p.sn)]);
    const tally = (/** @type {string} */ k) => panel.points.filter((/** @type {any} */ p) => p.kind === k).length;
    const sum = T("flow.cal.chart", { title: caption, used: tally("used"), excluded: tally("excluded"), absent: tally("absent") });
    if (G.TDATI) { G.TDATI.addButton(svg, () => ({ title: caption, head, rows, rowHeader: false })); G.TDATI.describe(svg, sum); const b = /** @type {HTMLElement | undefined} */ (/** @type {any} */ (svg)._tdBtn); if (b) { b.style.minHeight = "32px"; b.style.minWidth = "32px"; } }
    F.drawTable(box, { caption: T("flow.cal.standards", { analyte: panel.curve.analyte }), head, rows, label: sum });
  };

  /** the marks of the charts, once @param {HTMLElement} host */
  const legend = host => {
    const { el } = F, item = (/** @type {SVGElement} */ m, /** @type {string} */ k) => el("li", {}, m, ` ${T(k)}`);
    const marks = Object.keys(SHAPE).map(k => { const m = sv("svg", { width: 14, height: 14, viewBox: "-7 -7 14 14", "aria-hidden": "true" }), s = SHAPE[k]; m.append(sv("path", { d: s.d, fill: s.fill, stroke: s.stroke, "stroke-width": 1.6 })); return item(m, MARK[k]); });
    const dash = (/** @type {string} */ colour, /** @type {string} */ da, /** @type {string} */ k) => { const m = sv("svg", { width: 14, height: 14, viewBox: "0 0 14 14", "aria-hidden": "true" }); m.append(sv("line", { x1: 7, y1: 0, x2: 7, y2: 14, stroke: colour, "stroke-dasharray": da, "stroke-width": 1.6 })); return item(m, k); };
    host.append(el("ul", { class: "fl-note", "aria-label": T("flow.cal.legend"), style: "list-style:none;display:flex;flex-wrap:wrap;gap:4px 12px;padding:0;margin:4px 0" },
      ...marks, dash("var(--gv5)", "6 3", "flow.cal.mark.lod"), dash("var(--gv2)", "6 3", "flow.cal.mark.loq"), dash("var(--ink)", "2 3", "flow.cal.mark.sn")));
  };

  /** calibration/1 → summary, legend, one chart and standards table per curve, the curves table and the log @param {HTMLElement} host @param {any} doc @param {string} label */
  const open = (host, doc, label) => {
    const { el } = F, r = F.readCurve(doc);
    host.append(el("p", { class: "fl-note", "data-cal": "summary", text: T("flow.cal.summary", { curves: r.panels.length, failed: r.failed, signal: doc.signal, model: doc.model, weight: doc.weight,
      zero: T(doc.zero ? "flow.cal.yes" : "flow.cal.no"), excluded: r.excluded, absent: r.absent }) }));
    const at = curveStep(label);
    host.append(el("p", { class: "fl-note", "data-cal": "how", text: T(at ? "flow.cal.how" : "flow.cal.readOnly", { id: at ? at.inst.id : "" }) }));
    legend(host);
    for (const p of r.panels) chart(host, p, at);
    F.drawTable(host, { caption: T("flow.cal.curves", { label }), label: T("flow.cal.curves", { label }),
      head: ["flow.cal.col.analyte", "flow.cal.col.istd", "flow.cal.col.unit", "flow.cal.col.a", "flow.cal.col.b", "flow.cal.col.c", "flow.cal.col.n", "flow.cal.col.r2", "flow.cal.col.syx", "flow.cal.col.sw", "flow.cal.col.range", "flow.cal.col.lod", "flow.cal.col.loq", "flow.cal.col.error"].map(k => T(k)),
      rows: r.panels.map((/** @type {any} */ p) => { const c = p.curve, rg = Array.isArray(c.range) ? `${p4(c.range[0])} – ${p4(c.range[1])}` : "–";
        return [c.analyte, c.istd || "", c.unit || "", p4(c.a), p4(c.b), p4(c.c), String(c.n), fx(c.r2, 4), p4(c.s_yx), p4(c.s_w), rg, limits(c.lod, c.unit), limits(c.loq, c.unit), c.error ? T(c.error) : ""]; }) });
    // the matrix effect: the number and its standard uncertainty, nothing else
    const effects = r.panels.flatMap((/** @type {any} */ p) => (p.curve.matrix_effect || []).map((/** @type {any} */ m) => [p.curve.analyte, m.matrix, p.curve.batch || "", fx(m.pct, 1), fx(m.u_pct, 1)]));
    if (effects.length) F.drawTable(host, { caption: T("flow.cal.matrix", { label }), label: T("flow.cal.matrix", { label }),
      head: ["flow.cal.col.analyte", "flow.cal.col.matrix", "flow.cal.col.batch", "flow.cal.col.me", "flow.cal.col.meu"].map(k => T(k)), rows: effects });
    if (r.log.length) F.drawTable(host, { caption: T("flow.cal.log", { label }), label: T("flow.cal.log", { label }), head: ["flow.cal.col.analyte", "flow.cal.col.sample", "flow.cal.col.choice", "flow.cal.col.reason", "flow.cal.col.note"].map(k => T(k)),
      rows: r.log.map((/** @type {any} */ l) => [l.analyte, l.sample, l.choice, word(WHY, l.reason), l.note]) });
  };
  F.openCurve = (/** @type {HTMLElement} */ host, /** @type {any} */ doc, /** @type {string} */ label) => {
    if (!doc || doc.format !== "calibration/1") { host.append(F.el("p", { class: "fl-note", role: "alert", text: T("flow.cal.wrong", { label }) })); return; }
    open(host, doc, label);
  };

  // the block of a «Calibration line» node: the document the last run in this browser kept in OPFS (mzlab/flow/<id>.json, flow-web-quant.js)
  F.extraResults.push((/** @type {any} */ S, /** @type {any} */ node) => {
    const id = (node.ids || []).find((/** @type {string} */ i) => { const inst = F.instanceOf(S.plan, i); return inst && String(inst.step).split("@")[0] === "quant.curve"; });
    if (!id) return null;
    const slot = F.el("div", { class: "fl-results", "data-cal": "kept" }), name = id + ".json";
    kept(name).then(item => { slot.append(F.btn("file", T("flow.cal.open", { name }), () => show(S, id, item), name)); }, () => { /* nothing kept yet */ });
    return slot;
  });
})();
