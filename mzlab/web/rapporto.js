// @ts-strict
"use strict";
// Study report: what start-up keeps of it. The candidates annotated in the session are collected here from the first one (libreria-finestra.js) and go in
// the workflow file; the code that builds and saves the report is rapporto-corpo.js, read at the first export (it sets window.RAPPORTO with everything).
(() => {
  // candidates annotated in the session (confidence level and evidence), kept in the workflow file
  const cands = new Map();

  // libreria.js calls this every time it assesses the candidates of one spectrum (and again after the chemist's decision)
  function note(lv, q) {
    if (!lv) return;
    // an analogue, a suspect and a hit that failed the checks are never written as the candidate itself
    const rejected = lv.why === "none" || lv.why === "formula";
    const b = lv.why === "analogo" ? lv.analog : lv.why === "suspect_fragments" ? lv.suspect : rejected ? lv.nearest || lv.best : lv.best;
    const as = lv.why === "analogo" ? "lib.an.name" : lv.why === "suspect_fragments" ? "lv.cand.suspect" : rejected ? "lv.cand.rejected" : "";
    const key = (q && q.title || "") + "|" + (q && q.prec != null ? q.prec : "");
    cands.set(key, { spectrum: q && q.title || "", precursor: q && q.prec != null ? q.prec : null, candidate: b && b.name ? (as ? `${I18N.t(as)}: ` : "") + b.name : "", library: b ? (b.lib || "") : "",
      proposed: lv.proposed, decided: lv.decided || null, level: lv.decided || lv.proposed, profile: lv.profile || "", evidence: (lv.lines || []).slice(), reason: lv.decisive || "" });
  }
  const candidates = () => [...cands.values()];
  const setCandidates = a => { cands.clear(); (a || []).forEach(c => cands.set((c.spectrum || "") + "|" + (c.precursor != null ? c.precursor : ""), c)); };

  const real = (/** @type {string} */ f) => (/** @type {any[]} */ ...a) => loadScript("rapporto-corpo.js").then(() => /** @type {any} */ (window).RAPPORTO[f](...a));
  /** @type {any} */ (window).RAPPORTO = { build: real("build"), export: real("export"), note, candidates, setCandidates };
})();
