// @ts-check
// @ts-strict
// @ts-noany
// Pointer interaction for the decorative landing SVG. No pointer capture or
// document-wide movement listeners. A stationary pointer does nothing and needs no frame loop.
/** @typedef {{x: number, y: number, angle: number, px: number, svg: SVGSVGElement | null, sh: HTMLSpanElement | null, samaraTarget: number | null, vx: number, vy: number, omega: number, rx: number, ry: number, vrx: number, vry: number, vspin: number, opacity: number, regime: "fall"|"wind"|"idle"}} Body */
/** @typedef {{live: () => boolean, wake: () => void, settle: () => void, tap: (ev: MouseEvent) => void, stroke: (dx: number, dy: number, rx: number, ry: number, dt: number) => void}} Hooks */
const clamp = (/** @type {number} */ n, /** @type {number} */ lo, /** @type {number} */ hi) => Math.max(lo, Math.min(hi, n));

/** @param {Body} sim */
export function position(sim) {
  if (!sim.svg) return;
  const offset = sim.px.toFixed(2) + "px";
  sim.svg.style.position = "relative";
  sim.svg.style.left = offset;
  if (sim.sh) sim.sh.style.left = "calc(50% + " + offset + ")";
}

/** Push-only input: every nearby pass (mouse, pen, fingertip) goes through the stroke physics of
 * the host, at any speed. The object never attaches to the pointer. @param {HTMLElement} hint @param {SVGSVGElement} svg @param {Body} b @param {Hooks} h */
export function magnet(hint, svg, b, h) {
  let prev = /** @type {{x: number, y: number, t: number, id: number} | null} */ (null);
  function reset() { prev = null; }
  /** @param {PointerEvent} ev */
  function move(ev) {
    if (!ev.isPrimary) return;
    if (FRAME.calm() || !h.live()) { observer.refresh(); reset(); return; }
    if (ev.buttons && ev.pointerType !== "touch") { reset(); return; }
    const x = ev.clientX, y = ev.clientY, t = ev.timeStamp, id = ev.pointerId, p = prev;
    // A new pointer, a press or a long pause only restarts the segment: no stale jump.
    if (!p || p.id !== id || ev.type === "pointerdown" || t - p.t > 100) { prev = { x, y, t, id }; return; }
    if (t - p.t < 4) return;
    const dx = x - p.x, dy = y - p.y, d2 = dx * dx + dy * dy;
    if (d2 < .64) return;   // jitter
    prev = { x, y, t, id };
    // Closest approach of the segment to the centre: a fast pass that skips over the object still counts.
    const box = svg.getBoundingClientRect(), u = p.x - box.left - box.width / 2, v = p.y - box.top - box.height / 2;
    const k = clamp(-(u * dx + v * dy) / d2, 0, 1);
    h.stroke(dx, dy, u + k * dx, v + k * dy, (t - p.t) / 1000);
  }
  /** @param {PointerEvent} event */
  function end(event) { if (event.isPrimary || event.type === "pointerleave") reset(); }
  /** @param {MouseEvent} event */
  function tap(event) { reset(); h.tap(event); }
  const observer = watch(hint, svg, h, move, end, tap, reset);
  return { sync: observer.sync, pause: observer.pause, reset };
}

/** @param {HTMLElement} hint @param {SVGSVGElement} svg @param {Hooks} h
 * @param {(e: PointerEvent) => void} move @param {(e: PointerEvent) => void} end
 * @param {(e: MouseEvent) => void} tap @param {() => void} reset */
function watch(hint, svg, h, move, end, tap, reset) {
  let controller = /** @type {AbortController | null} */ (null), unwatch = /** @type {(() => void) | null} */ (null);
  const preference = matchMedia("(prefers-reduced-motion: reduce)");
  const override = new MutationObserver(refresh);

  /** @param {boolean} on */
  function listen(on) {
    if (!!controller === on) return;
    if (!on) {
      controller?.abort(); controller = null;
      svg.style.touchAction = "";
      reset(); h.settle();
      return;
    }
    controller = new AbortController();
    const opts = { passive: true, signal: controller.signal };
    // Only the small decorative SVG opts into touch movement. Native drags,
    // keyboard focus, scrolling elsewhere and file drops are left alone.
    svg.style.touchAction = "none";
    svg.addEventListener("click", tap, opts);
    hint.addEventListener("pointerdown", move, opts);
    hint.addEventListener("pointermove", move, opts);
    hint.addEventListener("pointerup", end, opts);
    hint.addEventListener("pointerleave", end, opts);
    hint.addEventListener("pointercancel", end, opts);
  }
  function refresh() { listen(!!unwatch && !FRAME.calm() && h.live()); }
  function sync() {
    if (!unwatch) {
      unwatch = FRAME.ro(hint, refresh);
      preference.addEventListener("change", refresh);
      override.observe(document.documentElement, { attributes: true, attributeFilter: ["data-a11y-reduce"] });
      document.addEventListener("visibilitychange", refresh);
    }
    refresh();
  }
  function pause() {
    unwatch?.(); unwatch = null;
    preference.removeEventListener("change", refresh);
    override.disconnect();
    document.removeEventListener("visibilitychange", refresh);
    listen(false);
  }
  return { sync, pause, refresh };
}
