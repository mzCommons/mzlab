// @ts-strict
"use strict";
// The one place that talks to the browser's frame clock: FRAME.next(fn) = requestAnimationFrame, FRAME.cancel(id), FRAME.ro(el, fn) = one ResizeObserver for each element
// (returns the function that stops watching); FRAME.calm() / FRAME.behavior() = the one reduced-motion check and the scroll behavior it picks. tools/controlla.py refuses new direct calls to requestAnimationFrame / ResizeObserver outside this file. Classic script, loaded in the head of index.html (before tour.js and avvio.js, which also use it).
const FRAME = (() => {
  // A list drawn again under a finger or a mouse button loses the click (the pressed node is gone) and the keyboard its place.
  /** @type {any} */ let press = null; let tm = 0, drag = false; const wait = new Map();
  const release = () => { drag = false; if (!press) return; press = null; clearTimeout(tm); setTimeout(() => { const l = [...wait.values()]; wait.clear(); l.forEach(f => f()); }, 0); };
  addEventListener("pointerdown", e => { if (e.button !== 0) return; press = e.target; clearTimeout(tm); tm = setTimeout(release, 1500); }, true);      // 1.5 s: a release the page never saw
  addEventListener("pointerup", () => { clearTimeout(tm); tm = setTimeout(release, 60); }, true);      // a drag off the control gives no click
  addEventListener("click", release, true); addEventListener("pointercancel", () => { if (!drag) release(); }, true);
  // a native drag cancels the pointer: the row stays until dragend, which a removed row never sends (a pointer that moves again also means the drag is over)
  addEventListener("dragstart", () => { drag = true; clearTimeout(tm); addEventListener("pointermove", release, { capture: true, once: true }); }, true); addEventListener("dragend", release, true);
  /** the selector that finds the same control after a redraw: its data-* attributes, or those of the nearest parent that has some @param {any} e @param {any} host @returns {string} */
  const path = (e, host) => {
    const at = [...e.attributes].filter(a => /^data-(?!tip)/.test(a.name)).map(a => `[${a.name}="${CSS.escape(a.value)}"]`).join(""), one = e.localName + at;
    return at || e.parentElement === host || e === host ? one : path(e.parentElement, host) + " " + one + (e.classList[0] ? "." + CSS.escape(e.classList[0]) : "");
  };
  // element -> its callbacks and its observer. Nothing here holds the element: one taken off the page while hidden gets no last resize event, so its watcher never
  // stops itself. One observer for each element: Firefox keeps every target of an observer for as long as the observer lives
  const subs = new WeakMap();
  return {
    /** True while a control of `el` is pressed: the redraw `fn` runs after the click instead (the last one asked for each `el`). */
    held(el, fn) { if (!press || !el || !el.contains(press)) return false; wait.set(el, fn); return true; },
    /** Call it before `el` is drawn again: the function it returns gives the focus back to the same control, if the redraw took it. */
    focus(el) {
      const a = document.activeElement; if (!el || !a || a === el || !el.contains(a)) return () => {};
      const q = path(a, el);
      return () => { if (!a.isConnected && document.activeElement === document.body) el.querySelector(q)?.focus({ preventScroll: true }); };
    },
    next: fn => requestAnimationFrame(fn),
    /** Reduced motion: the system setting or the in-app switch (data-a11y-reduce). */
    calm: () => matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.hasAttribute("data-a11y-reduce"),
    /** The `behavior` of scrollIntoView / scrollTo: instant under reduced motion. */
    behavior() { return this.calm() ? "auto" : "smooth"; },
    /** After a drawing of panel `p` and after each fit of its header: the legend, or a header that folds, can change the height of the canvas, and a height that changes and comes back
     * within one frame reaches no observer (a stretched picture, wrong values under the pointer). On the next frame it is drawn again if the size is another, three times in a row at most. @param {any} p */
    fitDrawn(p) {
      if (p._fitQ || !p.cv) return;
      p._fitQ = true; this.next(() => { p._fitQ = false; p._refit = !p._sz || p.cv.clientWidth < 30 || p._sz === sizeKey(p) ? 0 : (p._refit || 0) + 1; if (p._refit && p._refit < 4) draw(p); });
    },
    cancel: id => { if (id) cancelAnimationFrame(id); },
    ro(el, fn) {
      if (!el) return () => {};
      let s = subs.get(el);
      if (!s) { const fs = new Set(); s = { fs, ro: new ResizeObserver(es => { for (const e of es) for (const f of [...fs]) f(e); }) }; subs.set(el, s); s.ro.observe(el); }
      s.fs.add(fn);
      return () => { s.fs.delete(fn); if (!s.fs.size && subs.get(el) === s) { subs.delete(el); s.ro.disconnect(); } };
    }
  };
})();
