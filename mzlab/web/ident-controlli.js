// @ts-strict
// «Libraries» tab: two checks on the precursor of the spectrum, both the engine's (api/rawchecks = `mzlab-cli raw ms2 checks`): the purity of its isolation window
// (a chip next to the spectrum line, amber and worded «chimeric» under 80 %) and, at high resolution, the isotope fit of the formula of each candidate (a small badge).
// Nothing is hidden or scored here: a file without the numbers shows nothing. Imported by ident-pannello.js.

/** The adducts and molecular ions the engine knows (`composition::adduct_atoms`): a candidate with another form gets no badge. */
const ADDUCTS = new Set(["[M+H]+", "[M+NH4]+", "[M+Na]+", "[M+K]+", "[M-H]-", "[M+Cl]-", "[M+HCOO]-", "[M+CH3COO]-", "[M+H-H2O]+", "M+.", "M-.", "[M]+", "[M]-"]);
/** Half of the RT window around the spectrum (min): the MS2 scans of the precursor read for the checks. */
const HALF_RT = 0.1;
/** @typedef {{ purity: number | null, n_purity: number, n_chimeric: number, n_ms2: number, window_assumed?: boolean, isotope_status: string, isotope: { formula: string, score: number | null, n_missing: number | null }[] }} Checks */
/** @type {Map<string, Promise<Checks | null>>} */
const memo = new Map();
/** Each file object of the session gets a number: a replaced session reuses the slot `k`, not the object, so its answers are not reused. */
/** @type {WeakMap<object, number>} */
const ids = new WeakMap();
let nextId = 0;
export const idOf = (/** @type {object} */ f) => { let n = ids.get(f); if (!n) ids.set(f, n = ++nextId); return n; };

/** The engine's row for this spectrum (memoised per question); `null` when the file or the question has no answer. */
export function ask(/** @type {any} */ q, /** @type {boolean} */ hr, /** @type {string[]} */ formulas = []) {
  if (!q || !q.f || !(q.prec > 0) || q.rt == null) return Promise.resolve(null);
  const rt = `${Math.max(0, q.rt - HALF_RT).toFixed(3)},${(q.rt + HALF_RT).toFixed(3)}`;
  const url = `api/rawchecks?k=${q.f.k}&precursor=${q.prec}&rt=${rt}${hr ? "&ppm=5" : ""}${formulas.length ? "&formula=" + encodeURIComponent(formulas.join(",")) : ""}`;
  const mk = `${idOf(q.f)}|${url}`;
  if (!memo.has(mk)) {
    // a failed request is not kept: the next call asks again
    const p = fetch(url).then(r => r.json()).then(j => (j && !j.error && Array.isArray(j.rows) && j.rows[0] ? /** @type {Checks} */ (j.rows[0]) : null)).catch(() => null);
    memo.set(mk, p);
    p.then(c => { if (!c && memo.get(mk) === p) memo.delete(mk); });
    if (memo.size > 200) memo.delete(String(memo.keys().next().value));
  }
  return /** @type {Promise<Checks | null>} */ (memo.get(mk));
}

/** The item of `formula=` of a candidate: its neutral formula with the adduct; `null` without a usable one. */
export const itemOf = (/** @type {any} */ r) => (r && r.formula && ADDUCTS.has(String(r.type)) && /^[A-Za-z0-9()]+$/.test(String(r.formula)) ? `${r.formula}@${r.type}` : null);

/** The purity chip: «Purity 94 %», amber and «chimeric» under 80 %; empty without a purity. A window the file does not give is said in the tooltip. */
export function purityHtml(/** @type {Checks | null} */ c, /** @type {string} */ id = "idn-pur") {
  if (!c || c.purity == null || !(c.n_purity > 0)) return "";
  const low = c.purity < 0.8, txt = I18N.t("bn.idn.purity", { p: Math.round(c.purity * 100) }) + (low ? " · " + I18N.t("bn.idn.chim") : "");
  const tip = I18N.t("bn.idn.purityTip", { n: c.n_purity }) + (c.window_assumed ? " " + I18N.t("lw.iso.assumed") : "");
  return h`<span class="chip${low ? " warn" : ""}" id="${id}" title="${tip}">${txt}</span>`;
}

/** The isotope badge of a candidate from the engine's rows (`isotope[i]` is the i-th item asked); empty when the fit was not made. */
export function isoHtml(/** @type {Checks | null} */ c, /** @type {string | null} */ item, /** @type {string[]} */ items) {
  if (!c || !item || c.isotope_status !== "ok") return "";
  const f = c.isotope[items.indexOf(item)];
  if (!f || f.score == null) return "";
  return h` <span class="chip iso" title="${I18N.t("bn.idn.isoTip", { f: item.replace("@", " "), n: f.n_missing ?? 0 })}">${I18N.t("bn.idn.iso", { s: f.score.toFixed(2) })}</span>`;
}
