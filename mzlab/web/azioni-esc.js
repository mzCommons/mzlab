// @ts-strict
// @ts-check
"use strict";
// ONE Esc for the whole data view. The things Esc can take back register here with a priority; one press runs ONE of them, the most urgent:
// menus and tooltips (10), dialogs (20) and whatever registered with closable.js keep their own handlers (this file only steps aside), 26 the isotope comparison table (iso-table.js), then 30 pending step / measure, 40 playback of the scans,
// 50 full screen of a panel, 60 the isotope pattern over the active spectrum (spettro.js). Lower number = first. The side drawer (barra.js) closes only when this file did nothing (it sees the event as defaultPrevented).
// Also: a dialog that closes leaving the focus on the body or on a hidden control (its opener was an item of a menu that hid itself) gives it to the nearest visible control.
const ESC = (() => {
  /** @type {{ id: string, prio: number, aperto: () => boolean, chiudi: () => void }[]} */
  const voci = [];
  // what owns Esc by itself: context menu, correction menu, small pop-ups, help box, settings, dialogs; the load notice only while the focus is inside it
  // (shell.js closes it only then, and it stays open beside the data: left out of the condition, an open notice would switch Esc off for the whole view)
  // Flow keeps its page dialog open behind Data. Its own shortcuts still take precedence while Flow is active.
  const PROPRI = "dialog[open]:not([data-page]),#ctx:not([hidden]),.corrm:not([hidden]),#subpop:not([hidden]),#helppop:not([hidden]),#uipset,#stmenu,#unopen:not([hidden]):focus-within";
  /** @param {{ id: string, prio: number, aperto: () => boolean, chiudi: () => void }} v */
  function registra(v) {
    const i = voci.findIndex(x => x.id === v.id); if (i >= 0) voci.splice(i, 1);
    voci.push(v); voci.sort((a, b) => a.prio - b.prio);
  }
  /** The entry that the next Esc would run (null: nothing of the registry is open). */
  const prossimo = () => ((typeof S !== "undefined" && S.view === "flow") || document.querySelector(PROPRI) || (typeof PALETTE !== "undefined" && PALETTE.isOpen) || window.CLOSABLE?.top()) ? null : voci.find(v => v.aperto()) || null;
  /** @param {KeyboardEvent} e */
  function premi(e) {
    if (e.key !== "Escape" || e.defaultPrevented || e.isComposing) return;
    const v = prossimo(); if (!v) return;
    e.preventDefault(); v.chiudi();
  }
  if (typeof document !== "undefined") document.addEventListener("keydown", premi, true);
  return { registra, prossimo, premi, voci };
})();
// The focus after a dialog closes: the browser (or the dialog) gives it back to its opener; when that one is hidden or gone (an item of a menu that hid
// itself), the most recent control focused before it that is still visible takes it (the ⋯ button that opened the menu), else the first visible control of
// the opener's nearest visible container, so the keyboard keeps its place instead of starting again from the top of the page.
(() => {
  if (typeof document === "undefined") return;
  const CTL = "button:not([disabled]),[href],input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex='-1'])";
  const seen = (/** @type {Element} */ e) => e.isConnected && e.getClientRects().length > 0 && !e.closest("dialog:not([open])");
  // weak: a control that left the page (a rebuilt panel) must not keep its whole old subtree alive through this list
  /** @type {WeakRef<HTMLElement>[]} */ const hist = [];
  const recent = () => hist.map(r => r.deref()).filter((/** @type {HTMLElement | undefined} */ x) => !!x);
  const note = (/** @type {EventTarget | null} */ t) => {
    if (!(t instanceof HTMLElement) || t.closest("dialog")) return;
    const i = hist.findIndex(r => r.deref() === t); if (i >= 0) hist.splice(i, 1); hist.push(new WeakRef(t)); if (hist.length > 8) hist.shift();
  };
  document.addEventListener("focusin", e => note(e.target), true);
  // Safari gives no focus to a button that is clicked: the button is noted here, so the dialog it opens gives the focus back to it
  document.addEventListener("click", e => note(e.target instanceof Element ? e.target.closest("button") : null), true);
  document.addEventListener("close", e => {
    if (!(e.target instanceof HTMLDialogElement) || e.target.dataset.page) return;      // a part of the Flow page, never over it: what follows it takes the focus
    setTimeout(() => {
      const a = document.activeElement;
      if ((a && a !== document.body && seen(a)) || [...document.querySelectorAll("dialog[open]")].some(d => d.getClientRects().length)) return;      // one left open in a hidden section is not in sight
      const list = /** @type {HTMLElement[]} */ (recent());
      let f = [...list].reverse().find(seen);
      for (let c = /** @type {Element | null} */ (list[list.length - 1] || null); !f && c && c !== document.body; c = c.parentElement) if (seen(c)) f = c.matches(CTL) ? c : [...c.querySelectorAll(CTL)].find(seen);
      // nothing left: the first control in sight of the active panel
      const sight = (/** @type {Element} */ e) => { const b = e.getBoundingClientRect(), c = document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2); return !!c && (c === e || e.contains(c)); };
      if (!f) f = [...document.querySelectorAll("[role=main]:not([hidden]) .pnl.act :is(" + CTL + ")")].find(e => seen(e) && sight(e));
      if (f) /** @type {HTMLElement} */ (f).focus({ preventScroll: true });
    }, 0);
  }, true);
})();
