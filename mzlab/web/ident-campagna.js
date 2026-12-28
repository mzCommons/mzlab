// @ts-strict
// «Libraries» tab opened from a feature of a campaign (LIB-ASSIGN, part 1): the feature's MS2 is the query, and «Assign» saves the candidate as a decision of
// `feature_decisions.csv` with the engine's route (`campaign decide`: the same JSON, the same bytes in the site, the app and the CLI). Pure builders here; the page
// of the Bench 2b (TP_Mine/js/52_attributio_banco.js) hands over the campaign (pool, files, root, folder handle) and the review of the feature.

/** The levels a campaign decision may carry (the engine's list): the tab's 1, 4, 5 and 0 stay with the cascade. */
export const CAMPAIGN_LEVELS = ["", "2a", "2b", "3a", "3b"];
/** @typedef {{ pool: any, files: any[], root: string, dir?: any, pol: string, id: number, onSaved: (text: string, path: string) => Promise<void> | void }} Campaign */

/** The spectrum the tab searches for a feature of the review `rev` (the Bench's `attributioReview` answer): the MS2 peaks as [m/z, relative], the precursor, the polarity.
 * A campaign is a high-resolution screening: 10 ppm, as the tab does for such files. `null` without MS2. */
export function featureSpectrum(/** @type {any} */ rev) {
  const view = rev && rev.proposal && rev.proposal.evidence && rev.proposal.evidence.view, peaks = view && view.peaks ? view.peaks.map((/** @type {any} */ p) => [p.mz, p.rel]).filter((/** @type {number[]} */ p) => p[1] > 0) : [];
  if (!peaks.length || !(rev.mz > 0)) return null;
  const pol = String(rev.pol).toUpperCase().startsWith("NEG") ? -1 : 1;
  return { level: 2, camp: true, _q: { peaks, prec: Number(rev.mz), pol, rt: rev.rt == null ? null : Number(rev.rt), f: { k: `${rev.pol}${rev.id}`, label: `${rev.pol} ${rev.id}`, polarity: pol > 0 ? "positive" : "negative" },
    title: `${rev.pol} ${rev.id}`, prof: { hr: true, v: 10, unit: "ppm" } } };
}

/** The justification the engine requires for a 2b or a changed level: what the program saw, in one line; the user's choice is the decision, not this text. */
const noteOf = (/** @type {any} */ r, /** @type {boolean} */ analog) => `Library ${analog ? "analog" : "match"}: ${r.name} (${r.lib}${r.accession ? " " + r.accession : ""}), cosine ${Number(r.cos).toFixed(2)}, ${r.shared} matched peaks.`;

/** The reference key as the library states it, and how far the match supports it (the engine's `evidence_scope`). */
const scopeOf = (/** @type {any} */ r) => !r.scope ? "" : `${r.ik ? `Reference ${r.ik}. ` : ""}Supported resolution: ${r.scope.supported_resolution}; stereochemistry ${r.scope.stereochemistry}.`;

/** The decision JSON of `campaign decide` for the candidate `r` of the search `res` (a table row of the tab), as the Bench 2b builds it. `by` and `day` are the reviewer and the date. */
export function decisionOf(/** @type {{ pol: string, id: number }} */ camp, /** @type {any} */ r, /** @type {string} */ level, /** @type {boolean} */ analog, /** @type {string} */ by, /** @type {string} */ day) {
  const lv = CAMPAIGN_LEVELS.includes(level) ? level : "";
  return { pol: camp.pol, id: camp.id, level: lv, name: String(r.name || ""), identity: String(r.formula || ""), group: "", justification: noteOf(r, analog), decided_on: day, decided_by: by, rt_check: "",
    evidence: { type: analog ? "analog" : "library", library: String(r.lib || ""), entry: String(r.accession || ""), cosine: r.cos, matched: r.shared, delta_mz: r.dm ?? "", delta_formula: String(r.df || ""), note: scopeOf(r) }, checklist: [] };
}

const today = () => { const t = new Date(); return `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`; };
/** The reviewer the Bench 2b keeps (the same key, so one name serves both). */
export const reviewer = () => { try { return localStorage.getItem(/** @type {any} */ (window).NOMI.KEY("attributio.reviewer")) || ""; } catch (_) { return ""; } };
export const rememberReviewer = (/** @type {string} */ v) => { try { localStorage.setItem(/** @type {any} */ (window).NOMI.KEY("attributio.reviewer"), v); } catch (_) { /* optional */ } };

/** Saves the decision as the Bench 2b does: the engine merges it into the decisions file, written in the folder when the browser may, else downloaded; then the notebook and the table follow.
 * Answers the line to show. Throws the engine's refusal (a missing reviewer, a level the rules refuse). */
export async function saveAssignment(/** @type {Campaign} */ camp, /** @type {any} */ r, /** @type {string} */ level, /** @type {boolean} */ analog, /** @type {string} */ by) {
  const W = /** @type {any} */ (window), d = decisionOf(camp, r, level, analog, by, today());
  const x = await camp.pool.attributioDecision(camp.files, camp.root, JSON.stringify(d)), path = String(x.summary.path), name = path.split("/").pop() || "feature_decisions.csv";
  const wrote = x.summary.written || await W.ATTRIBUTIO_BANCO.writeInFolder(camp.dir, path, x.text);
  if (!wrote) { const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([x.text], { type: "text/csv;charset=utf-8" })); a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 2000); }
  if (W.WORKFLOW && W.WORKFLOW.logOp) W.WORKFLOW.logOp("attributio", { attributio: { decision: { pol: d.pol, id: d.id, level: d.level, checklist: d.checklist, by, on: d.decided_on }, feature_decisions: x.text } });
  await camp.onSaved(x.text, path);
  return { path, wrote };
}
