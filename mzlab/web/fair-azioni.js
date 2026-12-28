// @ts-check
// Download-menu entries «MassBank record» and «SIRIUS 6 .ms» of an HR MS2 spectrum. Only the entries live at start-up; fair.js (the
// record builders and the dialog) is fetched with loadScript() when one is chosen, to keep the start-up list light (tests/test_peso_avvio.py).
if (typeof AZIONI !== "undefined") {
  /** @param {any} c */
  const ok = c => c.p.level === 2;
  // same gate as FAIR.available (an HR MS2 spectrum that WORKFLOW can read), without loading fair.js
  /** @param {any} c */
  const can = c => { try { const x = window.WORKFLOW && WORKFLOW.extractSpecData(c.p); return !!x && !x.isLr; } catch (_) { return false; } };
  /** @param {any} c @param {"massbank" | "sirius"} f */
  const run = (c, f) => loadScript("m:fair.js").then(() => FAIR[f](c.p));
  AZIONI.register({ id: "spec.exportMassbank", group: "lib", order: 3, views: ["spec"], menu: false, download: true, visible: ok, available: can, name: () => I18N.t("ctx.spec.exportMassbank"), run: /** @param {any} c */ c => run(c, "massbank") });
  AZIONI.register({ id: "spec.exportSirius", group: "lib", order: 3, views: ["spec"], menu: false, download: true, visible: ok, available: can, name: () => I18N.t("ctx.spec.exportSirius"), run: /** @param {any} c */ c => run(c, "sirius") });
  // the app only (SIRIUS refuses web pages): the same dialog, because the adduct goes with the spectrum, with the focus on its Send button
  AZIONI.register({ id: "spec.sendSirius", group: "lib", order: 3, views: ["spec"], menu: false, download: true, visible: /** @param {any} c */ c => !!window.MZLAB_DESKTOP && ok(c), available: can, name: () => I18N.t("fair.si.send") + "…", run: /** @param {any} c */ c => run(c, "sirius").then(() => document.getElementById("fa-send")?.focus()) });
}
