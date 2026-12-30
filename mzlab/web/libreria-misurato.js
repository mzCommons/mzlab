// @ts-strict
// The scores before the engine joined the isotope peaks of the fragments (`measured`, docs/agenti/library-isotopes.md): the page always shows them beside the new ones.
/** @typedef {{ ent?: number | null, cos?: number | null, measured?: { ent?: number | null, cos?: number | null } | null }} Scored */

/** Whether joining the peaks changed a score that the page shows. */
const changed = (/** @type {Scored | null | undefined} */ r) => { const m = r && r.measured; return !!m && [[m.ent, r.ent], [m.cos, r.cos]].some(([a, b]) => a != null && b != null && Math.abs(a - b) >= 5e-4); };

/** «Isotope peaks joined. As measured: entropy 0.612, cosine 0.655», or an empty text when nothing changed. */
export function measuredText(/** @type {Scored | null | undefined} */ r) {
  if (!r || !r.measured || !changed(r)) return "";
  const { ent, cos } = r.measured, one = (/** @type {string} */ k, /** @type {number | null | undefined} */ v) => (v != null ? `${I18N.t(k).toLowerCase()} ${v.toFixed(3)}` : "");
  return I18N.t("lw.iso.joined", { s: [one("lib.col.entropy", ent), one("lib.col.cosine", cos)].filter(Boolean).join(", ") });
}

/** The line of a candidate under its source. */
export function measuredLine(/** @type {Scored} */ r) {
  const s = measuredText(r);
  if (!s) return null;
  const e = document.createElement("div");
  e.className = "sm muted lw-measured"; e.textContent = s; e.title = I18N.t("lw.iso.joinedTip");
  return e;
}

/** The two columns of a saved table; none when no row changed. */
export function measuredColumns(/** @type {Scored[]} */ rows) {
  const on = rows.some(changed), label = (/** @type {string} */ k) => I18N.t("lw.iso.asMeasured", { c: I18N.t(k) });
  return { head: on ? [label("lib.col.entropy"), label("lib.col.cosine")] : [], cells: (/** @type {Scored} */ r) => (on ? [r.measured?.ent ?? r.ent ?? "", r.measured?.cos ?? r.cos ?? ""] : []) };
}
