// Desktop app on Windows: the header drawn by the page answers like a system title bar. The app keeps a window without pixels on the maximise button (Snap Layouts,
// src/caption_win.rs): this file tells it where the button is and plays back what the mouse does there. Right click on free space of the header or Alt+Space
// opens the window menu of the system; the bar dims while the window is not active. Loaded by desktop-shim.js (copied by prepare.py); checks: tests/e2e_shim_titlebar.py.
import { freeSpace } from "./header-drag.js";

/** @param {any} T window.__TAURI__ @param {HTMLElement} ctl the group of the window buttons */
export function mount(T, ctl) {
  const root = document.documentElement, mx = /** @type {HTMLElement} */ (ctl.querySelector("#win-max"));
  const ask = (/** @type {string} */ name, /** @type {object} */ args) => T.core.invoke(name, args).catch(() => { /* an app older than this page */ });

  // the button in physical pixels (devicePixelRatio holds the display scale and the zoom); none while something covers it or it is not shown
  const top = () => { const r = mx.getBoundingClientRect(); return r.width ? document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2) : null; };
  let last = "", due = 0;
  const place = () => {
    due = 0;
    const t = top(), r = mx.getBoundingClientRect(), k = devicePixelRatio;
    const spot = t && mx.contains(t) ? { x: Math.round(r.left * k), y: Math.round(r.top * k), w: Math.round(r.width * k), h: Math.round(r.height * k) } : null;
    const now = JSON.stringify(spot);
    if (now !== last) { last = now; ask("caption_place", { spot }); }
  };
  const soon = () => { if (!due) due = requestAnimationFrame(place); };
  addEventListener("resize", soon);
  const size = new ResizeObserver(soon);
  size.observe(ctl); size.observe(/** @type {Element} */ (ctl.closest("header")));
  new MutationObserver(soon).observe(root, { attributes: true, attributeFilter: ["class", "style"] });
  new MutationObserver(soon).observe(document.body, { childList: true });                 // a notice above the header moves it down
  for (const n of ["toggle", "close"]) document.addEventListener(n, soon, true);          // a dialog or a menu over the bar takes the mouse itself
  place();

  const does = {
    over: () => mx.classList.add("hot"),
    down: () => mx.classList.add("hot", "press"),
    out: () => mx.classList.remove("hot", "press"),
    // whatever is on the button at that moment gets the click, as without the window above it
    click: () => { mx.classList.remove("press"); const t = /** @type {HTMLElement | null} */ (top()); (t && !mx.contains(t) && t.click ? t : mx).click(); soon(); },
    active: () => root.classList.remove("desk-idle"),
    idle: () => root.classList.add("desk-idle"),
  };
  T.event.listen("caption", (/** @type {{ payload: keyof typeof does }} */ e) => { const f = does[e.payload]; if (f) f(); });

  document.addEventListener("contextmenu", e => {
    if (e.defaultPrevented || !freeSpace(e.target) || root.classList.contains("desk-fs")) return;
    e.preventDefault();
    ask("caption_menu", { pointer: true });
  });
  addEventListener("keydown", e => {
    if (e.code !== "Space" || !e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return;
    e.preventDefault(); e.stopPropagation();
    if (!e.repeat) ask("caption_menu", { pointer: false });
  }, true);
}
