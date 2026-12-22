// @ts-check
// Drawing cards column: it leaves by itself in a narrow window (the canvas would be squeezed) and comes back when the window widens,
// unless the person hid it (that choice is saved by draw.js) or showed it while narrow. Same threshold as the Data panel (barra.js AUTO_W).
export const SIDE_AUTO_W = 1100;
/** @param {() => boolean} isHidden @param {(hidden: boolean, auto: boolean) => void} apply */
export function sideAutoHide(isHidden, apply) {
  let byWidth = false, shown = false;           // byWidth: hidden by the width, not by the person; shown: the person showed the cards in a narrow window
  const update = () => {
    const hidden = isHidden();
    if (innerWidth < SIDE_AUTO_W) { if (!hidden && !shown) { apply(true, true); byWidth = true; } }
    else { shown = false; if (byWidth && hidden) apply(false, true); byWidth = false; }
  };
  return { start() { addEventListener("resize", update); update(); }, byPerson(/** @type {boolean} */ hidden) { byWidth = false; shown = !hidden && innerWidth < SIDE_AUTO_W; } };
}

/** The structure and the view on it, in canvas units. @param {any} k */
function look(k) {
  const r = k.editor.render, st = k.editor.struct(), v = { ...r.viewBox }, mid = v.minX + v.width / 2;
  if (!st || st.isBlank()) return { r, v, mid, centred: false, whole: false };
  const b = st.getCoordBoundingBox(), s = r.options.microModeScale, x0 = b.min.x * s, x1 = b.max.x * s;
  const inY = b.min.y * s >= v.minY && b.max.y * s <= v.minY + v.height;      // the window can lose height in the same step
  return { r, v, mid, centred: Math.abs((x0 + x1) / 2 - mid) * r.options.zoom < 2, whole: inY && x0 >= v.minX && x1 <= v.minX + v.width };
}
/** Hides or shows the cards column with the slide of the Data panel (transizioni.js): the layout and the view are final at once, then the parts of the editor slide there.
 * The drawing keeps the middle of the canvas and the zoom the person chose; it is fitted again if it was centred or if the new canvas would cut it.
 * @param {HTMLElement} view @param {boolean} hidden @param {boolean} auto @param {any} k @param {() => void} bars @param {() => void} fit */
export function sideSlide(view, hidden, auto, k, bars, fit) {
  const was = !view.classList.contains("noside"), aside = view.querySelector("aside"), T = /** @type {any} */ (window).TRANS;
  const run = () => {
    let a = null; try { a = k && !view.hidden ? look(k) : null; } catch (_) { /* the editor is starting */ }
    view.classList.toggle("noside", hidden); bars();
    if (!a) return;
    try {
      a.r.resizeViewBox();
      a.r.setViewBox((/** @type {any} */ v) => ({ ...v, minX: a.mid - v.width / 2 }));
      if (a.centred || (a.whole && !look(k).whole)) fit();
    } catch (_) { /* the editor refits by itself */ }
  };
  if (auto || view.hidden || !T || was === !hidden) { run(); return; }
  const d = k && /** @type {HTMLIFrameElement} */ (document.getElementById("kframe")).contentDocument;
  const parts = d ? [...d.querySelectorAll('[class*="App-module_top"]>*,[class*="LeftToolbar-module_root"],[class*="RightToolbar-module_root"],[class*="BottomToolbar-module_root"]')].filter(e => e.getClientRects().length) : [];
  if (d) parts.push(k.editor.render.paper.canvas);
  T.layout({ aside, was, shown: !hidden, parts }, run);
}
