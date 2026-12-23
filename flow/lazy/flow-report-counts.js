// @ts-check
// The two reports that count samples, as tables: occurrence of each analyte and co-occurrence of two analytes.
// They stand on the table of flow-report-tables.js. Every count, denominator and reason is the engine's (flow_reports/occurrence.rs, mixtures.rs).
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, { node } = U, { table, why } = U.reportKit;
  const t = (/** @type {string} */ key) => I18N.t(`flow.report.${key}`);
  const say = (/** @type {HTMLElement} */ host, /** @type {string} */ text) => host.append(node("p", text));
  const yes = (/** @type {any} */ v) => v === true ? t("yes") : v === false ? t("no") : null;
  const place = (/** @type {any} */ s) => [s.site, s.matrix, s.period, s.method_version], PLACE = ["site", "matrix", "period", "methodName"];
  const COUNTS = ["samplesCount", "detectedCount", "quantifiedCount", "medianValue", "maximumValue", "unit", "signalsCount", "note"];

  /** the counts of the engine, each with its own denominator @param {any} n @param {string} unit */
  const counts = (n, unit) => [n.samples, `${n.detected} ${t("of")} ${n.detection_eligible}`, `${n.quantified} ${t("of")} ${n.quantification_eligible}`, n.median, n.maximum, unit, n.signals,
    Object.entries(n.exclusions).map(([code, k]) => `${why(code)}: ${k}`).join("; ")];

  /** the injections that are not an independent sample @param {HTMLElement} host @param {any} c */
  function left(host, c) {
    const out = [...c.files.values()].filter(f => f.sample_exclusion);
    if (out.length) table(host, { id: "leftOut", c, lines: out.map(f => ({ row: "", cells: [f.file, f.role, why(f.sample_exclusion)] })), head: ["file", "role", "note"] });
  }

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function occurrence(host, payload, c) {
    say(host, t("occurrenceNote"));
    /** @type {any[]} */ const all = [], strata = [], samples = [];
    for (const a of payload.targets) {
      const row = a.row_uid;
      all.push({ row, cells: [a.analyte, t(`identity.${a.identity}`), ...counts(a.counts, a.unit)] });
      for (const g of a.breakdown) strata.push({ row, cells: [a.analyte, ...place(g.stratum), ...counts(g.counts, a.unit)] });
      for (const m of a.matrix) samples.push({ row, flagged: m.reason !== "", cells: [a.analyte, m.sample, { uid: m.file_uid }, ...place(m.stratum), yes(m.signal), yes(m.detected), m.value, a.unit, m.reason && why(m.reason)] });
    }
    table(host, { id: "occurrenceCounts", c, lines: all, head: ["analyte", "identityName", ...COUNTS] });
    table(host, { id: "occurrenceStrata", c, lines: strata, head: ["analyte", ...PLACE, ...COUNTS] });
    table(host, { id: "occurrenceSamples", c, all: true, lines: samples, head: ["analyte", "sampleName", "file", ...PLACE, "signal", "detectedName", "sampleValue", "unit", "note"] });
    left(host, c);
  }

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function mixtures(host, payload, c) {
    say(host, t("mixturesNote"));
    if (payload.truncated) say(host, `${t("pairsCut")} ${payload.pairs.length} ${t("of")} ${payload.possible_pairs}.`);
    /** @type {any[]} */ const pairs = [], strata = [];
    for (const p of payload.pairs) {
      const row = payload.settings.targets[p.first].row_uid, empty = p.status === "no_common_coverage";
      pairs.push({ row, flagged: empty, cells: [p.first, p.second, p.eligible, p.excluded, empty ? why(p.status) : null] });
      for (const s of p.strata) strata.push({ row, cells: [p.first, p.second, ...place(s), s.eligible, s.first_count, s.second_count, s.joint, s.expected, s.null_sd] });
    }
    table(host, { id: "mixturePairs", c, all: true, lines: pairs, head: ["analyte", "secondAnalyte", "sharedSamples", "excludedCount", "note"] });
    table(host, { id: "mixtureStrata", c, lines: strata, head: ["analyte", "secondAnalyte", ...PLACE, "sharedSamples", "firstCount", "secondCount", "jointCount", "expectedCount", "expectedSd"] });
    left(host, c);
  }

  Object.assign(U.reportViews, { occurrence, mixtures });
})();
