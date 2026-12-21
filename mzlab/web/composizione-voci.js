// @ts-strict
"use strict";
// What start-up keeps of «Formule compatibili» (composizione.js, read on its first use): the two entries of the chromatogram menu and COMP.open / COMP.tree,
// which read the script and then do the call. Classic script, loaded after hr.js. The rest of COMP (rd, wr, IONS...) exists once composizione.js has run:
// elementare-pannello.js is only drawn after banco.js has read it.
(() => {
  const real = /** @param {string} f @param {any[]} a */ (f, a) => loadScript("composizione.js").then(() => /** @type {any} */ (window).COMP[f](...a));
  /** @type {any} */ (window).COMP = { open: (/** @type {any} */ ...a) => real("open", a), tree: (/** @type {any} */ ...a) => real("tree", a) };
  // the chromatogram menu: the fragmentation tree of a high-resolution MS2 file
  if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.tree", group: "lib", order: 2, views: ["chrom"], name: () => I18N.t("ctx.chrom.tree"),
    visible: c => !!window.HR && HR.isHr(E.files[c.k], 2) && E.files[c.k].kind === ESP.ms2, run: c => real("tree", [c.k]) });
  // the chromatogram menu: the mass error of the contaminant ions of a high-resolution MS1 file (masscal.js, loaded on first use)
  if (typeof AZIONI !== "undefined") AZIONI.register({ id: "chrom.masscal", group: "lib", order: 3, views: ["chrom"], name: () => I18N.t("ctx.chrom.masscal"),
    visible: c => !!window.HR && HR.isHr(E.files[c.k], 1) && E.files[c.k].kind !== ESP.ms2, run: c => import("./masscal.js").then(m => m.open(c.k)) });
})();
