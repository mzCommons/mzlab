// @ts-check
// Emerging signals as tables: the tracks, what each campaign saw, and the list to acquire again. It stands on the table of flow-report-tables.js.
// Every status, reason and number is the engine's (flow_reports/emerging.rs; the joins of rows come from emerging_map.rs): nothing is computed here.
(() => {
  "use strict";
  const G = /** @type {any} */ (window), U = G.QTOOLS.guided, { node, button, save } = U, { table, signal, whys, shown } = U.reportKit;
  const t = (/** @type {string} */ key) => I18N.t(`flow.report.${key}`);
  const word = (/** @type {string} */ code) => { const key = `flow.report.emerging.${code}`, words = I18N.t(key); return words === key ? code.replaceAll("_", " ") : words; };

  /** the proposal the worker made for the tracks, by track id @param {any} map */
  const proposed = map => new Map((map?.tracks || []).map((/** @type {any} */ x) => [x.track_id, x]));
  const has = (/** @type {any} */ spectrum) => spectrum ? t("yes") : t("no");

  /** @param {HTMLElement} host @param {any} payload @param {any} c */
  function emerging(host, payload, c) {
    if (!Array.isArray(payload.tracks)) { host.append(node("p", t("emergingNeeds"))); return; }
    const map = payload.proposal, from = proposed(map);
    if (map) host.append(node("p", `${t("emergingShift")} · ${map.shifts.map((/** @type {any} */ s) => `${s.campaign} ${shown(s.shift_min)} (${s.rows})`).join("; ")}. ${t("emergingNote")}`));
    else host.append(node("p", t("emergingExplicit")));
    /** @type {any[]} */ const tracks = [], seen = [], again = [];
    for (const k of payload.tracks) {
      const obs = k.observations, last = [...obs].reverse().find((/** @type {any} */ o) => o.signal === "detected") || obs[0], p = from.get(k.track_id);
      const campaigns = obs.filter((/** @type {any} */ o) => o.signal === "detected").map((/** @type {any} */ o) => o.campaign).join(", ");
      tracks.push({ row: last.row_uid, flagged: k.flags.length > 0, cells: [signal(c, p ? p.rows[0] : last.row_uid), word(k.status), k.first_detected ?? "—", campaigns || "—",
        p ? word(p.match) : word(last.match ?? "unique"), p ? p.rows.length : "—", p ? p.max_mz_ppm : null, p ? p.max_rt_min : null, p?.spectrum_check === "agree" || p?.spectrum_check === "differ" ? `${word(p.spectrum_check)} (${shown(p.spectrum_similarity)})` : has(last.spectrum), p?.isotope_check === "agree" || p?.isotope_check === "differ" ? word(p.isotope_check) : "—", whys(k.flags)] });
      for (const o of obs) seen.push({ row: o.row_uid, flagged: o.match !== "unique" || o.signal !== "detected" && o.signal !== "absent",
        cells: [signal(c, o.row_uid), o.campaign, { uid: o.file_uid, row: o.row_uid }, word(o.signal), o.area, word(o.match ?? "unique"), o.aligned_rt_min, o.mz,
          (o.evidence || []).map(word).join(", ") || "—", (o.alternatives || []).map((/** @type {string} */ u) => signal(c, u)).join("; ") || "—"] });
    }
    for (const r of payload.review_candidates) again.push({ row: r.row_uid, cells: [signal(c, r.row_uid), r.mz, r.aligned_rt_min, { uid: r.file_uid, row: r.row_uid }, has(r.spectrum)] });
    host.append(node("p", t("emergingCarry")));
    table(host, { id: "tracks", c, lines: tracks, all: true, head: ["signalName", "status", "firstDetected", "campaignsSeen", "correspondence", "rowsJoined", "maxPpm", "maxRt", "spectrum", "isotope", "reasons"] });
    table(host, { id: "observations", c, lines: seen, head: ["signalName", "campaign", "file", "status", "area", "correspondence", "rt", "mz", "evidence", "alternatives"] });
    table(host, { id: "reacquire", c, lines: again, all: true, head: ["signalName", "mz", "rt", "file", "spectrum"] });
    if (again.length) host.append(button(t("saveList"), () => save("reacquire.csv", csv(again, c))));
  }

  /** the list as a CSV: signal, m/z, aligned RT (min), file, whether a spectrum came with it @param {{ cells: any[] }[]} lines @param {any} c */
  function csv(lines, c) {
    const q = (/** @type {any} */ v) => `"${String(v?.uid ? c.files.get(v.uid)?.file ?? v.uid : v ?? "").replaceAll('"', '""')}"`;
    return [["signal", "mz", "rt_min", "file", "spectrum"].map(q).join(","), ...lines.map(l => l.cells.map(q).join(","))].join("\r\n") + "\r\n";
  }

  U.reportViews.emerging = emerging;
})();
