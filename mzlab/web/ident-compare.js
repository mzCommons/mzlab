// @ts-check
// Close candidates side by side in the Libraries tab (LIB-ISOMER-COMPARE): the user ticks 2 or 3 compounds, the engine (`compare` of libmatch/1) names the
// peaks that tell them apart, and the tab marks them on the mirror of the chosen one and lists them in a table. Shapes, not colours alone: a triangle over a
// query peak only this candidate matches, a dashed box on a strong library peak the spectrum does not have. Information only: no score or order changes.

/** The compounds ticked (first InChIKey block); at most three. */
const CMP = /** @type {Set<string>} */ (new Set());
export const cmpKeys = () => (CMP.size >= 2 ? [...CMP] : undefined);
export const clearCmp = () => CMP.clear();
/** A group can be compared when it has an InChIKey (its key is then the block, not a name). */
export const cmpable = (/** @type {string} */ key) => !key.startsWith("n:");
export const cmpChecked = (/** @type {string} */ key) => CMP.has(key);
/** Whether a box is disabled: three are ticked and this is not one of them. */
export const cmpFull = (/** @type {string} */ key) => CMP.size >= 3 && !CMP.has(key);

/** Wires the boxes of the table; `redo()` searches again with the keys of `cmpKeys()`. */
export function wireCompare(/** @type {HTMLElement} */ b, /** @type {() => void} */ redo) {
  b.querySelectorAll("input[data-cmp]").forEach(e => { const i = /** @type {HTMLInputElement} */ (e); i.onclick = ev => ev.stopPropagation(); i.onchange = () => {
    const k = String(i.dataset.cmp); const was = !!cmpKeys(); if (i.checked) CMP.add(k); else CMP.delete(k);
    if (cmpKeys() || was) redo(); else b.querySelectorAll("input[data-cmp]").forEach(o => { const x = /** @type {HTMLInputElement} */ (o); x.disabled = cmpFull(String(x.dataset.cmp)); });
  }; });
}

/** The answer of the engine for the compound `key`, or null. */
const sideOf = (/** @type {any} */ cmp, /** @type {string} */ key) => (cmp && cmp.candidates ? cmp.candidates.find((/** @type {any} */ s) => s.inchikey14 === key) : null) || null;

/** Marks on the mirror `cv` (after `LIB.mirror`, which leaves its geometry in `cv._mg`) for the chosen compound `key`. */
export function paintCompare(/** @type {HTMLCanvasElement} */ cv, /** @type {any} */ cmp, /** @type {string} */ key) {
  const m = /** @type {any} */ (cv)._mg, g = cv.getContext("2d"), s = sideOf(cmp, key);
  if (!m || !g || !s) return;
  g.save(); g.fillStyle = g.strokeStyle = getComputedStyle(cv).getPropertyValue("--ink");
  s.only.forEach((/** @type {number} */ x) => { const k = m.q.mz.findIndex((/** @type {number} */ v) => v === x); if (k < 0) return; const px = m.X(x), py = m.mid - m.q.it[k] * m.half - 16;
    g.beginPath(); g.moveTo(px, py + 8); g.lineTo(px - 5, py); g.lineTo(px + 5, py); g.closePath(); g.fill(); });
  g.setLineDash([3, 3]); g.lineWidth = 1.5;
  s.absent_mz.forEach((/** @type {number} */ x, /** @type {number} */ i) => { const px = m.X(x), h = s.absent_it[i] * m.half; g.strokeRect(px - 4, m.mid + 1, 8, Math.max(4, h)); });
  g.restore();
}

/** The data table under the mirror: for each compared compound the m/z it alone matches and its strong peaks the spectrum lacks. `nameOf(key)` gives its name. */
export function compareTable(/** @type {HTMLElement | null} */ box, /** @type {any} */ cmp, /** @type {(key: string) => string} */ nameOf, /** @type {number} */ dec) {
  if (!box) return;
  box.textContent = "";
  if (!cmp || !cmp.candidates || cmp.candidates.length < 2) return;
  const f = (/** @type {number[]} */ a) => (a.length ? a.map(v => v.toFixed(dec)).join(" · ") : I18N.t("bn.idn.cmpNone"));
  const t = document.createElement("table"), cap = document.createElement("caption"), hd = t.createTHead().insertRow();
  cap.textContent = I18N.t("bn.idn.cmpHead"); cap.title = I18N.t("bn.idn.cmpTip"); t.appendChild(cap);
  [I18N.t("lib.col.name"), I18N.t("bn.idn.cmpOnly"), I18N.t("bn.idn.cmpAbsent")].forEach(x => { const th = document.createElement("th"); th.scope = "col"; th.textContent = x; hd.appendChild(th); });
  const body = t.createTBody();
  cmp.candidates.forEach((/** @type {any} */ s) => { const r = body.insertRow(), th = document.createElement("th"); th.scope = "row"; th.textContent = nameOf(s.inchikey14) || s.inchikey14; r.appendChild(th); r.insertCell().textContent = f(s.only); r.insertCell().textContent = f(s.absent_mz); });
  box.appendChild(t);
}
