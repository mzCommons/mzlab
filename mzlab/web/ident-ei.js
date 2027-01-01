// @ts-strict
// GC-MS (electron ionisation) in the Libraries tab (LIB-EI-SEARCH-UI, #6342). An EI full scan has no precursor: the engine matches it by its fragments against the
// library entries that have none, with the Stein composite cosine (`libmatch_req` with `ei: true`, the search of `mzlab-cli spectrum match --set ei=true`).
// Here: which files are EI, the query, the retention-index row (with the n-alkane run the index comes from) and the texts that differ from an MS² search. Imported by ident-pannello.js.
const t = (/** @type {string} */ k, /** @type {any} */ a = {}) => I18N.t(k, a);
/** The fragment window of the engine for an EI search, in Da (its own default: the request does not send one). */
export const EI_FRAG = 0.5;

/** @type {WeakMap<object, boolean>} */ const SEEN = new WeakMap();
/** Whether the file is electron ionisation: its scan filters or its header say so (`EI_FILES.ask`, amdis-azione.js). A file not indexed yet is asked again at the next draw. */
async function isEiFile(/** @type {any} */ f) {
  if (!f || f.k == null) return false;
  const known = SEEN.get(f); if (known !== undefined) return known;
  try {
    const ei = await (/** @type {any} */ (window)).EI_FILES?.ask(f.k);
    if (typeof ei === "boolean") SEEN.set(f, ei);
    return !!ei;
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
/** The n-alkane run of the session (`window.MZLAB_ALKANES` = its file and the `ri-ladder/1` of `api/riladder`, the bytes of `mzlab-cli peak alkanes`): the EI search sends it and the table of
 * the integrations adds the column RI from it (integrazioni-manuali.js, event `mzlab-alkanes`). It is held by the file object, so a file loaded again starts without. `ALK.msg`: what the engine found, or why not. */
const ALK = { msg: "", busy: false };
const W = /** @type {any} */ (window);
const alkanes = () => { const a = W.MZLAB_ALKANES; return a && !a.f.gone && E.files.includes(a.f) ? a : null; };
const setAlkanes = (/** @type {any} */ a, /** @type {string} */ msg) => { W.MZLAB_ALKANES = a; ALK.msg = msg; document.dispatchEvent(new CustomEvent("mzlab-alkanes")); };
/** The fields an EI search adds to the message of the worker. */
export const eiFields = () => ({ ei: true, ri: read(RI.ri), riWindow: read(RI.win), alkanes: alkanes()?.doc });
/** The choice of the alkane run, what was found in it and, after a search (`res`), the index of the spectrum. */
function alkaneRow(/** @type {any} */ res) {
  const a = alkanes(), files = E.files.filter((/** @type {any} */ f) => f && !f.gone && !f._pre);
  if (W.MZLAB_ALKANES && !a) setAlkanes(null, "");
  const at = a && res && res.query_ri !== undefined ? (res.query_ri === null ? t("bn.idn.ei.alkOut") : t("bn.idn.ei.alkRi", { ri: res.query_ri.toFixed(1) })) : "";
  const opts = files.map((/** @type {any} */ f) => h`<option value="${f.k}"${raw(a && a.f === f ? " selected" : "")}>${f.label || fileBase(f.file)}</option>`).join("");
  return h`<div class="idn-row sm" id="idn-alk-row"><label for="idn-alk" class="muted" title="${t("bn.idn.ei.alkTip")}">${t("bn.idn.ei.alk")}</label><select id="idn-alk" title="${t("bn.idn.ei.alkTip")}" aria-busy="${String(ALK.busy)}"><option value="">${t("bn.idn.ei.alkNone")}</option>${raw(opts)}</select><span class="muted" id="idn-alk-msg" role="status">${[ALK.msg, at].filter(Boolean).join(" ")}</span></div>`;
}
/** Reads the series of file `k` ("" = none), then calls `changed` (the tab draws or searches again); `msg` is the status line, told meanwhile. */
async function pickAlkanes(/** @type {string} */ k, /** @type {Element | null} */ msg, /** @type {() => void} */ changed) {
  const f = k === "" ? null : E.files[Number(k)];
  if (!f) { setAlkanes(null, ""); changed(); return; }
  ALK.busy = true; ALK.msg = t("bn.idn.ei.alkReading"); if (msg) msg.textContent = ALK.msg;
  try {
    const doc = await J(`api/riladder?k=${f.k}`), m = doc.members;
    ALK.busy = false; setAlkanes({ f, doc }, t("bn.idn.ei.alkFound", { n: m.length, a: "C" + m[0].carbons, b: "C" + m[m.length - 1].carbons }));
  } catch (e) { ALK.busy = false; setAlkanes(null, e instanceof Error ? e.message : String(e)); }
  changed();
}
export function riRow(/** @type {any} */ res) {
  const box = (/** @type {string} */ id, /** @type {string} */ k, /** @type {string} */ tip, /** @type {string} */ v) => h`<label for="${id}" class="muted" title="${t(tip)}">${t(k)}</label><input type="text" inputmode="decimal" id="${id}" class="idn-ri" size="6" maxlength="10" value="${v}" title="${t(tip)}" autocomplete="off" aria-invalid="${String(!!v.trim() && read(v) === null)}">`;
  return h`<div class="idn-row sm" id="idn-ri-row">${raw(box("idn-ri", "bn.idn.ei.ri", "bn.idn.ei.riTip", RI.ri))}${raw(box("idn-riw", "bn.idn.ei.riWin", "bn.idn.ei.riWinTip", RI.win))}</div>${raw(alkaneRow(res))}`;
}
export function wireRi(/** @type {HTMLElement} */ b, /** @type {() => void} */ changed) {
  const s = /** @type {HTMLSelectElement | null} */ (b.querySelector("#idn-alk"));
  if (s) s.onchange = () => { pickAlkanes(s.value, b.querySelector("#idn-alk-msg"), changed); };
  for (const [id, k] of /** @type {["idn-ri" | "idn-riw", "ri" | "win"][]} */ ([["idn-ri", "ri"], ["idn-riw", "win"]])) {
    const i = /** @type {HTMLInputElement | null} */ (b.querySelector("#" + id));
    if (i) i.onchange = () => { RI[k] = i.value; changed(); };
  }
}

/** The retention index of a hit in its second line: the library's, the difference to the one typed and the score without it (`ri` of libmatch/1). */
export const riOf = (/** @type {any} */ r) => {
  const e = r.ri; if (!e) return "";
  if (e.library == null) return read(RI.ri) == null ? "" : t("bn.idn.ei.riNone", { s: e.spectrum_score.toFixed(2) });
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
