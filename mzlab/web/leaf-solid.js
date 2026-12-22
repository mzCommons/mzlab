// @ts-check
// @ts-strict
// @ts-noany
// The solid body of a drawing of the empty file list: a convex outline that nothing may enter. Finds where a body dropped
// on the others comes to rest, and the free lane it falls through. Pure geometry: no DOM, no timers.
// Coordinates in px: x from the centre of the panel, y from the floor, down positive (everything in the pile has y <= 0).

/** @typedef {number[][]} Poly corners in order, [x, y] */
/** @typedef {{ x: number, y: number, deg: number, poly: Poly }} Rest shift of the drawing from its frame and turn about its origin; outline where it lies */
/** @typedef {{ step: number, left: number[], right: number[] }} Lane free way to each side of the resting place, by height above it */

const TRIES = 12;       // drops tried for each object: the lowest good place wins
const SLOPE = .7;       // px sideways per px of height: how fast the free lane may open, so the way down has no jumps
const LANE_STEP = 2;

/** Points along the lines of a drawing (path data with M L H V Z Q C and horizontal half ellipses `a`, all the drawings use). Read here
 * because getPointAtLength() walks the whole path at every call: up to a second for one flower. @param {string} d @returns {number[][]} */
export function points(d) {
  /** @type {number[][]} */ const out = [];
  let x = 0, y = 0;
  const go = (/** @type {number} */ nx, /** @type {number} */ ny) => { x = nx; y = ny; out.push([x, y]); };
  for (const [, c, rest] of d.matchAll(/([A-Za-z])([^A-Za-z]*)/g)) {
    const n = (rest.match(/-?(?:\d+\.?\d*|\.\d+)/g) || []).map(Number), size = { H: 1, V: 1, Q: 4, C: 6, a: 7 }[c] || 2;
    for (let i = 0; i + size <= n.length; i += size) {
      const v = n.slice(i, i + size), x0 = x, y0 = y;
      if (c === "H") go(v[0], y);
      else if (c === "V") go(x, v[0]);
      else if (c === "a") {
        for (let k = 0; k < 24; k++) out.push([x0 + v[5] / 2 + v[0] * Math.cos(k * Math.PI / 12), y0 + v[1] * Math.sin(k * Math.PI / 12)]);
        go(x0 + v[5], y0 + v[6]);
      } else if (size === 2) go(v[0], v[1]);
      else for (let k = 1; k <= 12; k++) {
        const t = k / 12, u = 1 - t;
        if (c === "Q") go(u * u * x0 + 2 * u * t * v[0] + t * t * v[2], u * u * y0 + 2 * u * t * v[1] + t * t * v[3]);
        else go(u ** 3 * x0 + 3 * u * u * t * v[0] + 3 * u * t * t * v[2] + t ** 3 * v[4], u ** 3 * y0 + 3 * u * u * t * v[1] + 3 * u * t * t * v[3] + t ** 3 * v[5]);
      }
    }
  }
  return out;
}

/** Convex hull (Andrew's monotone chain) with few corners, moved `grow` px outwards. @param {number[][]} pts @param {number} grow @returns {Poly} */
export function hull(pts, grow) {
  const p = [...pts].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  /** Twice the area of the corner a, b, q: positive when it turns outwards. @param {number[]} a @param {number[]} b @param {number[]} q */
  const bend = (a, b, q) => (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
  const half = (/** @type {number[][]} */ list) => {
    /** @type {number[][]} */ const out = [];
    for (const q of list) {
      while (out.length > 1 && bend(out[out.length - 2], out[out.length - 1], q) <= 1e-9) out.pop();
      out.push(q);
    }
    return out.slice(0, -1);
  };
  const all = [...half(p), ...half(p.reverse())], [cx, cy] = centre(all);
  // A run of corners becomes one side when none of them stands out by more than .3 px.
  /** @type {Poly} */ const h = [];
  for (let i = 0; i < all.length;) {
    h.push(all[i]);
    let j = i + 1;
    while (j < all.length && all.slice(i + 1, j + 1).every(q => { const e = all[(j + 1) % all.length], a = all[i]; return Math.abs(bend(a, q, e)) <= .3 * Math.hypot(e[0] - a[0], e[1] - a[1]); })) j++;
    i = j;
  }
  // Every side moves outwards by `grow`: a corner goes along the sum of the normals of its two sides, a sharp one no more than 3 times as far.
  return h.map((q, i) => {
    const a = h[(i + h.length - 1) % h.length], b = h[(i + 1) % h.length], n = [[q, a], [b, q]].map(([u, v]) => { const d = Math.hypot(u[0] - v[0], u[1] - v[1]) || 1; return [(u[1] - v[1]) / d, (v[0] - u[0]) / d]; });
    const x = n[0][0] + n[1][0], y = n[0][1] + n[1][1], k = grow * Math.min(2 / (x * x + y * y || 1), 3);
    const s = (x * (q[0] - cx) + y * (q[1] - cy)) < 0 ? -1 : 1;
    return [q[0] + s * k * x, q[1] + s * k * y];
  });
}

/** Centre of mass of a flat outline. @param {Poly} h */
export function centre(h) {
  let a = 0, x = 0, y = 0;
  h.forEach((p, i) => { const q = h[(i + 1) % h.length], c = p[0] * q[1] - q[0] * p[1]; a += c; x += (p[0] + q[0]) * c; y += (p[1] + q[1]) * c; });
  return Math.abs(a) < 1e-6 ? h[0] : [x / (3 * a), y / (3 * a)];
}

/** @param {Poly} h @param {number} deg */
const turn = (h, deg) => { const s = Math.sin(deg * Math.PI / 180), c = Math.cos(deg * Math.PI / 180); return h.map(([x, y]) => [x * c - y * s, x * s + y * c]); };
/** @param {Poly} h @param {number} dx @param {number} dy */
const shift = (h, dx, dy) => h.map(([x, y]) => [x + dx, y + dy]);
/** Smallest and largest value of one coordinate. @param {Poly} h @param {number} k 0 for x, 1 for y */
export const ends = (h, k) => { let lo = Infinity, hi = -Infinity; for (const p of h) { if (p[k] < lo) lo = p[k]; if (p[k] > hi) hi = p[k]; } return [lo, hi]; };

/** The outline at one value of coordinate k: the lowest or the highest value of the other one. @param {Poly} h @param {number} k @param {number} at @param {boolean} high */
function edge(h, k, at, high) {
  let v = high ? -Infinity : Infinity;
  for (let i = 0, j = h.length - 1; i < h.length; j = i++) {
    const a = h[j], b = h[i], lo = Math.min(a[k], b[k]), hi = Math.max(a[k], b[k]);
    if (at < lo || at > hi) continue;
    const o = hi - lo < 1e-9 ? (high ? Math.max(a[1 - k], b[1 - k]) : Math.min(a[1 - k], b[1 - k])) : a[1 - k] + (b[1 - k] - a[1 - k]) * (at - a[k]) / (b[k] - a[k]);
    if (high ? o > v : o < v) v = o;
  }
  return v;
}

/** How far `a` can go along the positive direction of the other axis before it touches `b`; Infinity when they never meet. Negative: that much overlap.
 * @param {Poly} a @param {Poly} b @param {number} k axis they share (0: a falls on b; 1: a goes right to b) */
export function gap(a, b, k) {
  const [a0, a1] = ends(a, k), [b0, b1] = ends(b, k), lo = Math.max(a0, b0), hi = Math.min(a1, b1);
  if (hi - lo < 1e-6) return Infinity;
  let g = Infinity;
  const at = (/** @type {number} */ t) => { g = Math.min(g, edge(b, k, t, false) - edge(a, k, t, true)); };
  at(lo); at(hi);
  for (const p of a) if (p[k] > lo && p[k] < hi) at(p[k]);
  for (const p of b) if (p[k] > lo && p[k] < hi) at(p[k]);
  return g;
}

/** Rest of a body dropped at x with a given turn: down until it touches, then it rolls and slides while its centre of mass can still go down.
 * @param {Poly} body @param {{ poly: Poly, l: number, r: number, top: number }[]} pile highest first @param {number} half @param {number} x @param {number} deg @returns {Rest & { low: number } | null} */
function drop(body, pile, half, x, deg) {
  const mass = centre(body);
  const at = (/** @type {number} */ px, /** @type {number} */ a) => {
    const t = shift(turn(body, a), px, 0), [l, r] = ends(t, 0);
    if (l < -half || r > half) return null;
    const foot = ends(t, 1)[1];
    let y = -foot;
    for (const b of pile) {
      if (b.top - foot >= y) break;   // it and all the next ones lie lower than the body already does
      if (b.l < r && b.r > l) y = Math.min(y, gap(t, b.poly, 0));
    }
    return { x: px, y, deg: a, poly: t, low: y + turn([mass], a)[0][1] };
  };
  let best = at(x, deg);
  for (let s = 4; best && s > .2;) {
    let next = best;
    for (const [dx, da] of [[s, 0], [-s, 0], [0, 1.5 * s], [0, -1.5 * s], [s, 1.5 * s], [-s, -1.5 * s], [s, -1.5 * s], [-s, 1.5 * s]]) {
      const n = at(best.x + dx, best.deg + da);
      if (n && n.low > next.low + .01) next = n;
    }
    if (next === best) s /= 2; else best = next;
  }
  return best && { ...best, poly: shift(best.poly, 0, best.y) };
}

/** Where the next body comes to rest: the lowest of some random drops, away from the last one; null when nothing fits under the ceiling.
 * @param {Poly} body around the origin of its turn @param {Poly[]} pile @param {number} half half the width of the panel @param {number} ceiling height of the panel above the floor
 * @param {number | null} last x of the previous one @param {() => number} [random] @returns {Rest | null} */
export function settle(body, pile, half, ceiling, last, random = Math.random) {
  const [l, r] = ends(body, 0), from = -half - l, room = 2 * half - (r - l);
  const boxes = pile.map(poly => { const [a, b] = ends(poly, 0); return { poly, l: a, r: b, top: ends(poly, 1)[0] }; }).sort((a, b) => a.top - b.top);
  /** @type {Rest | null} */ let best = null;
  let cost = Infinity;
  for (let k = 0; k < TRIES; k++) {
    const x = pile.length ? from + random() * room : from + room * (.2 + .6 * random());
    const rest = room > 0 ? drop(body, boxes, half, x, (random() * 2 - 1) * 25) : null;
    if (!rest || ends(rest.poly, 1)[0] < -ceiling) continue;
    const c = -rest.low * 2 + (last === null ? 0 : Math.max(0, 40 - Math.abs(rest.x - last)) / 2) + random() * 8;
    if (c < cost) { cost = c; best = { x: rest.x, y: rest.y, deg: rest.deg, poly: rest.poly }; }
  }
  return best;
}

/** The free way to both sides of a resting body, from its place up to `height` above it. It opens slowly upwards, like a funnel.
 * @param {Poly} poly @param {Poly[]} pile @param {number} half @param {number} height @returns {Lane} */
export function lane(poly, pile, half, height) {
  const [l, r] = ends(poly, 0);
  /** @type {number[]} */ const left = [];
  /** @type {number[]} */ const right = [];
  for (let i = 0; i * LANE_STEP <= height + LANE_STEP; i++) {
    const a = shift(poly, 0, -i * LANE_STEP - .05);
    let lo = Math.min(0, -half - l), hi = Math.max(0, half - r);
    for (const b of pile) {
      const go = gap(a, b, 1), back = -gap(b, a, 1);   // the body meets b between these two shifts
      if (go === Infinity) continue;
      if (Math.abs(go) < Math.abs(back)) hi = Math.min(hi, Math.max(0, go)); else lo = Math.max(lo, Math.min(0, back));
    }
    left.push(i ? Math.max(lo, left[i - 1] - SLOPE * LANE_STEP) : lo);
    right.push(i ? Math.min(hi, right[i - 1] + SLOPE * LANE_STEP) : hi);
  }
  return { step: LANE_STEP, left, right };
}

/** @param {Lane} way @param {number} up px above the resting place @returns {[number, number]} */
export function room(way, up) {
  const n = way.left.length - 1, f = Math.max(0, Math.min(n, up / way.step)), i = Math.min(Math.max(0, n - 1), Math.floor(f)), t = f - i;
  return n < 1 ? [0, 0] : [way.left[i] + (way.left[i + 1] - way.left[i]) * t, way.right[i] + (way.right[i + 1] - way.right[i]) * t];
}
