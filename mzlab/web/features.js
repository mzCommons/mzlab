// @ts-check
// @ts-strict
"use strict";
// Central switches of the features that can be hidden: the code stays, the interface does not show it. A switch is moved only for development
// and tests, never from the interface: «?name=1» or «?name=0» in the address, or localStorage «mzlab.dev.name» = «1» or «0».
//   lists: the reference-lists panel (button, palette, context action); always on.
//   targetScreening: the HRMS Target Screening tab of the Known contaminants panel (liste.js, liste-target.js; hidden since the panel shows the lists directly): «?targetscreening=1» or «mzlab.dev.targetscreening» = «1».
//   flow: visible by default. sito.js applies ?flow=0 before paint and tpmine-loader.js sets window.MZLAB_FLOW.
//   qaqc: the QA/QC panel and everything that points to it (button, palette, normalising on an internal standard, section 4 of the report); hidden for now, «?qaqc=1» shows it.
//     To show it to everyone again: `on("qaqc", true)` below, and `qaqc=True` in `Run.page` of tests_e2e/lib.py.
// Read by barra.js (commands: `feature: "qaqc"`), profilo.js, rapporto.js. The roles (QC, dark) of SAMPLES and the workflow file keep working.
const FEATURES = (() => {
  const on = (name, byDefault = false) => {
    try {
      const q = new URLSearchParams(location.search).get(name);
      if (q === "1") return true;
      if (q === "0") return false;
    } catch (_) { /* no address */ }
    try {
      const kept = localStorage.getItem(NOMI.KEY("dev." + name));
      return kept === null ? byDefault : kept === "1";
    } catch (_) { return byDefault; }
  };
  return { qaqc: on("qaqc"), lists: true, get flow() { return window.MZLAB_FLOW === true; }, get targetScreening() { return on("targetscreening"); } };      // a getter: tests turn it on without a reload
})();
window.FEATURES = FEATURES;
if (!FEATURES.lists) { const p = document.getElementById("sb-panel-lists"); if (p) p.remove(); }
if (!FEATURES.qaqc) { const p = document.getElementById("sb-panel-qaqc"); if (p) p.remove(); }
