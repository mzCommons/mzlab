// @ts-check
// @ts-strict
// @ts-noany
// The pile of the empty file list (#fl-hint): objects that have landed stay as still copies in one layer, and the next one
// is dropped somewhere else. Every object is solid (leaf-solid.js): it lies on the floor or on the
// others without entering them, and the pile grows up to the top of the box. DOM only; the motion stays in leaf-wind.js. No frame loop here.
import { points, hull, ends, settle, lane } from "./leaf-solid.js";

/** @typedef {{ lift: number, top: number }} Foot gap under the drawing in its frame; its top from the top of the frame (px) */
/** @typedef {{ id: string, x: number, poly: import("./leaf-solid.js").Poly }} Landed drawing, centre and solid outline where it lies */

export const REST_MS = 1650;    // plus the 0.38 s settle: the next object starts about 2 s after the last one touched down
export const MAX_ITEMS = 80;    // only a guard for a very wide panel: the top of the box ends the pile
export const FADE_MS = 900;
const REDRAWS = 5;              // drawings tried when one finds no place, before the pile is full
const SKIN = 1.1;               // px around the drawing: half its line and a hair of air
const EDGE = 2;                 // px kept free at the walls and at the top
const SVG_W = 72, SVG_H = 48;   // the frame of every drawing

/** Real size of the drawing: its bounding box in the frame, not the frame itself. Hidden (display none) gives a plain default. @param {SVGSVGElement} svg @returns {Foot} */
export function footprint(svg) {
  let b = { x: 0, y: 0, width: 0, height: 0 };
  try { b = svg.getBBox(); } catch { /* not rendered */ }
  // The line is 1.5 px wide: half of it lies outside the box on every side.
  return b.width && b.height ? { lift: Math.max(0, SVG_H - (b.y + b.height) - .75), top: b.y - .75 } : { lift: 0, top: 9 };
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
 * @param {HTMLElement} hint @param {SVGSVGElement} svg @param {HTMLElement | null} sh */
export function freeze(hint, svg, sh) {
  const layer = layerOf(hint);
  if (sh) layer.appendChild(sh.cloneNode(true));
  const copy = /** @type {SVGSVGElement} */ (svg.cloneNode(true));
  copy.removeAttribute("data-tip");
  copy.dataset.kind = hint.dataset.leafKind || "";
  // Same place as the live drawing: the layout position of its box plus the shift that position() gives it.
  copy.style.cssText = `position:absolute;margin:0;display:block;top:${getComputedStyle(hint).paddingTop};left:calc(50% - ${SVG_W / 2}px + ${svg.style.left || "0px"});` +
    `transform:${svg.style.transform || "none"};transform-origin:${svg.style.transformOrigin || "50% 50%"};overflow:visible`;
  layer.appendChild(copy);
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

/** @typedef {{ svg: SVGSVGElement | null, sh: HTMLElement | null, hint: HTMLElement | null, model: { id: string, origin: string, blade: string, veins: string }, px: number, rest: number, drop: number, ceil: number, tilt: number, floor: boolean, way: import("./leaf-solid.js").Lane | null, landed: Landed[], lastX: number | null, timer: number, active: boolean, mounted: boolean, wasVisible: boolean }} Sim */
/** @typedef {{ visible: () => boolean, fall: () => boolean, replay: () => void, position: () => void }} Ops */

/** The pile of one empty-state box: where each object rests, the copies it leaves, the timer of the next drop.
 * @param {Sim} sim @param {Ops} ops */
export function createPile(sim, ops) {
  const still = () => FRAME.calm() || !ops.visible();
  const halfW = () => (sim.hint?.clientWidth || 256) / 2;
  /** Height of the floor under the top edge of the box. */
  const tall = () => (sim.hint && parseFloat(getComputedStyle(sim.hint).paddingTop) || 112) + SVG_H;
  /** @type {import("./leaf-solid.js").Poly} */ let here = [];   // outline of the object that rests or is on its way

  /** Finds where the object comes to rest, on the floor or on the others. False when nothing fits any more.
   * @param {boolean} flat true for the still picture of reduced motion */
  function place(flat) {
    const svg = sim.svg;
    if (!svg) return true;
    const f = footprint(svg), top = tall();
    sim.px = 0; sim.tilt = 0; sim.rest = f.lift; sim.drop = top; sim.ceil = top; sim.floor = true; sim.way = null; here = [];
    if (!flat && !still()) {
      const [u, v] = sim.model.origin.split(" ").map(parseFloat), o = [u / 100 * SVG_W, v / 100 * SVG_H];
      const body = hull(points(sim.model.blade + sim.model.veins).map(p => [p[0] - o[0], p[1] - o[1]]), SKIN), pile = sim.landed.map(it => it.poly);
      const rest = settle(body, pile, halfW() - EDGE, top - EDGE, sim.lastX);
      if (!rest) return false;
      here = rest.poly;
      const [high, low] = ends(here, 1);
      sim.px = rest.x - o[0] + SVG_W / 2;
      sim.rest = rest.y - o[1] + SVG_H;
      sim.tilt = rest.deg;
      sim.drop = top + low + 2;                    // it starts just above the top edge of the box
      sim.ceil = Math.max(10, top + high);         // a push of the pointer keeps it in sight
      sim.floor = low > -3;
      sim.way = lane(here, pile, halfW() - EDGE, sim.drop);
    }
    ops.position();
    return true;
  }

  function empty() {
    clearTimeout(sim.timer); sim.timer = 0;
    sim.landed = []; sim.lastX = null; here = [];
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
      freeze(hint, svg, sim.sh);
      sim.lastX = here.length ? here.reduce((s, p) => s + p[0], 0) / here.length : 0;
      if (here.length) sim.landed.push({ id: sim.model.id, x: sim.lastX, poly: here });
      for (let k = 0; k < REDRAWS && sim.landed.length < MAX_ITEMS; k++) if (ops.fall()) return;
      svg.style.visibility = "hidden";
      if (sim.sh) sim.sh.style.visibility = "hidden";
      fade(hint);
      sim.timer = window.setTimeout(() => { sim.timer = 0; if (sim.mounted && !still()) ops.replay(); }, FADE_MS + 60);
    }, REST_MS);
  }
  // Back on a visible tab: the object that rests there goes on with the pile.
  document.addEventListener("visibilitychange", () => { if (!document.hidden && sim.wasVisible && !sim.active && !sim.timer) after(); });
  /** A panel made narrower than its pile starts again: the walls have moved in. */
  function resized() {
    const half = halfW() + 1;
    if (sim.wasVisible && !still() && [here, ...sim.landed.map(it => it.poly)].some(h => h.some(p => Math.abs(p[0]) > half))) ops.replay();
  }
  return { place, empty, after, resized };
}
