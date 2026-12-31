// @ts-check
// Drawing cards column: it leaves by itself in a narrow window (the canvas would be squeezed) and comes back when the window widens,
// unless the person hid it (that choice is saved by draw.js) or showed it while narrow. Same threshold as the Data panel (barra.js AUTO_W).
export const SIDE_AUTO_W = 1100;
/** @param {() => boolean} isHidden @param {(hidden: boolean, auto: boolean) => void} apply */
export function sideAutoHide(isHidden, apply) {
  let byWidth = false, shown = false;           // byWidth: hidden by the width, not by the person; shown: the person showed the cards in a narrow window
  const update = () => {
    const hidden = isHidden();
    let next = hidden;
    if (innerWidth < SIDE_AUTO_W) { if (!hidden && !shown) { next = true; byWidth = true; } }
    else { shown = false; if (byWidth) next = false; byWidth = false; }
    apply(next, true);                         // also with the same cards: the canvas has a new size and the view follows it (a turned tablet)
  };
  return { start() { addEventListener("resize", update); update(); }, byPerson(/** @type {boolean} */ hidden) { byWidth = false; shown = !hidden && innerWidth < SIDE_AUTO_W; } };
}

/** The structure and the view on it, in canvas units. @param {any} k */
function look(k) {
  const r = k.editor.render, st = k.editor.struct(), v = { ...r.viewBox }, mid = v.minX + v.width / 2, midY = v.minY + v.height / 2;
  if (!st || st.isBlank()) return { r, v, mid, midY, centred: false, whole: false };
  const b = st.getCoordBoundingBox(), c = r.ctab.getVBoxObj(), s = r.options.microModeScale, x0 = b.min.x * s, x1 = b.max.x * s, y0 = b.min.y * s, y1 = b.max.y * s;
  const off = (/** @type {number} */ p, /** @type {number} */ q, /** @type {number} */ m) => Math.abs((p + q) / 2 * s - m) * r.options.zoom;      // with the labels of the atoms, as the editor centres
  return { r, v, mid, midY, centred: off(c.p0.x, c.p1.x, mid) < 2 && off(c.p0.y, c.p1.y, midY) < 2, whole: x0 >= v.minX && x1 <= v.minX + v.width && y0 >= v.minY && y1 <= v.minY + v.height };
}
/** The bar of the editor can lose or gain a row two frames after a new width: the middle of the view stays, unless the view moved meanwhile. @param {any} r @param {number} n frames */
function settle(r, n = 4) {
  const a = r.viewBox;
  FRAME.next(() => {
    const b = r.viewBox;
    if (b.minX !== a.minX || b.minY !== a.minY) return;
    if (b.width !== a.width || b.height !== a.height) r.setViewBox({ ...b, minX: a.minX + (a.width - b.width) / 2, minY: a.minY + (a.height - b.height) / 2 });
    if (n > 1) settle(r, n - 1);
  });
}
/** Hides or shows the cards column with the slide of the Data panel (transizioni.js): the layout and the view are final at once, then the parts of the editor slide there.
 * The drawing keeps the middle of the canvas and the zoom the person chose; it is fitted again if it was centred and made smaller (the new canvas can have room for more), or if the new canvas would cut it.
 * @param {HTMLElement} view @param {boolean} hidden @param {boolean} auto @param {any} k @param {() => void} bars @param {() => void} fit */
export function sideSlide(view, hidden, auto, k, bars, fit) {
  const was = !view.classList.contains("noside"), aside = view.querySelector("aside"), T = /** @type {any} */ (window).TRANS;
  const run = () => {
    let a = null; try { a = k && !view.hidden ? look(k) : null; } catch (_) { /* the editor is starting */ }
    view.classList.toggle("noside", hidden); bars();
    if (!a) return;
    try {
      a.r.resizeViewBox();
      a.r.setViewBox((/** @type {any} */ v) => ({ ...v, minX: a.mid - v.width / 2, minY: a.midY - v.height / 2 }));
      if ((a.centred && a.r.options.zoom < 1) || (a.whole && !look(k).whole)) fit();
      settle(a.r);
    } catch (_) { /* the editor refits by itself */ }
  };
  if (auto || view.hidden || !T || was === !hidden) { run(); return; }
  // Below the side-by-side breakpoint the editor takes swipes itself. Reveal the stacked cards without moving focus.
  if (innerWidth < 720) {
    run();
    if (hidden) window.scrollTo(0, 0);
    else {
      const field = aside?.querySelector("#ex-smi");
      if (field && field.getBoundingClientRect().bottom > innerHeight) field.scrollIntoView({ block: "center" });
    }
    return;
  }
  const d = k && /** @type {HTMLIFrameElement} */ (document.getElementById("kframe")).contentDocument;
  const parts = d ? [...d.querySelectorAll('[class*="App-module_top"]>*,[class*="LeftToolbar-module_root"],[class*="RightToolbar-module_root"],[class*="BottomToolbar-module_root"]')].filter(e => e.getClientRects().length) : [];
  if (d) parts.push(k.editor.render.paper.canvas);
  T.layout({ aside, was, shown: !hidden, parts }, run);
}
