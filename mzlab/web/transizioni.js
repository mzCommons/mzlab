// @ts-strict
// Smooth layout changes without redrawing the plots on every frame: FLIP with transform only (Web Animations API).
// The layout jumps to its final state at once (one refit + redraw), then the elements slide and stretch from where they were.
// Tokens (--t-med, --ease-out) come from transizioni.css; duration 0 (reduced motion) or the first paint = no animation.
const R = document.documentElement;
const Q1 = s => document.querySelector(s);
// The tokens change only with reduced motion (system setting or the in-app switch), so they are read once: a computed-style read in the panel observer below forces a style recalculation on every panel move
let tok = null;
const flip = new MutationObserver(() => { tok = null; });
flip.observe(R, { attributes: true, attributeFilter: ["data-a11y-reduce"] });
matchMedia("(prefers-reduced-motion: reduce)").addEventListener("change", () => { tok = null; });
const tokens = () => {
  if (flip.takeRecords().length) tok = null;
  if (tok) return tok;
  const c = getComputedStyle(R), m = c.getPropertyValue("--t-med").trim();
  const t = { ms: parseFloat(m) || 0, ease: c.getPropertyValue("--ease-out").trim() || "ease-out" };
  if (m) tok = t;                                   // the stylesheet is not loaded yet when the value is empty: ask again next time
  return t;
};
const ms = () => tokens().ms;
const ease = () => tokens().ease;
const still = () => R.classList.contains("no-tr") || !ms() || !Element.prototype.animate;

// the user is dragging or resizing: the layout follows the pointer at once
let pressed = false, suppress = false;
["pointerdown", "mousedown"].forEach(t => addEventListener(t, () => { pressed = true; }, true));
["pointerup", "pointercancel", "mouseup", "dragend", "blur"].forEach(t => addEventListener(t, () => { pressed = false; }, true));

// place in the page, also for an element inside a frame (the structure editor)
const rect = el => { const r = el.getBoundingClientRect(), f = el.ownerDocument.defaultView?.frameElement, o = f ? f.getBoundingClientRect() : { left: 0, top: 0 }; return { x: r.left + o.left, y: r.top + o.top, w: r.width, h: r.height }; };
// CSS zoom on the element or around it multiplies the pixels of its transform too
const zoomOf = el => { let z = 1; for (let e = el; e; e = e.parentElement) z *= parseFloat(getComputedStyle(e).getPropertyValue("zoom")) || 1; return z; };
// a = where it was, b = where it is: slide (and stretch) back to b
function play(el, a, b, keepSize) {
  let dx = a.x - b.x, dy = a.y - b.y; const sx = !keepSize && b.w && Math.abs(a.w - b.w) > 1 ? a.w / b.w : 1, sy = !keepSize && b.h && Math.abs(a.h - b.h) > 1 ? a.h / b.h : 1;
  if (Math.abs(dx) < 1 && Math.abs(dy) < 1 && sx === 1 && sy === 1) return;
  if (keepSize) { const z = zoomOf(el); dx /= z; dy /= z; }
  el.animate([{ transformOrigin: "0 0", transform: `translate(${dx}px,${dy}px) scale(${sx},${sy})` }, { transformOrigin: "0 0", transform: "none" }], { duration: ms(), easing: ease() });
}
const cancelAll = el => el.getAnimations().forEach(x => x.cancel());
const land = aside => { aside.classList.remove("sb-leaving"); ["left", "top", "width", "height"].forEach(k => aside.style.removeProperty(k)); };      // the side panel stops leaving
const bands = () => ["#tools", "#pbar"].map(Q1).filter(b => b && b.offsetWidth > 0);      // the toolbar and the panel bar above the cards
const panels = () => [...document.querySelectorAll("#dpanels>.pnl")].filter(p => p.offsetWidth > 0 && !p.classList.contains("max"));

const middle = (el, r) => el.localName === "svg" ? { ...r, x: r.x + r.w / 2, y: r.y + r.h / 2 } : r;      // a drawing keeps its middle, a bar its left edge
// opts: { aside, was, shown, moved, parts } ; run() applies the final layout and does the single refit; parts = what slides (never stretched) where there are no panels
function layout(opts, run) {
  const { aside, was, shown, moved } = opts;
  if (still()) { run(); return; }
  const ps = opts.parts ? [] : panels(), first = ps.map(rect), aFirst = aside && was ? rect(aside) : null;
  const bars = opts.parts || bands(), bFirst = bars.map(b => middle(b, rect(b)));
  const leaving = was && !shown && aFirst;
  if (aside) { cancelAll(aside); land(aside); }       // a second click in the middle of the first slide
  if (leaving) {                                      // fixed before run() hides it, so that its scroll position stays
    aside.classList.add("sb-leaving");
    Object.assign(aside.style, { left: aFirst.x + "px", top: aFirst.y + "px", width: aFirst.w + "px", height: aFirst.h + "px" });
  }
  suppress = true;
  run();
  queueMicrotask(() => { suppress = false; });
  ps.forEach(cancelAll);
  ps.forEach((p, i) => play(p, first[i], rect(p)));
  bars.forEach((b, i) => { cancelAll(b); play(b, bFirst[i], middle(b, rect(b)), true); });      // the toolbars slide with the cards (no stretch: text bars), or they jump over the fading panel
  const ws = Q1("#v-workspace"), an = bars.flatMap(b => b.getAnimations());
  if (ws && an.length && !shown) {                    // closing: the bars start with their new width at the old place, their tail must not widen the page (a scroll bar for 0.2 s)
    ws.classList.add("tr-clip");
    Promise.allSettled(an.map(x => x.finished)).then(() => ws.classList.remove("tr-clip"));
  }
  if (!aside) return;
  const dir = aside.closest(".sb-right") ? 1 : -1;
  if (shown && !was) aside.animate([{ opacity: 0, transform: `translateX(${dir * 14}px)` }, { opacity: 1, transform: "none" }], { duration: ms(), easing: ease() });
  else if (shown && was && moved && aFirst) { cancelAll(aside); play(aside, aFirst, rect(aside), true); }
  else if (leaving) {                                 // keep the side panel on screen while it fades out
    aside.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: `translateX(${dir * -14}px)` }], { duration: ms(), easing: ease() }).onfinish = () => land(aside);
  }
}

// run() applies the final layout with no slide at all (a page coming back, not a layout change the user made)
function jump(run) {
  const ps = panels();
  suppress = true;
  run();
  queueMicrotask(() => { suppress = false; });
  ps.forEach(cancelAll); bands().forEach(cancelAll);
  const a = Q1("#dfiles"); if (a) cancelAll(a);
}

// panels of the work area that change place or size by themselves (neighbours closing a gap, a plot growing, a new grid)
const num = (s, k) => { const m = new RegExp("(?:^|[;\\s])" + k + ":\\s*(-?[\\d.]+)px").exec(s || ""); return m ? +m[1] : null; };
const geom = s => ({ x: num(s, "left"), y: num(s, "top"), w: num(s, "width"), h: num(s, "height") });
let mo = null;
function watchPanels() {
  const dp = Q1("#dpanels");
  if (!dp) return;
  const born = new WeakSet();
  const opt = { attributes: true, attributeFilter: ["style"], attributeOldValue: true };
  mo = new MutationObserver(recs => {
    const skip = suppress || pressed || still(), seen = new Set(), jobs = /** @type {any[]} */ ([]);
    for (const r of recs) {
      if (r.type === "childList") { r.addedNodes.forEach((/** @type {any} */ n) => { if (n.classList && n.classList.contains("pnl")) { born.add(n); mo.observe(n, opt); } }); continue; }
      const el = /** @type {HTMLElement} */ (r.target);
      if (skip || seen.has(el) || el.classList.contains("max")) continue;
      seen.add(el);
      const a = geom(r.oldValue), b = geom(el.getAttribute("style"));
      if ([a.x, a.y, b.x, b.y].some(v => v === null)) continue;
      jobs.push([el, { x: a.x, y: a.y, w: a.w ?? b.w, h: a.h ?? b.h }, b]);
    }
    if (!jobs.length || !jobs[0][0].parentNode) return;
    // a panel still sliding (the side panel just closed or opened) starts from where it is painted now, not from its old place: cancelling it would make it jump
    const live = jobs.map(([el, a, b]) => { if (!el.getAnimations().length) return null; const v = rect(el); return { x: v.x - (b.x - a.x), y: v.y - (b.y - a.y), w: b.w ? v.w * a.w / b.w : v.w, h: b.h ? v.h * a.h / b.h : v.h }; });
    jobs.forEach(([el, a, b], i) => { if (el.offsetWidth > 0) { cancelAll(el); if (live[i]) play(el, live[i], rect(el)); else play(el, a, b); } });
  });
  mo.observe(dp, { childList: true });
  dp.querySelectorAll(":scope>.pnl").forEach(p => mo.observe(p, opt));
}
watchPanels();
window.TRANS = { layout, jump, still };
