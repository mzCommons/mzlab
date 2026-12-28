// Ketcher on tablets (Draw tab): its hidden clipboard textarea must neither scroll the page nor be a keyboard stop, and the top bar
// must stay reachable in a narrow window (iPad split view, a tablet held upright); at a coarse pointer its small controls grow to 24 px, a long press on a tool
// shows its name, and a skip link jumps over its ~38 Tab stops. Mounted into the Ketcher iframe document by draw.js.
const CSS =
  // the textarea sits at the bottom of the iframe: focusing it made the parent scroll to it; fixed at the corner it stays invisible and harmless
  '.cliparea,[data-cliparea]{position:fixed!important;top:0!important;left:0!important}' +
  // a top bar whose controls do not fit in one row (draw.js measures it and sets data-tp-wrap) wraps to a second one; the height change is read back by fit()
  'html[data-tp-wrap] [class*="App-module_top"],html[data-tp-wrap] [class*="App-module_top"]>*{flex-wrap:wrap!important;row-gap:2px;height:auto!important}html[data-tp-wrap] [class*="App-module_app"]{grid-template-rows:auto minmax(0,1fr)!important}';   // html: wins over the nowrap of draw.js, which is added later

// targets of 24 px (WCAG 2.5.8) and the long-press tooltip (colours copied from the page's CSS variables when it opens)
const TOUCH_CSS =
  // the grown triangle sits beside Copy, not over it: a tap on Copy must copy
  '@media (pointer:coarse){[data-testid=copy-button-dropdown-triangle]{position:static!important;min-width:24px!important;min-height:24px!important;display:inline-flex;align-items:center;justify-content:center}' +
  ':has(>[data-testid=copy-button-dropdown-triangle]){display:inline-flex!important;align-items:center;width:auto!important}' +
  '[data-testid=close-window-button]{min-width:24px;min-height:24px;display:inline-flex;align-items:center;justify-content:center}' +
  // the drag-a-file text and the image-recognition tile (never available here) say nothing a touch user can use
  '[data-testid=open-from-image-button],[data-testid=open-from-file-button] [class*="textLabelWrapper"]{display:none!important}}' +
  '#tp-tip{position:fixed;z-index:2147483647;max-width:80vw;padding:6px 10px;border-radius:6px;border:1px solid var(--line,#888);background:var(--panel,#fff);color:var(--ink,#222);font:14px/1.3 system-ui,sans-serif;pointer-events:none;opacity:0;visibility:hidden;transition:opacity .15s,visibility .15s}' +
  '#tp-tip[data-on]{opacity:1;visibility:visible}@media (prefers-reduced-motion:reduce){#tp-tip{transition:none}}' +
  // press feedback of a long press on the drawing: a ring that closes in on the finger in LONG ms (a still ring with reduced motion)
  '.tp-ring{position:fixed;z-index:2147483646;width:56px;height:56px;margin:-28px 0 0 -28px;border-radius:50%;box-sizing:border-box;border:3px solid var(--accent,#1f5a7a);background:color-mix(in srgb,var(--accent,#1f5a7a) 14%,transparent);pointer-events:none;animation:tp-ring .5s ease-out forwards}' +
  '@keyframes tp-ring{from{transform:scale(1.6);opacity:.2}to{transform:scale(1);opacity:1}}@media (prefers-reduced-motion:reduce){.tp-ring{animation:none}}';
const LONG = 500, MOVE = 10;       // ms and px: a press that stays put this long names the tool instead of activating it

/** Press feedback on the drawing: a ring under a finger that stays put, gone when it moves, lifts or the long press has opened the menu (touch.js sets `__tpLong`).
 * @param {Document} d */
function pressRing(d) {
  /** @type {HTMLElement | null} */ let ring = null, t = 0, x0 = 0, y0 = 0;
  const off = () => { clearTimeout(t); if (ring) { ring.remove(); ring = null; } };
  d.addEventListener("pointerdown", e => {
    off(); const el = /** @type {Element | null} */ (e.target);
    if (e.pointerType !== "touch" || !el || !el.closest || !el.closest('[class*="StructEditor-module_canvas"]')) return;
    x0 = e.clientX; y0 = e.clientY; ring = d.createElement("div"); ring.className = "tp-ring"; ring.style.left = x0 + "px"; ring.style.top = y0 + "px"; d.body.appendChild(ring);
    t = window.setTimeout(off, 700);
  }, true);
  d.addEventListener("pointermove", e => { if (ring && Math.hypot(e.clientX - x0, e.clientY - y0) > MOVE) off(); }, true);
  for (const k of ["pointerup", "pointercancel"]) d.addEventListener(k, off, true);
}

/** Long press on a toolbar button (Ketcher's or the drop-down bar's proxy) shows its name; the tap that follows is swallowed.
 * @param {Document} d */
function longPress(d) {
  const tip = d.createElement("div"); tip.id = "tp-tip"; tip.setAttribute("role", "status"); tip.setAttribute("aria-live", "polite"); d.body.appendChild(tip);
  let timer = 0, x0 = 0, y0 = 0, fired = 0, hideT = 0;
  const hide = () => { tip.removeAttribute("data-on"); };
  const show = (/** @type {Element} */ b, /** @type {string} */ name) => {
    const cs = getComputedStyle(document.documentElement);
    for (const v of ["--panel", "--ink", "--line"]) tip.style.setProperty(v, cs.getPropertyValue(v));
    tip.textContent = name; const r = b.getBoundingClientRect(), w = d.defaultView, tw = tip.offsetWidth, th = tip.offsetHeight; if (!w) return;
    const below = r.bottom + 8 + th <= w.innerHeight;
    tip.style.left = Math.max(4, Math.min(w.innerWidth - tw - 4, r.left + r.width / 2 - tw / 2)) + "px"; tip.style.top = (below ? r.bottom + 8 : Math.max(4, r.top - 8 - th)) + "px";
    tip.setAttribute("data-on", ""); clearTimeout(hideT); hideT = window.setTimeout(hide, 2500);
  };
  d.addEventListener("touchstart", e => {
    clearTimeout(timer); fired = 0; const t = /** @type {Element | null} */ (e.target), b = e.touches.length === 1 && t && t.closest ? t.closest("button") : null;
    if (!b || !b.closest('[data-testid$="-toolbar"],#tp-bar')) return;
    const name = b.getAttribute("title") || b.getAttribute("aria-label") || ""; if (!name) return;
    x0 = e.touches[0].clientX; y0 = e.touches[0].clientY; timer = window.setTimeout(() => { fired = Date.now(); show(b, name); }, LONG);
  }, { passive: true });
  d.addEventListener("touchmove", e => { const t = e.touches[0]; if (timer && Math.hypot(t.clientX - x0, t.clientY - y0) > MOVE) { clearTimeout(timer); timer = 0; } }, { passive: true });
  d.addEventListener("touchend", e => { clearTimeout(timer); timer = 0; if (fired && e.cancelable) e.preventDefault(); }, { passive: false });     // no emulated mouse events, so no click
  d.addEventListener("touchcancel", () => { clearTimeout(timer); timer = 0; fired = 0; });
  d.addEventListener("click", e => { if (fired && Date.now() - fired < 1500) { e.preventDefault(); e.stopImmediatePropagation(); } fired = 0; }, true);       // a click that slipped through
  d.addEventListener("contextmenu", e => { if (fired && Date.now() - fired < 1500) e.preventDefault(); }, true);                                         // Android's own menu
}

// the skip link (index.html) moves focus over Ketcher's toolbars to Quick draw
// the field lives in the cards column, which a narrow window hides by itself (#4467): the skip link shows it first, as its header button would
document.addEventListener("click", e => { if (e.target instanceof Element && e.target.closest(".tp-skip")) { const f = document.getElementById("ex-smi"), v = document.getElementById("v-draw"); if (v && v.classList.contains("noside")) document.getElementById("side-toggle")?.click(); if (f) f.focus(); } });

// Charge tool (+ / −): acts only on an atom and a fingertip misses a 10 px one. touch.js asks `tpSnap(x, y)` for each tap: probe rings up to SNAP px around it with
// Ketcher's own hit test (`dist` = how close to the atom centre) and use the best point, so the tap lands and the hover highlight shows the atom; on empty space say
// what to do. Other tools keep the exact point (null).
const SNAP = 24;
/** @param {Document} d */
function snapCharge(d) {
  const w = /** @type {any} */ (d.defaultView), on = () => !!d.querySelector('[data-testid="charge-plus"][class*="selected"],[data-testid="charge-minus"][class*="selected"]');
  w.tpSnap = (/** @type {number} */ x, /** @type {number} */ y) => {
    const K = w.ketcher; if (!K || !on()) return null;
    /** @type {{x: number, y: number, dist: number} | null} */ let best = null;
    const probe = (/** @type {number} */ px, /** @type {number} */ py) => { try { const h = K.editor.findItem({ clientX: px, clientY: py }, ["atoms"]); if (h && h.map === "atoms" && (!best || h.dist < best.dist)) best = { x: px, y: py, dist: h.dist }; } catch (_) { /* no editor yet */ } };
    probe(x, y);
    for (let r = 4; r <= SNAP; r += 4) for (let k = 0; k < 24; k++) { const a = k * Math.PI / 12; probe(x + r * Math.cos(a), y + r * Math.sin(a)); }
    if (!best && window.toast) window.toast(window.I18N.t("draw.tap.atom"));
    return best;
  };
}

/** Ketcher focuses its clipboard textarea while it mounts; in a sandboxed frame Chromium reports that as a policy violation (console.error) until the user
 * has touched the frame. The guard itself (first paint, first-paint.js) skips the call before the first gesture; Ketcher focuses it again on the gesture.
 * Called here and by disegno-storage.js as soon as the frame document exists; idempotent.
 * @param {Document} d */
export function guardFocus(d) {
  const g = /** @type {any} */ (window).MZLAB_FOCUS_GUARD; if (g && d.defaultView) g(d.defaultView);
}

/** @param {Document} d  the document of the Ketcher iframe */
export function mountTablet(d) {
  if (!d.head || !d.body || d.getElementById("tp-tablet")) return;
  try { const ac = getComputedStyle(document.documentElement).getPropertyValue("--accent"); if (ac) d.documentElement.style.setProperty("--accent", ac); } catch (_) { /* the ring keeps its fallback colour */ }
  const st = d.createElement("style"); st.id = "tp-tablet"; st.textContent = CSS; d.head.appendChild(st);
  const tc = d.createElement("style"); tc.id = "tp-touch"; tc.textContent = TOUCH_CSS; d.head.appendChild(tc); longPress(d); snapCharge(d); pressRing(d);
  // not a Tab stop, and no on-screen keyboard after a tap; again whenever Ketcher re-creates the element
  const fix = () => { for (const c of d.querySelectorAll(".cliparea,[data-cliparea]")) { if (c.getAttribute("tabindex") !== "-1") c.setAttribute("tabindex", "-1"); if (c.getAttribute("inputmode") !== "none") c.setAttribute("inputmode", "none"); } };
  // the triangles have no name of their own: one opens the copy menu, the other the tidy tools that a narrow bar folds away
  const name = () => {
    const w = /** @type {any} */ (window); if (!w.I18N) return;
    for (const tr of d.querySelectorAll("[data-testid=copy-button-dropdown-triangle]")) {
      const n = w.I18N.t(tr.parentElement?.querySelector("[data-testid=copy-button]") ? "draw.copy.options" : "draw.tools.tidy");
      if (tr.getAttribute("aria-label") !== n) { tr.setAttribute("aria-label", n); tr.setAttribute("title", n); }
    }
  };
  const all = () => { fix(); name(); };
  guardFocus(d);
  all(); new MutationObserver(all).observe(d.body, { childList: true, subtree: true });
}
