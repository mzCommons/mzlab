// @ts-check
// «What is it?»: when no library hit passes the source gates (entropy, shared peaks, precursor error) the window says so on the tab, on every row and in the detail,
// with the gate that fails and what it needs. The rule is LIVELLI.failing (the gates of the level), so the words and the level never disagree; nothing here decides a level.
const W_ = /** @type {any} */ (window);
const t = (/** @type {string} */ k, /** @type {any} */ a) => W_.I18N.t(k, a);
const LV = () => W_.LIVELLI;
/** The source gates one hit fails (assess of that hit alone: the same gates and thresholds as the level), with the words the row needs. */
const failing = (/** @type {any} */ c) => LV().assess({ cands: [c], nScans: 1 }).gates.filter((/** @type {any} */ g) => !g.ok && g.role === "source").map((/** @type {any} */ g) => {
  const dm = g.id === "score" ? 2 : g.unit === "ppm" || g.unit === "min" ? 1 : 0, f = (/** @type {number} */ v) => W_.I18N.fix(v, dm), u = g.unit ? " " + g.unit : "";
  return { label: t(`lv.gate.${g.id === "score" ? "ent" : g.id}`), value: (g.value == null ? "–" : f(g.value)) + (g.value == null ? "" : u), need: `${g.op === "<=" ? "≤" : "≥"} ${f(g.thr)}${u}` };
});
/** The failing source gates of one hit, in words: «shared peaks 2 (needs ≥ 6) · entropy 0.48 (needs ≥ 0.75)». Empty when it passes. */
export const whyBelow = (/** @type {any} */ r) => failing(r).map((/** @type {any} */ g) => t("lw.below.gate", g)).join(" · ");
/** True when there are hits and every one fails a source gate: the table is then «Below the gates», never a list of candidates. */
export const noneAbove = (/** @type {any[] | undefined} */ results) => !!results && results.length > 0 && results.every(r => failing(r).length > 0);
/** The label of the first tab. */
export const tabLabel = (/** @type {any[] | undefined} */ results) => t(noneAbove(results) ? "lw.below.tab" : "lw.tab.cand", { n: results ? results.length : 0 });
/** The line under the name of a row of a table without a winner (empty text otherwise). */
export const rowWhy = (/** @type {any} */ r) => t("lw.below.row", { why: whyBelow(r) });
/** The note of the detail pane for a hit under the gates, by the level of the query: «No library match, exact mass only» at L5, «only tentative» at L3a and L3b. */
export const detailNote = (/** @type {any} */ r, /** @type {string | undefined} */ level) => t(level === "5" ? "lw.below.detail5" : level === "3a" || level === "3b" ? "lw.below.detail3" : "lw.below.detail", { why: whyBelow(r) });
