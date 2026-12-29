// @ts-strict
// «Libraries» tab: two checks on the precursor of the spectrum, both the engine's (api/rawchecks = `mzlab-cli raw ms2 checks`): the purity of its isolation window
// (a chip next to the spectrum line, amber and worded «chimeric» under 80 %) and, at high resolution, the isotope fit of the formula of each candidate (a small badge).
// Nothing is hidden or scored here: a file without the numbers shows nothing. Imported by ident-pannello.js.

/** The adducts and molecular ions the engine knows (`composition::adduct_atoms`): a candidate with another form gets no badge. */
const ADDUCTS = new Set(["[M+H]+", "[M+NH4]+", "[M+Na]+", "[M+K]+", "[M-H]-", "[M+Cl]-", "[M+HCOO]-", "[M+CH3COO]-", "[M+H-H2O]+", "M+.", "M-.", "[M]+", "[M]-"]);
/** Half of the RT window around the spectrum (min): the MS2 scans of the precursor read for the checks. */
const HALF_RT = 0.1;
/** What the scan asked for isolated (0 is M, 1 is M+1) and the scan of the same peak that isolated M. @typedef {{ isotope: number, monoisotopic: boolean, better: { scan: number, rt: number } | null }} Isolated */
/** @typedef {{ purity: number | null, n_purity: number, n_chimeric: number, n_ms2: number, window_assumed?: boolean, isolated?: Isolated | null, isotope_status: string, isotope: { formula: string, score: number | null, n_missing: number | null }[] }} Checks */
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
  const one = q.isolation?.source === "file" ? `&at=${q.rt.toFixed(4)}` : "";      // one scan with its own window, not an average
  const url = `api/rawchecks?k=${q.f.k}&precursor=${q.prec}&rt=${rt}${one}${hr ? "&ppm=5" : ""}${formulas.length ? "&formula=" + encodeURIComponent(formulas.join(",")) : ""}`;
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

/** The purity chip: «Precursor share 94 %», amber and «possible co-isolation» under 80 %; empty without a purity. A window the file does not give is said in the tooltip.
 * A window on an isotope peak is said first, with a button to the scan of the same peak that isolated M (`openBetter`). */
export function purityHtml(/** @type {Checks | null} */ c, /** @type {string} */ id = "idn-pur") {
  const iso = c?.isolated?.isotope ? c.isolated : null, known = !!c && c.purity != null && c.n_purity > 0;
  if (!c || (!known && !iso)) return "";
  const p = Math.round((c.purity ?? 0) * 100), low = known && Number(c.purity) < 0.8, co = low ? I18N.t("bn.idn.chim") : "";
  const txt = [iso ? I18N.t("lw.iso.on", { n: iso.isotope }) : I18N.t("bn.idn.purity", { p }), co].filter(Boolean).join(iso ? ", " : " · ");
  const tip = [iso ? I18N.t(iso.monoisotopic ? "lw.iso.onTip" : "lw.iso.onlyTip", { n: iso.isotope }) : "", iso && known ? I18N.t("bn.idn.purity", { p }) + "." : "",
    known ? I18N.t("bn.idn.purityTip", { n: c.n_purity }) : "", c.window_assumed ? I18N.t("lw.iso.assumed") : ""].filter(Boolean).join(" ");
  const b = iso?.better;
  return h`<span class="chip${low || iso ? " warn" : ""}" id="${id}" title="${tip}">${txt}</span>${raw(b ? h` <button type="button" class="sm" data-better="${b.scan}" title="${I18N.t("lw.iso.betterTip")}">${I18N.t("lw.iso.better", { rt: b.rt.toFixed(2) })}</button>` : "")}`;
}

/** The scan that the button of the chip names, as a query like `q`; `null` when the file cannot be read any more. */
export async function betterQuery(/** @type {any} */ q, /** @type {number} */ sid) {
  const W = /** @type {any} */ (window), D = W.DDA?.ready(q.f.k), i = D?.idx.get(sid);
  if (i == null) return null;
  const s = await (await fetch(`api/scan?k=${q.f.k}&sid=${sid}${W.HR ? W.HR.q() : ""}`)).json(), rt = D.rt[i], prec = (D.ion || D.prec)?.[i] ?? q.prec;
  const y = s.y0 || s.y, peaks = s.mz.map((/** @type {number} */ m, /** @type {number} */ j) => [m, y[j]]).filter((/** @type {number[]} */ x) => x[1] > 0);
  return { ...q, peaks, prec, sid, no: D.no?.[i], rt, charge: D.z?.[i], isolation: W.LIB.isolationQuery(q.f, D.lo?.[i], D.hi?.[i], prec), title: `${q.f.label || ""} · RT ${rt.toFixed(2)} min` };
}

/** The isotope badge of a candidate from the engine's rows (`isotope[i]` is the i-th item asked); empty when the fit was not made. */
export function isoHtml(/** @type {Checks | null} */ c, /** @type {string | null} */ item, /** @type {string[]} */ items) {
  if (!c || !item || c.isotope_status !== "ok") return "";
  const f = c.isotope[items.indexOf(item)];
  if (!f || f.score == null) return "";
  return h` <span class="chip iso" title="${I18N.t("bn.idn.isoTip", { f: item.replace("@", " "), n: f.n_missing ?? 0 })}">${I18N.t("bn.idn.iso", { s: f.score.toFixed(2) })}</span>`;
}
