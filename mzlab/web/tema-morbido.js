// @ts-strict
"use strict";
// Soft theme change: the new colours fade in (about 700 ms, --tema-durata in transizioni.css) instead of snapping, charts included. Uses the View Transitions API (a snapshot
// cross-fade, so the canvases fade too) and a CSS colour transition (transizioni.css, .tema-tr) where it is missing. Nothing moves with reduced motion.
const TEMASOFT = (() => {
  const R = document.documentElement;
  let running = 0, press = false;
  /** @type {ViewTransition | null} */ let now = null;
  const fadeMs = () => (parseFloat(getComputedStyle(R).getPropertyValue("--tema-durata")) || 700) + 100;
  const still = () => R.classList.contains("no-tr") || FRAME.calm();
  /** Applies `change` (sets the theme and redraws) with a short fade. @param {() => void} change */
  function run(change) {
    if (still()) { change(); return; }
    if (typeof document.startViewTransition === "function") {
      const t = document.startViewTransition(change);
      running++; now = t;
      t.ready.catch(() => { /* a second change skips the first fade: nothing to report */ });
      t.finished.catch(() => { /* skipped: the change still ran */ }).then(() => { running--; if (now === t) now = null; });
      return;
    }
    R.classList.add("tema-tr");
    change();
    setTimeout(() => R.classList.remove("tema-tr"), fadeMs());
  }
  // The browser gives the page no pointer events during the fade: a press ends the fade, and its click (which lands on the page root) goes to the control under it.
  addEventListener("pointerdown", e => {
    press = false; if (!now || e.button) return;
    const stop = new AbortController(); press = true; now.skipTransition();
    addEventListener("pointerdown", () => stop.abort(), { capture: true, once: true, signal: stop.signal });
    addEventListener("click", c => {
      stop.abort(); if (c.target !== R) { press = false; return; }
      c.stopImmediatePropagation();
      FRAME.next(() => { press = false; const el = document.elementFromPoint(c.clientX, c.clientY)?.closest("button,a,input,label,summary,[role]"); if (el instanceof HTMLElement) { el.focus({ preventScroll: true }); el.click(); } });
    }, { capture: true, signal: stop.signal });
  }, true);
  // while a transition runs, the pointer hits the transition pseudo-elements, so clicks report the page root as their target (settings.js must not read them as clicks outside)
  return { run, busy: () => running > 0 || press };
})();
