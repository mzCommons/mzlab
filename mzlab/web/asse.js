// @ts-strict
// @ts-check
// Axis lock for the gestures of the maps (2D panel and 3D viewer). While a gesture runs, Shift held (or the latch X / Y) constrains it to ONE direction:
// "x" = only RT changes, "y" = only m/z changes. Held: the axis is chosen by the dominant direction of the first pixels (THR) and stays until release.
// Shift already STARTS a pan (Shift + drag): a pan is locked with Ctrl/Cmd + Shift instead. Latched: X (RT only) / Y (m/z only), also with Shift, toggle it,
// the same key again or Esc frees it; it also filters the arrows. Classic script, loaded before eventi.js.
const ASSE = (() => {
  const THR = 4;                                                   // px of movement before the held lock picks its axis
  /** @type {"x" | "y" | null} */ let fix = null;
  /** @param {string} k @param {any} [v] */ const T = (k, v) => I18N.t(k, v);
  /** @param {{ ctrlKey?: boolean, metaKey?: boolean, shiftKey?: boolean } | null | undefined} e @param {boolean} [pan] a pan (Shift + drag) needs Ctrl/Cmd on top */
  const held = (e, pan) => !!(e && (pan ? e.ctrlKey || e.metaKey : e.shiftKey));
  /** @param {string} m */
  const say = m => { if (window.BARRA) BARRA.announce(m); };
  /** The state of one gesture: the axis chosen so far. @param {boolean} [pan] */
  const gest = pan => ({ pan: !!pan, ax: /** @type {"x" | "y" | null} */ (null) });
  /** Constrains a movement (dx, dy in px since the start of the gesture or since the last step): returns what the gesture may use.
   *  @param {{ pan: boolean, ax: "x" | "y" | null }} g @param {{ ctrlKey?: boolean, metaKey?: boolean, shiftKey?: boolean }} e @param {number} dx @param {number} dy @param {number} [tx] @param {number} [ty] total movement since the start (the held lock decides on it) */
  function clip(g, e, dx, dy, tx = dx, ty = dy) {
    if (fix) g.ax = fix;
    else if (!held(e, g.pan)) { g.ax = null; return { dx, dy, ax: null }; }
    else if (!g.ax && Math.max(Math.abs(tx), Math.abs(ty)) >= THR) g.ax = Math.abs(tx) >= Math.abs(ty) ? "x" : "y";
    // held, axis not chosen yet: the gesture waits
    return g.ax === "x" ? { dx, dy: 0, ax: "x" } : g.ax === "y" ? { dx: 0, dy, ax: "y" } : { dx: 0, dy: 0, ax: null };
  }
  /** Short text for the readout of the panel: the axis that is locked now ("" if none). @param {{ ax: "x" | "y" | null } | null} [g] */
  const tag = g => { const a = fix || (g && g.ax); return a ? " · " + T(a === "x" ? "asse.x" : "asse.y") : ""; };
  /** @param {"x" | "y" | null} m */
  function set(m) { fix = m; say(T(m === "x" ? "asse.on.x" : m === "y" ? "asse.on.y" : "asse.off")); document.dispatchEvent(new CustomEvent("asse")); }
  /** The latch keys of the maps; true = the key was ours. @param {KeyboardEvent} e */
  function key(e) {
    if (e.ctrlKey || e.metaKey || e.altKey) return false;                  // Shift + X / Y also latch
    const k = e.key;
    if (k === "x" || k === "X") { set(fix === "x" ? null : "x"); return true; }
    if (k === "y" || k === "Y") { set(fix === "y" ? null : "y"); return true; }
    if (k === "Escape" && fix) { set(null); return true; }
    return false;
  }
  // Wheel / pinch zoom step shared by every chart. A trackpad pinch (ctrlKey) sends many small deltas (~1-10 px), a mouse notch one big delta (~100, or a line / page
  // delta in Firefox): the sensitivity is per small delta, while the per-event clamp (in log units) is what a notch always hit, so notches feel as before and a flick stays bounded.
  const WHEEL_K = 0.0054;                                          // log-zoom per px of delta (was 0.004: +35% for trackpads)
  const WHEEL_MAX = 0.24;                                          // largest log-zoom of ONE event (= the old 60 px · 0.004), so a notch is unchanged
  /** factor (< 1 closer) for one wheel event @param {{ deltaY: number, deltaMode?: number }} e @param {number} [k] @param {number} [dy] delta to use instead of e.deltaY */
  const wheelFactor = (e, k = WHEEL_K, dy = e.deltaY) => Math.exp(Math.max(-WHEEL_MAX, Math.min(WHEEL_MAX, dy * (e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? 100 : 1) * k)));
  /** A double click (or double tap) on the numbers of an axis puts back that axis only (one undo step) and never starts the main action of the graph. True = it was on an axis.
   *  @param {any} p the panel @param {{ clientX: number, clientY: number }} e a mouse event or a touch @param {boolean} canY the y axis zooms in this view (not stacked, log or cascade) */
  function axisReset(p, e, canY) {
    const a = p._a, r = p.cv.getBoundingClientRect(); if (!a) return false;
    const px = e.clientX - r.left, py = e.clientY - r.top, y = px < M.l && py >= M.t && py <= a.H - M.b && (a.map || canY), x = px >= M.l && px <= a.W - M.r && py > a.H - M.b;
    const k = y ? "zoomY" : x ? "zoom" : null; if (!k) return false;
    if (p[k]) { pushZh(p); p[k] = null; if (y && p.type === "spec") p.lock = null; draw(p); uiSave(); }
    return true;
  }
  return { axisReset, gest, clip, tag, key, set, get fix() { return fix; }, held, THR, wheelFactor, WHEEL_K, WHEEL_MAX };
})();
