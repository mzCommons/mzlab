// @ts-check
// Warning pills under the best candidate of the Libraries tab (LIB-RED-FLAGS): what argues against it, said with its number. The flags are the engine's
// (`flags` of libmatch/1, the same bytes as `spectrum match --set flags=true`); this file only reads the survey scan next to the MS2 scan and the blank of the
// session for the request, and draws the answer. Information only: nothing is hidden, blocked or reordered, and the assignment stays the user's.

import { idOf } from "./ident-controlli.js";

/** @type {Map<string, Promise<{ mz: number[], it: number[] } | null>>} */
const memo = new Map();

/** The peaks of the survey scan (level 1) nearest to `rt` in the file `f`, centroids as the engine reads them; null when the file has none. */
function survey(/** @type {any} */ f, /** @type {number} */ rt) {
  const key = `${idOf(f)}|${f.k}|${rt}`, W = /** @type {any} */ (window), get = (/** @type {string} */ u) => fetch(u).then(r => r.json()).then(j => (j && !j.error ? j : null));
  if (!memo.has(key)) {
    const p = get(`api/nearest_scan?k=${f.k}&rt=${rt}&level=1`).then(n => (n && n.sid != null ? get(`api/scan?k=${f.k}&sid=${n.sid}` + (W.HR ? W.HR.q() : "")) : null))
      .then(j => (j && Array.isArray(j.mz) && Array.isArray(j.y) ? { mz: j.mz, it: j.y } : null)).catch(() => null);
    memo.set(key, p); p.then(v => { if (!v && memo.get(key) === p) memo.delete(key); });
    if (memo.size > 40) memo.delete(String(memo.keys().next().value));
  }
  return /** @type {Promise<{ mz: number[], it: number[] } | null>} */ (memo.get(key));
}

/** The members of the request that switch the flags on: `ms1` only at high resolution (adducts and in-source ions need exact masses), `blank` from a file of type blank in the session. */
export async function flagsRequest(/** @type {any} */ q, /** @type {boolean} */ hr) {
  const out = /** @type {{ flags: boolean, ms1?: any, blank?: any }} */ ({ flags: true });
  if (!q || !q.f || q.rt == null) return out;
  const W = /** @type {any} */ (window), files = /** @type {any[]} */ (typeof E !== "undefined" ? E.files : []), blankFile = files.find((/** @type {any} */ f) => f.type === "blank" && f.k !== q.f.k);
  const [ms1, blank] = await Promise.all([hr ? survey(q.f, q.rt) : null, blankFile ? survey(blankFile, q.rt) : null]);
  if (ms1) out.ms1 = ms1;
  if (blank) out.blank = blank;
  return out;
}

const pct = (/** @type {number} */ v) => `${Math.round(v * 100)} %`;
/** One pill of the engine's item: the text is short, the number is in the tooltip. A shape word, not a colour alone. */
function pill(/** @type {any} */ i) {
  const t = (/** @type {string} */ k, /** @type {any} */ a = {}) => /** @type {any} */ (window).I18N.t(k, a);
  switch (i.kind) {
    case "lead": return { text: t("bn.idn.flag.lead"), tip: t("bn.idn.flag.leadTip", { gap: i.value.toFixed(3), next: i.label }) };
    case "in_source": return { text: t("bn.idn.flag.inSource", { loss: i.label }), tip: t("bn.idn.flag.inSourceTip", { mz: i.mz.toFixed(4), loss: i.label, rel: pct(i.value) }) };
    case "adduct": return { text: t("bn.idn.flag.adduct", { a: i.label }), tip: t("bn.idn.flag.adductTip", { mz: i.mz.toFixed(4), a: i.label, rel: pct(i.value) }) };
    default: return { text: t("bn.idn.flag.blank"), tip: i.value == null ? t("bn.idn.flag.blankTip0", { mz: i.mz.toFixed(4) }) : t("bn.idn.flag.blankTip", { mz: i.mz.toFixed(4), rel: pct(i.value) }) };
  }
}

/** The row under the table: the pills of the engine's flags for the best candidate; a line says what was checked and found nothing. Empty without `flags` in the answer. */
export function flagsHtml(/** @type {any} */ flags, /** @type {string} */ best) {
  if (!flags) return "";
  const esc = (/** @type {unknown} */ x) => String(x).replace(/[&<>"']/g, c => `&#${c.charCodeAt(0)};`);
  const t = (/** @type {string} */ k, /** @type {any} */ a = {}) => /** @type {any} */ (window).I18N.t(k, a);
  const items = /** @type {any[]} */ (flags.items || []);
  const body = items.length
    ? items.map(i => { const p = pill(i); return `<span class="chip idn-flag" data-flag="${esc(i.kind)}" title="${esc(p.tip)}">⚑ ${esc(p.text)}</span>`; }).join(" ")
    : `<span class="muted">${esc(t("bn.idn.flag.none"))}</span>`;
  const done = (flags.checked || []).map((/** @type {string} */ c) => t(`bn.idn.flag.chk.${c}`)).join(", ");
  return `<div class="sm idn-flags" id="idn-flags" role="group" aria-label="${esc(t("bn.idn.flag.aria", { name: best }))}" title="${esc(t("bn.idn.flag.checked", { list: done }))}"><span class="muted">${esc(t("bn.idn.flag.head", { name: best }))}</span> ${body}</div>`;
}
