// @ts-strict
// GC-MS (electron ionisation) in the Libraries tab (LIB-EI-SEARCH-UI, #6342). An EI full scan has no precursor: the engine matches it by its fragments against the
// library entries that have none, with the Stein composite cosine (`libmatch_req` with `ei: true`, the search of `mzlab-cli spectrum match --set ei=true`).
// Here: which files are EI, the query, the retention-index row and the texts that differ from an MS² search. Imported by ident-pannello.js.
const t = (/** @type {string} */ k, /** @type {any} */ a = {}) => I18N.t(k, a);
/** The fragment window of the engine for an EI search, in Da (its own default: the request does not send one). */
export const EI_FRAG = 0.3;

/** @type {WeakMap<object, boolean>} */ const SEEN = new WeakMap();
/** Whether the file is electron ionisation: its scan filters say so («EI Scan», «EI SIM …»), as in amdis-azione.js. A file not indexed yet has no filters: asked again at the next draw. */
async function isEiFile(/** @type {any} */ f) {
  if (!f || f.k == null) return false;
  const known = SEEN.get(f); if (known !== undefined) return known;
  try {
    const l = (await J(`api/filters?k=${f.k}`)).filters || [], ei = l.some((/** @type {any} */ g) => /^EI\b/i.test(String(g.key || g.label || "")));
    if (l.length) SEEN.set(f, ei);
    return ei;
  } catch (_) { return false; }
}
/** The query of a full scan of an EI file (`ei: true`, no precursor), or null for every other spectrum. */
export async function eiQuery(/** @type {any} */ sp, /** @type {any} */ LIBS) {
  if (!sp || sp.level !== 1 || sp.uv) return null;
  const q = LIBS.queryOf(sp);
  return q && q.peaks.length && (await isEiFile(q.f)) ? { ...q, prec: null, ei: true } : null;
}

/** The retention index typed for a spectrum and the window around it: an index belongs to one spectrum, so another one starts without; the window stays. */
const RI = { key: "", ri: "", win: "" };
const read = (/** @type {string} */ s) => { const v = Number(s.trim().replace(",", ".")); return s.trim() && Number.isFinite(v) && v > 0 ? v : null; };
export function riFor(/** @type {string} */ key) { if (RI.key !== key) { RI.key = key; RI.ri = ""; } }
/** The fields an EI search adds to the message of the worker. */
export const eiFields = () => ({ ei: true, ri: read(RI.ri), riWindow: read(RI.win) });
export function riRow() {
  const box = (/** @type {string} */ id, /** @type {string} */ k, /** @type {string} */ tip, /** @type {string} */ v) => h`<label for="${id}" class="muted" title="${t(tip)}">${t(k)}</label><input type="text" inputmode="decimal" id="${id}" class="idn-ri" size="6" maxlength="10" value="${v}" title="${t(tip)}" autocomplete="off" aria-invalid="${String(!!v.trim() && read(v) === null)}">`;
  return h`<div class="idn-row sm" id="idn-ri-row">${raw(box("idn-ri", "bn.idn.ei.ri", "bn.idn.ei.riTip", RI.ri))}${raw(box("idn-riw", "bn.idn.ei.riWin", "bn.idn.ei.riWinTip", RI.win))}</div>`;
}
export function wireRi(/** @type {HTMLElement} */ b, /** @type {() => void} */ changed) {
  for (const [id, k] of /** @type {["idn-ri" | "idn-riw", "ri" | "win"][]} */ ([["idn-ri", "ri"], ["idn-riw", "win"]])) {
    const i = /** @type {HTMLInputElement | null} */ (b.querySelector("#" + id));
    if (i) i.onchange = () => { RI[k] = i.value; changed(); };
  }
}

/** The retention index of a hit in its second line: the library's, the difference to the one typed and the score without it (`ri` of libmatch/1). */
export const riOf = (/** @type {any} */ r) => {
  const e = r.ri; if (!e) return "";
  if (e.library == null) return read(RI.ri) == null ? "" : t("bn.idn.ei.riNone");
  const ri = e.library.toFixed(0);
  return e.delta == null ? t("bn.idn.ei.riLib", { ri }) : t("bn.idn.ei.riDelta", { ri, d: (e.delta >= 0 ? "+" : "") + e.delta.toFixed(0), s: e.spectrum_score.toFixed(2) });
};

/** Whether a library can hold EI spectra: what it says about itself; a library that says nothing can. */
export const hasEi = (/** @type {any} */ l) => !l.tech || l.tech === "gc_ei";
/** The line that names the package to download when no loaded library has EI spectra. */
export const eiHint = (/** @type {any[]} */ libs) => (libs.some(hasEi) ? "" : h`<p class="sm muted" id="idn-ei-hint" role="status">${t("bn.idn.ei.needLib")}</p>`);
/** The line above the buttons: technique, retention time and number of peaks (there is no precursor to show). */
export const eiLine = (/** @type {any} */ q) => t("bn.idn.ei.spec", { rt: q.rt != null ? q.rt.toFixed(2) + " min" : "–", n: q.peaks.length });
/** The heads of the two score columns: the Stein composite (the order of the list) and its reverse. */
export const eiHeads = () => h`<th scope="col" class="num" title="${t("bn.idn.ei.scoreTip")}">${t("bn.idn.ei.score")}\u00a0▾</th><th scope="col" class="num" title="${t("bn.idn.ei.revTip")}">${t("bn.idn.ei.rev")}</th>`;
