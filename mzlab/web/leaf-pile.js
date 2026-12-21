// @ts-check
// @ts-strict
// @ts-noany
// The pile of the empty file list (#fl-hint): objects that have landed stay as still copies in one layer, and the next one
// is dropped somewhere else. Geometry and DOM only; the physics stay in leaf-wind.js. No timers and no frame loop here.

/** @typedef {{ c: number, hw: number, h: number, lift: number }} Foot centre of the drawing from the frame centre, half width, height, gap below it (px) */
/** @typedef {{ id: string, x: number, hw: number, h: number }} Landed drawing, centre, half width and height of its bottom above the floor (px) */
/** @typedef {{ x: number, h: number }} Spot */

export const REST_MS = 1650;    // plus the 0.38 s settle: the next object starts about 2 s after the last one touched down
export const MAX_ITEMS = 9;     // landed objects and the one that rests; then the pile fades and starts again
export const FADE_MS = 900;
const LAYER = 12;               // px: an object lying on another one rests this much higher, so the lower ones show as strata
const MAX_H = 66;               // px: keeps at least 34 px of the 100 px drop above the highest object
const SVG_W = 72, SVG_H = 48;   // the frame of every drawing

/** Real size of the drawing: its bounding box in the frame, not the frame itself. Hidden (display none) gives a plain default. @param {SVGSVGElement} svg @returns {Foot} */
export function footprint(svg) {
  let b = { x: 0, y: 0, width: 0, height: 0 };
  try { b = svg.getBBox(); } catch { /* not rendered */ }
  if (!b.width || !b.height) return { c: 0, hw: 20, h: 30, lift: 0 };
  // The line is 1.5 px wide: half of it lies outside the box on every side.
  return { c: b.x + b.width / 2 - SVG_W / 2, hw: b.width / 2 + .75, h: b.height + 1.5, lift: Math.max(0, SVG_H - (b.y + b.height) - .75) };
}

/** Where the next object lands: a free place on the floor first, then on top of the others with a small shift. Null when nothing fits.
 * @param {Landed[]} items @param {Foot} f @param {number} half half the width of the panel @param {number | null} last centre of the previous one @returns {Spot | null} */
export function choose(items, f, half, last) {
  const span = Math.max(0, half - f.hw - 6) * (items.length ? 1 : .6);
  /** @type {Spot | null} */ let best = null;
  let bestCost = Infinity;
  for (let k = 0; k < 40; k++) {
    const x = span ? (Math.random() * 2 - 1) * span : 0;
    let h = 0, over = 0;
    for (const it of items) {
      const o = f.hw + it.hw - Math.abs(x - it.x);   // how far the two drawings overlap sideways
      if (o > 0) over += o;
      if (o > 4) h = Math.max(h, it.h + LAYER);
    }
    if (h > MAX_H) continue;
    const near = last === null ? 0 : Math.max(0, 40 - Math.abs(x - last));
    const cost = 2.2 * h + .6 * over + near + Math.random() * 6;
    if (cost < bestCost) { bestCost = cost; best = { x, h }; }
  }
  return best;
}

/** The layer that holds the still copies; made once, first child of the box so the live object stays on top. @param {HTMLElement} hint */
export function layerOf(hint) {
  const old = hint.querySelector(":scope > .leaf-pile");
  if (old instanceof HTMLElement) return old;
  const layer = document.createElement("div");
  layer.className = "leaf-pile";
  layer.setAttribute("aria-hidden", "true");
  layer.style.cssText = "position:absolute;inset:0;pointer-events:none;overflow:hidden";
  hint.insertBefore(layer, hint.firstChild);
  return layer;
}

/** Leaves a still copy of the resting object (and its shadow) in the layer, where it rests now.
 * @param {HTMLElement} hint @param {SVGSVGElement} svg @param {HTMLElement | null} sh @param {number} bias @param {number} dy @param {number} tilt degrees */
export function freeze(hint, svg, sh, bias, dy, tilt) {
  const layer = layerOf(hint);
  if (sh) layer.appendChild(sh.cloneNode(true));
  const copy = /** @type {SVGSVGElement} */ (svg.cloneNode(true));
  copy.removeAttribute("data-tip");
  copy.dataset.kind = hint.dataset.leafKind || "";
  // Same place as the live drawing: the layout position of its box plus the offset that position() gives it.
  copy.style.cssText = `position:absolute;margin:0;display:block;top:${getComputedStyle(hint).paddingTop};` +
    `left:calc(50% - ${SVG_W / 2}px + ${50 * bias}% - ${44 * bias}px);transform:translate3d(0,${dy.toFixed(2)}px,0) rotate(${tilt.toFixed(2)}deg);transform-origin:${svg.style.transformOrigin || "50% 50%"};overflow:visible`;
  layer.appendChild(copy);
}

/** A solid copy of the blade under the drawing, so an object lying over another one hides the part of it under its body. @param {SVGSVGElement} svg */
export function underlay(svg) {
  const lf = svg.querySelector(".lf");
  if (!(lf instanceof SVGPathElement) || svg.querySelector("[data-under]")) return;
  const under = /** @type {SVGPathElement} */ (lf.cloneNode());
  under.removeAttribute("class");
  under.dataset.under = "1";
  under.style.cssText = "fill:var(--panel);stroke:none;opacity:1";
  svg.insertBefore(under, svg.firstChild);
}

/** Takes the copies away at once. @param {HTMLElement | null} hint */
export function clear(hint) {
  const layer = hint && hint.querySelector(":scope > .leaf-pile");
  if (layer instanceof HTMLElement) { layer.style.transition = ""; layer.style.opacity = ""; layer.replaceChildren(); }
}

/** Fades the copies out; the caller clears them when the time is over. @param {HTMLElement} hint */
export function fade(hint) {
  const layer = layerOf(hint);
  layer.style.transition = `opacity ${FADE_MS}ms ease`;
  layer.style.opacity = "0";
}

/** @typedef {{ svg: SVGSVGElement | null, sh: HTMLElement | null, hint: HTMLElement | null, model: { id: string }, bias: number, rest: number, height: number, drop: number, tilt: number, foot: Foot, landed: Landed[], lastX: number | null, timer: number, active: boolean, mounted: boolean, wasVisible: boolean }} Sim */
/** @typedef {{ visible: () => boolean, fall: () => void, replay: () => void, position: () => void, dropH: number }} Ops */

/** The pile of one empty-state box: where each object rests, the copies it leaves, the timer of the next drop.
 * @param {Sim} sim @param {Ops} ops */
export function createPile(sim, ops) {
  const still = () => FRAME.calm() || !ops.visible();
  const halfW = () => (sim.hint?.clientWidth || 256) / 2;
  const reach = () => Math.max(1, halfW() - 44);   // how far position() can move the drawing from the centre (px per unit of bias)

  /** Where the object rests: its real lowest point on the floor or on what lies there, then the pull of the free spot.
   * @param {boolean} flat true for the still picture of reduced motion */
  function place(flat) {
    const svg = sim.svg;
    if (!svg) return;
    const f = sim.foot = footprint(svg);
    const spot = flat ? { x: f.c, h: 0 } : choose(sim.landed, f, halfW(), sim.lastX) || { x: f.c, h: 0 };
    sim.bias = (spot.x - f.c) / reach();
    sim.height = spot.h;
    sim.rest = f.lift - spot.h;
    sim.drop = ops.dropH - spot.h;
    sim.tilt = sim.landed.length ? (Math.random() * 2 - 1) * 4.5 : 0;
    ops.position();
    if (sim.landed.length) underlay(svg);
  }

  function empty() {
    clearTimeout(sim.timer); sim.timer = 0;
    sim.landed = []; sim.lastX = null;
    clear(sim.hint);
    if (sim.svg) sim.svg.style.visibility = "";
    if (sim.sh) sim.sh.style.visibility = "";
  }

  /** About 2 s after a landing the next object starts, of another kind and from another place; a full pile fades out and begins again. */
  function after() {
    clearTimeout(sim.timer); sim.timer = 0;
    if (still()) return;
    sim.timer = window.setTimeout(() => {
      sim.timer = 0;
      const { svg, hint } = sim;
      if (!svg || !hint || !sim.mounted || still() || sim.active) return;
      // The resting object stays where it is, as a still copy under the live drawing.
      freeze(hint, svg, sim.sh, sim.bias, sim.rest, sim.tilt);
      sim.lastX = sim.bias * reach() + sim.foot.c;
      sim.landed.push({ id: sim.model.id, x: sim.lastX, hw: sim.foot.hw, h: sim.height });
      if (sim.landed.length < MAX_ITEMS) { ops.fall(); return; }
      svg.style.visibility = "hidden";
      if (sim.sh) sim.sh.style.visibility = "hidden";
      fade(hint);
      sim.timer = window.setTimeout(() => { sim.timer = 0; if (sim.mounted && !still()) ops.replay(); }, FADE_MS + 60);
    }, REST_MS);
  }
  // Back on a visible tab: the object that rests there goes on with the pile.
  document.addEventListener("visibilitychange", () => { if (!document.hidden && sim.wasVisible && !sim.active && !sim.timer) after(); });
  return { place, empty, after };
}
