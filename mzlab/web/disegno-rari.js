// @ts-strict
// Two parts of Ketcher are heavy and rarely used: the macromolecules editor (the window that makes a monomer needs it) and the 3D viewer.
// They load on their first use (tools/ketcher_on_demand.py). A tool group that shows their button takes them ahead, so they open at once, offline too.

/** `ch`: the tool groups shown now, `w`: the window of the editor. */
export function rareParts(/** @type {any} */ w, /** @type {Record<string, boolean>} */ ch) {
  if (ch.bio && !w.mzlabMonomers) { w.mzlabMonomers = 1; w.dispatchEvent(new w.Event("mzlab-monomers")); }
  const d = w.document;
  if (!ch.calc || !w.mzlabViewer || d.getElementById("tp-viewer")) return;
  d.head.appendChild(Object.assign(d.createElement("link"), { id: "tp-viewer", rel: "prefetch", href: w.mzlabViewer }));
}
