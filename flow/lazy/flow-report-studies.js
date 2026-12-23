// @ts-check
// The reports that compare samples, as tables: coverage of a threshold, paired samples, fingerprints, campaigns, agreement of two methods.
// They stand on the table of flow-report-tables.js. Every number, decision and reason is the engine's (flow_reports/<report>.rs); nothing is computed here.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, { node } = U, { table, signal, why, whys, svg, shown, nameOf } = U.reportKit;
  const t = (/** @type {string} */ key) => I18N.t(`flow.report.${key}`);
  const reason = (/** @type {string} */ code) => code ? why(code) : "";
  const yes = (/** @type {any} */ v) => v === true ? t("yes") : v === false ? t("no") : null;
  const word = (/** @type {string} */ group, /** @type {string} */ code) => { const key = `flow.report.${group}.${code}`, words = I18N.t(key); return words === key ? code : words; };
  const say = (/** @type {HTMLElement} */ host, /** @type {string} */ text) => host.append(node("p", text));

  /** Points on two axes, with horizontal guides. @param {{ title: string, x: string, y: string, points: { x: number, y: number, name: string, hollow?: boolean }[], guides?: [number, string][] }} o */
  function scatter({ title, x: nameX, y: nameY, points, guides = [] }) {
    const W = 640, H = 300, L = 84, R = 16, T = 14, B = 40;
    const span = (/** @type {number[]} */ v) => { let a = Infinity, b = -Infinity; for (const n of v) { a = Math.min(a, n); b = Math.max(b, n); } const m = (b - a || Math.abs(a) || 1) * 0.08; return [a - m, b + m]; };
    const [x0, x1] = span(points.map(p => p.x)), [y0, y1] = span([...points.map(p => p.y), ...guides.map(g => g[0])]);
    const x = (/** @type {number} */ v) => L + (v - x0) / (x1 - x0) * (W - L - R), y = (/** @type {number} */ v) => T + (y1 - v) / (y1 - y0) * (H - T - B);
    const pic = svg("svg", { viewBox: `0 0 ${W} ${H}`, role: "img", "aria-label": `${title}. ${nameX}, ${nameY}. ${points.length} ${t("pointsShown")}` });
    pic.style.cssText = "width:100%;max-width:60rem;color:var(--ink)";
    const words = { fill: "currentColor", "font-size": 12 };
    pic.append(svg("path", { d: `M${L} ${T}V${H - B}H${W - R}`, fill: "none", stroke: "currentColor", "stroke-width": 1 }));
    for (const v of [x0, (x0 + x1) / 2, x1]) pic.append(svg("text", { x: x(v), y: H - B + 15, "text-anchor": v === x0 ? "start" : v === x1 ? "end" : "middle", ...words }, String(Number(v.toPrecision(3)))));
    for (const v of [y0, (y0 + y1) / 2, y1]) pic.append(svg("text", { x: L - 6, y: y(v) + 4, "text-anchor": "end", ...words }, String(Number(v.toPrecision(3)))));
    pic.append(svg("text", { x: (L + W - R) / 2, y: H - 6, "text-anchor": "middle", ...words }, nameX), svg("text", { x: 12, y: (T + H - B) / 2, "text-anchor": "middle", transform: `rotate(-90 12 ${(T + H - B) / 2})`, ...words }, nameY));
    for (const [v, name] of guides) pic.append(svg("path", { d: `M${L} ${y(v)}H${W - R}`, stroke: "var(--muted)", "stroke-width": 1.5, "stroke-dasharray": "5 4" }), svg("text", { x: W - R - 2, y: y(v) - 4, "text-anchor": "end", ...words }, name));
    for (const p of points) {
      const dot = svg("circle", { cx: x(p.x), cy: y(p.y), r: 4.5, fill: p.hollow ? "var(--panel)" : "var(--accent)", stroke: "var(--accent)", "stroke-width": 1.6 });
      dot.append(svg("title", {}, `${p.name}: ${shown(p.x)}, ${shown(p.y)}`));
      pic.append(dot);
    }
    return pic;
  }

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function coverage(host, payload, c) {
    say(host, t("coverageNote"));
    table(host, { id: "coverageGrid", c, all: true,
      head: ["signalName", "sampleName", "file", "matrix", "methodName", "thresholdValue", "thresholdVersion", "canDetect", "canQuantify", "lod", "loq", "sampleValue", "censoring", "decision", "status", "note"],
      lines: payload.grid.map((/** @type {any} */ g) => ({ row: g.row_uid, flagged: g.status !== "comparable", cells: [signal(c, g.row_uid), g.sample, { uid: g.file_uid }, g.matrix, g.method_version,
        g.threshold ? [g.threshold.value, g.threshold.unit].filter(v => v !== undefined).join(" ") : null, g.threshold?.version, yes(g.detect), yes(g.quantify), g.lod, g.loq, g.value,
        g.censor && g.censor !== "none" ? word("censor", g.censor) : null, word("decide", g.decision), word("cover", g.status), reason(g.reason)] })) });
  }

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function paired(host, payload, c) {
    if (!payload.rows) { say(host, t("chooseGroups")); return; }
    const unit = payload.unit ? ` (${payload.unit})` : "";
    say(host, `${t("pairedNote")} ${t("before")}: ${payload.reference}. ${t("after")}: ${payload.treatment}. ${t(payload.measure === "quantity" ? "measureQuantity" : "measureArea")}${unit}.`);
    // the TP chain names a candidate on the row of the attribution table; a run without it has none
    const candidate = (/** @type {string} */ row) => { const a = c.place.get(row); return a && ["parent", "tp", "in-source fragment"].includes(a.tp) ? [a.tp === "tp" ? t("candidateTp") : a.tp, a.name].filter(Boolean).join(": ") : null; };
    /** @type {any[]} */ const rows = [], pairs = [];
    for (const r of payload.rows) {
      const name = signal(c, r.row_uid);
      rows.push({ row: r.row_uid, cells: [name, candidate(r.row_uid), r.n, r.unpaired, r.increased, r.decreased, r.ties, r.mean_difference, r.se, r.p, r.q] });
      for (const p of r.pairs) pairs.push({ row: r.row_uid, flagged: p.exclusion !== "", cells: [name, p.pair, p.reference_files.map((/** @type {string} */ uid) => ({ uid })), p.reference,
        p.treatment_files.map((/** @type {string} */ uid) => ({ uid })), p.treatment, p.difference, p.ratio, reason(p.exclusion)] });
    }
    table(host, { id: "pairedSignals", c, lines: rows, head: ["signalName", "candidate", "pairs", "unpaired", "increased", "decreased", "ties", "meanDifference", "se", "pValue", "qValue"] });
    table(host, { id: "pairedMembers", c, all: true, lines: pairs, head: ["signalName", "pair", "beforeFile", "before", "afterFile", "after", "difference", "pairRatio", "note"] });
    left(host, payload.excluded_files, c);
  }

  /** the injections a report left out @param {HTMLElement} host @param {string[]} files @param {any} c */
  function left(host, files, c) {
    if (files?.length) table(host, { id: "leftOut", c, head: ["file"], lines: files.map(uid => ({ row: "", cells: [nameOf(c, uid)] })) });
  }

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function fingerprint(host, payload, c) {
    // batches first: a group that lives in one batch only cannot be told from that batch
    const lap = payload.batch_overlap;
    say(host, `${t("batchOverlap")}: ${word("overlap", lap.status)}`);
    table(host, { id: "batchCounts", c, head: ["groupName", "batch", "samplesCount"], lines: lap.counts.map((/** @type {any} */ g) => ({ row: "", cells: [g.group || "—", g.batch || "—", g.n] })) });
    say(host, t("fingerprintNote"));
    if (payload.status !== "exploratory") say(host, word("profile", payload.status));
    const share = (payload.explained || []).map((/** @type {number} */ v) => shown(Number((100 * v).toFixed(1))));
    const axis = (/** @type {number} */ k) => `PC${k + 1}${share[k] ? ` (${share[k]}%)` : ""}`;
    const at = payload.scores.filter((/** @type {any} */ s) => s.scores?.length > 1);
    if (at.length) host.append(scatter({ title: t("scorePlot"), x: axis(0), y: axis(1), points: at.map((/** @type {any} */ s) => ({ x: s.scores[0], y: s.scores[1], name: [nameOf(c, s.file_uid), s.group, s.batch].filter(Boolean).join(", ") })) }));
    const near = /** @type {[string, string][]} */ ([["nearest_repeat", "nearRepeat"], ["nearest_group", "nearGroup"], ["nearest_blank", "nearBlank"], ["nearest_qc", "nearQc"]]);
    /** @type {any[]} */ const drivers = [];
    for (const s of payload.scores) for (const [k] of near) for (const d of s[k]?.drivers || [])
      drivers.push({ row: d.row_uid, cells: [signal(c, d.row_uid), { uid: s.file_uid }, t(`to.${k}`), { uid: s[k].file_uid }, s[k].distance, d.squared_delta] });
    table(host, { id: "profileScores", c, head: ["file", "sampleName", "role", "groupName", "batch", "injectionOrder", "inFit", "pc1", "pc2", ...near.map(n => n[1])],
      lines: payload.scores.map((/** @type {any} */ s) => ({ row: "", cells: [nameOf(c, s.file_uid), s.sample, s.role, s.group, s.batch, s.order, yes(s.fit_sample), s.scores?.[0], s.scores?.[1], ...near.map(([k]) => s[k]?.distance)] })) });
    table(host, { id: "profileDrivers", c, lines: drivers, head: ["signalName", "file", "comparedWith", "nearestFile", "distance", "contribution"] });
    table(host, { id: "profileLoadings", c, head: ["signalName", "pc1", "pc2"], lines: payload.features.map((/** @type {any} */ f) => ({ row: f.row_uid, cells: [signal(c, f.row_uid), f.loadings?.[0], f.loadings?.[1]] })) });
    if (payload.excluded.length) table(host, { id: "profileExcluded", c, head: ["signalName", "note"], lines: payload.excluded.map((/** @type {any} */ f) => ({ row: f.row_uid, cells: [signal(c, f.row_uid), reason(f.reason)] })) });
  }

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function campaigns(host, payload, c) {
    say(host, t("campaignsNote"));
    /** @type {any[]} */ const rates = [], samples = [];
    const levels = /** @type {[string, string][]} */ ([["original", "ownLimit"], ["harmonized", "commonLimit"], ["higher", "higherLimit"]]);
    for (const a of payload.targets) for (const s of a.strata) {
      const head = [a.analyte, s.matrix, s.method_version], limit = [null, s.threshold, s.higher_threshold];
      for (const r of s.rates) levels.forEach(([k, name], i) => rates.push({ row: a.row_uid, cells: [...head, r.campaign, t(name), limit[i], a.unit, r[k].positive, r[k].eligible, r[k].excluded, r[k].rate, r[k].wilson95_low, r[k].wilson95_high] }));
      for (const x of s.rows) samples.push({ row: a.row_uid, flagged: levels.some(([k]) => x[k] === null), cells: [...head, x.campaign, x.sample, { uid: x.file_uid }, x.value, a.unit, x.censor && x.censor !== "none" ? word("censor", x.censor) : null,
        x.original_limit, ...levels.map(([k]) => yes(x[k])), whys(levels.map(([k]) => x[`${k}_reason`]).filter(Boolean))] });
    }
    table(host, { id: "campaignRates", c, lines: rates, head: ["analyte", "matrix", "methodName", "campaign", "limitUsed", "limitValue", "unit", "aboveLimit", "eligible", "excludedCount", "rate", "rateLow", "rateHigh"] });
    table(host, { id: "campaignSamples", c, all: true, lines: samples, head: ["analyte", "matrix", "methodName", "campaign", "sampleName", "file", "sampleValue", "unit", "censoring", "ownLimitValue", "aboveOwn", "aboveCommon", "aboveHigher", "note"] });
  }

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function agreement(host, payload, c) {
    const { first, second, targets: asked } = payload.settings;
    say(host, `${t("agreementNote")} ${t("firstMethod")}: ${first}. ${t("secondMethod")}: ${second}.`);
    /** @type {any[]} */ const strata = [], pairs = [];
    for (const [analyte, a] of /** @type {[string, any][]} */ (Object.entries(payload.targets))) {
      const rows = asked[analyte].rows;
      for (const s of a.strata) {
        strata.push({ row: rows[first], series: { analyte, unit: a.unit, s }, cells: [analyte, s.matrix, s.both, s.first_only, s.second_only, s.neither, s.mcnemar_exact, s.quantitative_n, s.bias, s.lower, s.upper, a.unit, reason(s.limits_unavailable)] });
        for (const p of s.pairs) pairs.push({ row: rows[first], flagged: p.discordant === true || !!(p.first_reason || p.second_reason), cells: [analyte, s.matrix, p.aliquot, p.first_file ? { uid: p.first_file } : null, p.first_value,
          p.second_file ? { uid: p.second_file, row: rows[second] } : null, p.second_value, p.difference, p.mean, yes(p.discordant), reason(p.first_reason), reason(p.second_reason), reason(p.reason)] });
      }
      left(host, a.excluded_files, c);
    }
    const plot = node("div");
    host.append(plot);
    const pick = (/** @type {any} */ l) => { draw(plot, l.series, c); /** @type {HTMLElement | null} */ (plot.querySelector("h5"))?.focus(); };
    table(host, { id: "agreementStrata", c, pick, lines: strata, head: ["analyte", "matrix", "bothFound", "firstOnly", "secondOnly", "neither", "mcnemar", "quantPairs", "bias", "lowerLimit", "upperLimit", "unit", "note"] });
    table(host, { id: "agreementPairs", c, all: true, lines: pairs, head: ["analyte", "matrix", "aliquot", "firstFile", "firstValue", "secondFile", "secondValue", "difference", "pairMean", "discordant", "firstNote", "secondNote", "note"] });
    if (strata[0]) draw(plot, strata[0].series, c);
  }

  /** difference against mean of the pairs both methods quantify @param {HTMLElement} host @param {{ analyte: string, unit: string, s: any }} o @param {any} c */
  function draw(host, { analyte, unit, s }, c) {
    const title = node("h5", `${t("differencePlot")} · ${analyte} · ${s.matrix}`), both = s.pairs.filter((/** @type {any} */ p) => p.difference !== undefined);
    title.tabIndex = -1;
    host.replaceChildren(title);
    if (!both.length) { say(host, t("noPairs")); return; }
    const guides = /** @type {[number, string][]} */ ([[s.bias, t("bias")], [s.lower, t("lowerLimit")], [s.upper, t("upperLimit")]].filter(g => Number.isFinite(g[0])));
    host.append(scatter({ title: title.textContent || "", x: `${t("pairMean")} (${unit})`, y: `${t("difference")} (${unit})`, guides,
      points: both.map((/** @type {any} */ p) => ({ x: p.mean, y: p.difference, name: [p.aliquot, nameOf(c, p.first_file), nameOf(c, p.second_file)].join(", ") })) }));
  }

  Object.assign(U.reportViews, { coverage, paired, fingerprint, campaigns, agreement });
})();
