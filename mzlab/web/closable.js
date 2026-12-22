// @ts-strict
// @ts-check
"use strict";
// One rule for everything that opens (windows, pop-ups, dialogs, menus): Esc closes it, a click outside closes it, and a window shows an X in its corner.
// Native <dialog>s get the three ways here with no code of their own; a pop-up built from a div registers with CLOSABLE.add(el, close, opener).
// An ES module that only sets window.CLOSABLE; callers use window.CLOSABLE?.add, so a click before it loads just keeps the old ways.
// Menus (x: false) close with Esc, a click outside or an item, as in every OS, and carry no X. One Esc or one outside click closes only the newest surface.
window.CLOSABLE = (() => {
  /** @typedef {{ el: HTMLElement, close: () => void, opener: Element | null, x: boolean }} Voce */
  /** @type {Voce[]} */
  const open = [];
  const T = (/** @type {string} */ k) => (typeof I18N !== "undefined" ? I18N.t(k) : "Close");
  const shown = (/** @type {HTMLElement} */ el) => el.isConnected && !el.hidden && !(el instanceof HTMLDialogElement && !el.open) && el.getClientRects().length > 0;
  const prune = () => { for (let i = open.length - 1; i >= 0; i--) if (!shown(open[i].el)) open.splice(i, 1); };
  /** the newest open surface, or null */
  const top = () => { prune(); return open.length ? open[open.length - 1] : null; };
  // an X the surface already has: a button.x, a marked one, one named Close (the data table's) or the corner X of dialog-comune.js (`[data-dlgx]`, a span);
  // a row's × that removes an item is not one. Two X in one corner overlap: the second is never added.
  const hasX = (/** @type {HTMLElement} */ el) => [...el.querySelectorAll("button, [data-dlgx]")].some(b => !b.closest("[hidden]")
    && (b.matches(".x, [data-cl-x], [data-dlgx]") || (b.getAttribute("aria-label") || "").trim() === T("common.close")));
  /** @param {HTMLElement} el @param {() => void} close */
  function addX(el, close) {
    if (hasX(el)) return;
    const b = document.createElement("button"); b.type = "button"; b.className = "x cl-x"; b.setAttribute("aria-label", T("common.close")); b.title = T("common.close");
    b.addEventListener("click", e => { e.stopPropagation(); close(); });
    if (getComputedStyle(el).position === "static") el.style.position = "relative";
    el.classList.add("cl-host"); el.append(b);   // last: a dialog's first control keeps the focus it gets on opening
  }
  /**
   * Register an open surface. `close` must undo the opening (state, aria-expanded, focus back); it runs once per Esc, outside click or X.
   * @param {HTMLElement} el @param {() => void} close @param {Element | null} [opener] @param {{ x?: boolean }} [o]
   */
  function add(el, close, opener = null, o = {}) {
    const i = open.findIndex(v => v.el === el); if (i >= 0) open.splice(i, 1);
    const v = { el, close, opener, x: o.x !== false };
    open.push(v); if (v.x) addX(el, close);
  }
  /** @param {HTMLElement} el */
  function remove(el) { const i = open.findIndex(v => v.el === el); if (i >= 0) open.splice(i, 1); }
  // a native dialog closes as with Esc: its "cancel" handlers run (they may keep it open)
  /** @param {HTMLDialogElement} d */
  function closeDialog(d) {
    if (!d.open) return;
    const r = /** @type {any} */ (d).requestClose; if (typeof r === "function") { r.call(d); return; }
    if (d.dispatchEvent(new Event("cancel", { cancelable: true }))) d.close();
  }
  /** @param {KeyboardEvent} e */
  function onKey(e) {
    if (e.key !== "Escape" || e.defaultPrevented || e.isComposing) return;
    const v = top(); if (!v) return;
    if (v.el instanceof HTMLDialogElement && v.el.matches(":modal")) return;   // the browser closes a modal dialog itself
    e.preventDefault(); v.close();
  }
  /** @param {PointerEvent} e */
  function onDown(e) {
    const v = top(); if (!v || e.button > 0) return;
    const t = /** @type {Element | null} */ (e.target instanceof Element ? e.target : null); if (!t) return;
    if (v.el.hasAttribute("data-cl-nooutside")) return;                                    // a docked window stays open beside the page: only Esc and its X close it
    if (v.opener && v.opener.contains(t)) return;                                         // the opener toggles it itself
    if (t !== v.el && v.el.contains(t)) return;
    if (t === v.el) { const r = v.el.getBoundingClientRect(); if (e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom) return; }   // the backdrop of a modal dialog is the dialog itself
    if (t.closest("[data-cl-keep]")) return;                                              // lists and tips that belong to the surface but live on <body>
    if (typeof TEMASOFT !== "undefined" && TEMASOFT.busy()) return;                       // during the theme fade every press hits the root (tema-morbido.js), not what is under it
    // closed once the press is over: closing at pointerdown can repaint what was pressed (a bar button), and its click would be lost
    const done = () => { removeEventListener("pointerup", done, true); removeEventListener("pointercancel", done, true); setTimeout(() => { if (open.includes(v)) v.close(); }, 0); };
    addEventListener("pointerup", done, true); addEventListener("pointercancel", done, true);
  }
  /** A narrower window (a tablet turned upright): what is open over a panel keeps the place it got on opening, so it moves back inside, or its buttons cannot be reached. */
  function inside() {
    const w = document.documentElement.clientWidth, over = /** @type {NodeListOf<HTMLElement>} */ (document.querySelectorAll(".pnl .corrbar:not([hidden]), .pnl .sp-pop:not([hidden])"));
    for (const el of over) {
      const r = el.getBoundingClientRect(), out = Math.min(r.right - w + 8, r.left - 4);
      if (el.style.left && r.width && r.right > w && out > 0) el.style.left = parseFloat(el.style.left) - out + "px";
    }
  }
  if (typeof document !== "undefined") {
    let tm = 0; addEventListener("resize", () => { clearTimeout(tm); tm = setTimeout(inside, 120); });      // after the panels have taken their new width
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onDown, true);
    // every native dialog that opens joins the list, but not one that is a part of its page (data-page, the settings of Flow): nothing outside it closes it
    new MutationObserver(ms => {
      for (const m of ms) {
        const d = m.target; if (!(d instanceof HTMLDialogElement) || d.dataset.page) continue;
        if (d.open) add(d, () => closeDialog(d)); else remove(d);
      }
    }).observe(document.documentElement, { attributes: true, attributeFilter: ["open"], subtree: true });
  }
  return { add, remove, top, closeDialog, open };
})();
