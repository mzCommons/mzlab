// @ts-check
// Zoom of the mirror plot in the «What is it?» window: drag a band to pick an m/z range, Ctrl (or Cmd) with the wheel around the pointer,
// double click or «Reset zoom» for the whole spectrum, and the same from the keyboard (+ - 0, Shift with the arrows to pan).
// The gestures are those of the chromatogram (grafici.js); here the x axis is m/z and there is no y zoom, because the two halves are normalized.
// The module owns `cv._zoomMz` ([lo, hi] or null) and asks for a redraw; it never changes a search, a score or a level.

/** The narrowest range kept, in m/z: below it the labels of two peaks cannot be told apart. */
export const MIN_SPAN = 0.05;

/** A range inside the full one, in order, at least MIN_SPAN wide; null when it covers everything.
 * @param {number} lo @param {number} hi @param {number[]} full @returns {[number, number] | null} */
export function clampRange(lo, hi, full) {
  const [f0, f1] = full;
  if (!(f1 > f0)) return null;
  let a = Math.min(lo, hi), b = Math.max(lo, hi);
  if (b - a >= (f1 - f0) * 0.999) return null;
  if (b - a < MIN_SPAN) { const c = (a + b) / 2; a = c - MIN_SPAN / 2; b = c + MIN_SPAN / 2; }
  if (a < f0) { b += f0 - a; a = f0; }
  if (b > f1) { a -= b - f1; b = f1; }
  return [Math.max(f0, a), Math.min(f1, b)];
}

/** Zoom by `factor` (under 1 closes in) keeping `at` where it is.
 * @param {number[] | null} cur @param {number[]} full @param {number} factor @param {number} at m/z under the pointer */
export function scaleRange(cur, full, factor, at) {
  const [lo, hi] = cur || full, span = (hi - lo) * factor, f = (at - lo) / (hi - lo || 1);
  return clampRange(at - span * f, at + span * (1 - f), full);
}

/** Move the range by `part` of its width (negative goes left).
 * @param {number[] | null} cur @param {number[]} full @param {number} part */
export function panRange(cur, full, part) {
  if (!cur) return null;
  const d = (cur[1] - cur[0]) * part;
  return clampRange(cur[0] + d, cur[1] + d, full);
}

/** Wires the gestures to the canvas.
 * @param {HTMLCanvasElement} cv
 * @param {() => void} redraw draws the mirror again with the new `cv._zoomMz`
 * @param {(zoomed: boolean) => void} [onChange] told after every change, for the state of the button
 * @returns {{ reset: () => void, zoomed: () => boolean }} */
export function wireZoom(cv, redraw, onChange) {
  const any = /** @type {any} */ (cv);
  const geo = () => any._mg;
  const full = () => { const g = geo(); return g && g.full ? g.full : null; };
  const mzAt = (/** @type {number} */ clientX) => {
    const g = geo(), b = cv.getBoundingClientRect(); if (!g) return null;
    const [lo, hi] = any._zoomMz || g.full, x = (clientX - b.left) * (g.W / b.width);
    return lo + (x - g.ml) / (g.W - g.ml - g.mr) * (hi - lo);
  };
  const band = document.createElement("div");
  band.className = "lw-band"; band.hidden = true;
  (cv.parentElement || cv).insertBefore(band, cv.nextSibling);
  /** @param {[number, number] | null} r */
  const apply = r => { any._zoomMz = r; redraw(); if (onChange) onChange(!!r); };
  const reset = () => { if (any._zoomMz) apply(null); };

  let from = /** @type {{ x: number, mz: number } | null} */ (null);
  cv.addEventListener("pointerdown", e => {
    if (e.button !== 0 || e.ctrlKey || e.metaKey || !full()) return;
    const mz = mzAt(e.clientX); if (mz == null) return;
    from = { x: e.clientX, mz }; band.hidden = true;
  });
  cv.addEventListener("pointermove", e => {
    if (!from) return;
    const b = cv.getBoundingClientRect(), x0 = from.x - b.left, x1 = e.clientX - b.left;
    if (Math.abs(x1 - x0) < 6) return;
    cv.setPointerCapture(e.pointerId);
    band.hidden = false;
    band.style.height = cv.offsetHeight + "px";
    band.style.left = Math.min(x0, x1) + "px";
    band.style.width = Math.abs(x1 - x0) + "px";
  });
  const end = (/** @type {PointerEvent} */ e) => {
    const f = from, moved = !band.hidden;
    from = null; band.hidden = true;
    if (!f || !moved) return;
    const mz = mzAt(e.clientX), range = full();
    if (mz != null && range) apply(clampRange(f.mz, mz, range));
  };
  cv.addEventListener("pointerup", end);
  cv.addEventListener("pointercancel", () => { from = null; band.hidden = true; });
  // the page scrolls as usual without the modifier, as in the chromatogram
  cv.addEventListener("wheel", e => {
    if (!(e.ctrlKey || e.metaKey)) return;
    const range = full(), mz = mzAt(e.clientX); if (!range || mz == null) return;
    e.preventDefault();
    apply(scaleRange(any._zoomMz, range, e.deltaY > 0 ? 1.4 : 1 / 1.4, mz));
  }, { passive: false });
  cv.addEventListener("dblclick", () => reset());
  cv.addEventListener("keydown", e => {
    const range = full(); if (!range || e.ctrlKey || e.metaKey || e.altKey) return;
    const cur = any._zoomMz, mid = cur ? (cur[0] + cur[1]) / 2 : (range[0] + range[1]) / 2;
    if (e.key === "+" || e.key === "=") apply(scaleRange(cur, range, 1 / 1.6, mid));
    else if (e.key === "-" || e.key === "_") apply(scaleRange(cur, range, 1.6, mid));
    else if (e.key === "0") { if (!cur) return; apply(null); }
    else if (e.shiftKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) { if (!cur) return; apply(panRange(cur, range, e.key === "ArrowRight" ? 0.25 : -0.25)); }
    else return;
    e.preventDefault(); e.stopPropagation();
  });
  return { reset, zoomed: () => !!any._zoomMz };
}
