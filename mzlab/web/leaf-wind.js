// @ts-check
// @ts-strict
// @ts-noany
// Empty-state leaf for the home file list (#fl-hint): one seasonal specimen,
// concave-up U-bowl flutter, vertical-axis 3D samara autorotation, directional pointer gusts, 0% idle CPU.

/** @typedef {{ dur: number, swings: number, amp: number, beta: number, thetaDeg: number, lag: number, rxMax: number, ryMax: number, settleDeg: number }} FlutterCfg */
/** @typedef {{ dur: number, turns: number, coneDeg: number, viewTiltDeg: number, settleDeg: number }} SamaraCfg */
/** @typedef {{ g: number, kPar: number, kPerp: number, cLift: number, cTorque: number, rotorLift: number, gustGain: number }} WindCfg */
/** @typedef {{ id: string, mode: "flutter" | "samara", origin: string, blade: string, veins: string, fall: FlutterCfg | SamaraCfg, wind: WindCfg }} LeafModel */
/** @typedef {{ sync: () => void, pause: () => void, replay: (kind?: string) => void, gust: () => void, state: () => { active: boolean, regime: string, kind: string, x: number, y: number, pile: number }, guests: string[], species: string[] }} LeafWindApi */

import { season, specimen, drawIndex } from "./leaf-guests.js";

import { magnet, position } from "./leaf-magnet.js";
import { tipSet, tipClear } from "./leaf-names.js";
import * as pile from "./leaf-pile.js";
import { room } from "./leaf-solid.js";
let input = /** @type {ReturnType<typeof magnet> | null} */ (null);
const SVG_NS = "http://www.w3.org/2000/svg";
const DROP_H = 100;     // px: the fall for which the times of the models are given
const REACH = 34;       // px: how far a drawing reaches from the point it turns about
const SETTLE_S = 0.38;
const SAMARA_N = 100;
const PUSH_RATE = 14;   // 1/s: how fast the object follows the pointer while it is near
const PUSH_SHARE = .45; // share of the pointer speed the object is dragged toward
const PUSH_MAX = 300;   // px/s cap on the speed a stroke can give

/** @type {LeafModel[]} */
const MODELS = [
  {
    id: "ginkgo", mode: "flutter", origin: "50% 50%",
    blade: "M19 24Q26 20 33 11Q41 2 47 6Q53 2 57 7Q63 6 63 12Q69 16 65 20Q58 20 49 24Q55 26 65 26Q69 32 63 35Q63 41 57 40Q53 45 47 42C37 45 30 29 19 24Z",
    veins: "M4 32Q12 25 19 24Q33 18 44 8M32 17Q48 8 54 9M19 24Q37 21 59 14M19 24Q37 28 59 30M19 24Q34 31 45 39M32 31Q43 36 56 37",
    fall: { dur: 3.35, swings: 3, amp: 52, beta: 0.92, thetaDeg: 28, lag: 0.25, rxMax: 34, ryMax: 20, settleDeg: 4 },
    wind: { g: 165, kPar: 1.05, kPerp: 5.4, cLift: 1.85, cTorque: 0.0046, rotorLift: 0, gustGain: 1.08 }
  },
  {
    id: "samara", mode: "samara", origin: "20% 56%",
    blade: "M5 26C5 19 13 17 20 21C33 17 54 14 68 18C71 19 70 26 62 31C49 36 32 34 20 29C13 33 5 32 5 26Z",
    veins: "M3 26H5M19 21C15 23 15 28 20 29M20 22Q43 17 66 19M24 24Q44 23 63 25M23 26Q40 30 57 31M35 25Q46 27 54 29",
    fall: { dur: 3.1, turns: 4, coneDeg: -15, viewTiltDeg: 24, settleDeg: 2.8 },
    wind: { g: 190, kPar: 1.35, kPerp: 4.8, cLift: 0, cTorque: 0, rotorLift: 0.22, gustGain: 1.12 }
  },
  {
    id: "beech", mode: "flutter", origin: "50% 50%",
    blade: "M18 24Q21 18 28 16Q35 11 42 13Q49 12 55 16Q61 20 69 22Q63 25 59 29Q51 34 45 33Q36 37 30 33Q22 31 18 24Z",
    veins: "M4 29C10 26 14 25 18 24C34 22 51 23 66 23M27 23.3Q34 17 41 13.5M36 22.8Q43 17.5 50 15M45 22.8Q51 19 57 17.5M29 23.5Q36 29 42 33.5M38 23.2Q45 28.5 51 32M47 23.2Q53 27 58 29",
    fall: { dur: 3.05, swings: 2, amp: 50, beta: 0.84, thetaDeg: 26, lag: 0.23, rxMax: 30, ryMax: 18, settleDeg: 3.5 },
    wind: { g: 178, kPar: 1, kPerp: 5.2, cLift: 1.75, cTorque: 0.0048, rotorLift: 0, gustGain: 1 }
  },
  {
    id: "oak", mode: "flutter", origin: "50% 50%",
    blade: "M15 24C17 19 21 14 25 15C28 15.5 28 19 30 18C32 16 34 8 40 8C44 8 44 14 46 14C48 14 50 9 55 10C59 11 58 17 60 18C64 17 69 19 69 23C69 27 64 29 60 28C58 30 59 36 55 37C50 38 48 33 46 33C44 33 44 40 39 40C34 40 32 32 30 30C28 29 28 33 24 33C20 33 17 28 15 24Z",
    veins: "M4 26Q10 24 15 24Q41 23 64 23M26 23.8Q26 19 25 16M38 23.4Q39 16 40 11M50 23.2Q52 17 55 13M26 24Q26 28 24 31M38 23.6Q39 31 39 37M50 23.4Q52 30 54 34",
    fall: { dur: 2.85, swings: 2, amp: 44, beta: 0.76, thetaDeg: 24, lag: 0.21, rxMax: 26, ryMax: 16, settleDeg: 3 },
    wind: { g: 192, kPar: 1.15, kPerp: 4.9, cLift: 1.62, cTorque: 0.0044, rotorLift: 0, gustGain: 0.92 }
  },
  {
    id: "maple", mode: "flutter", origin: "46% 50%",
    blade: "M19 24L13 20L12 14L18 15L22 18L24 9L28 10L33 3L36 10L41 9L40 18L53 14L52 19L69 24L52 29L53 34L40 30L41 39L36 38L33 45L28 38L24 39L22 30L18 33L12 34L13 28Z",
    veins: "M4 25Q12 24 19 24L62 24M39 24L49 17M39 24L49 31M19 24L32 7M19 24L32 41M19 24L14 16M19 24L14 32",
    fall: { dur: 3.5, swings: 3, amp: 54, beta: 0.94, thetaDeg: 30, lag: 0.26, rxMax: 36, ryMax: 22, settleDeg: 4.5 },
    wind: { g: 152, kPar: 1.1, kPerp: 5.8, cLift: 1.95, cTorque: 0.005, rotorLift: 0, gustGain: 1.22 }
  },
  {
    id: "birch", mode: "flutter", origin: "50% 50%",
    blade: "M19 24C14 16 22 7 35 9C48 11 58 18 68 24C58 30 48 37 35 39C22 41 14 32 19 24Z",
    veins: "M4 28Q11 25 19 24Q42 23.5 64 24M28 23.8Q35 16 41 12M38 23.7Q45 17 51 15M48 23.8Q54 19 58 18M28 24Q35 32 41 36M38 24Q45 31 51 33M48 24Q54 29 58 30",
    fall: { dur: 3.15, swings: 3, amp: 48, beta: 0.88, thetaDeg: 31, lag: 0.27, rxMax: 38, ryMax: 22, settleDeg: 4.2 },
    wind: { g: 168, kPar: 0.98, kPerp: 5.3, cLift: 1.82, cTorque: 0.0052, rotorLift: 0, gustGain: 1.16 }
  },
  {
    id: "olive", mode: "flutter", origin: "50% 50%",
    blade: "M13 24C31 10 50 21 70 21C54 32 31 35 13 24Z",
    veins: "M3 26.5Q8 24.5 13 24Q40 25 66 22M27 23.3Q35 19.5 41 18M41 22.9Q49 20 54 19M29 23.7Q37 28 43 29.5M43 23.5Q51 27 56 28",
    fall: { dur: 2.95, swings: 2, amp: 56, beta: 0.86, thetaDeg: 27, lag: 0.24, rxMax: 32, ryMax: 20, settleDeg: 3.8 },
    wind: { g: 174, kPar: 0.82, kPerp: 5.1, cLift: 2.05, cTorque: 0.0046, rotorLift: 0, gustGain: 1.1 }
  }
];

// Twenty generated drawings per season; the winged seeds (seed-8 and up) keep the samara aerodynamics.
const families = ["snow", "flower", "seed", "leaf"].map((name, family) => {
  return Array.from({length:20}, (_,i) => name+"-"+i);
});
const guests = families.flat().filter(id => !MODELS.some(m => m.id === id));

/** @param {string} id @returns {LeafModel} */
function modelFor(id) {
  const existing = MODELS.find(m => m.id === id);
  if (existing) return existing;
  const family = families.findIndex(ids => ids.includes(id));
  const i = Number(id.split("-")[1]);
  const art = specimen(family,i);
  if (family === 2 && i >= 8) return { ...MODELS[1], ...art, id, origin:i < 14 ? "22% 68%" : "50% 70%" };
  // Plates drift, petals bank, pappus seeds float and leaves tumble.
  const [dur,amp,tilt,gravity] = [[4.1,24,14,146],[3.1,39,34,170],[4.4,46,16,138],[3.3,53,30,160]][family];
  const base = MODELS[2];
  return { ...base, ...art, id, wind:{...base.wind, g:gravity},
    fall:{dur:dur+.09*(i%4), swings:family === 3 ? 3 : 2, amp, beta:family===3 ? .82 : .24,
      thetaDeg:tilt, lag:.24, rxMax:tilt, ryMax:tilt*.75, settleDeg:tilt/10} };
}

const sim = {
  /** @type {HTMLElement | null} */ hint: null,
  /** @type {SVGSVGElement | null} */ svg: null,
  /** @type {HTMLSpanElement | null} */ sh: null,
  model: MODELS[2],
  mounted: false,
  wasVisible: false,
  active: false,
  regime: /** @type {"idle" | "fall" | "wind"} */ ("idle"),
  raf: 0,
  lastMs: 0,
  fallElapsed: 0,
  fallT: 3.05,
  fallSide: 1,
  x: 0, y: 0, vx: 0, vy: 0,
  angle: 0, omega: 0,
  rx: 0, ry: 0, vrx: 0, vry: 0,
  vspin: 0,
  /** @type {number | null} */ samaraTarget: null,
  px: 0, opacity: 1,
  rest: 0, floor: true,   // px: where it rests against its frame, from its real shape; true on the floor, where it has a shadow
  drop: DROP_H, ceil: DROP_H, tilt: 0, timer: 0,   // height of the fall and highest push; degrees it lies turned; timer of the next drop
  /** @type {import("./leaf-solid.js").Lane | null} */ way: null,   // the free way down between the others
  /** @type {pile.Landed[]} */ landed: [], /** @type {number | null} */ lastX: null,
};

const clamp = (/** @type {number} */ v, /** @type {number} */ lo, /** @type {number} */ hi) => Math.max(lo, Math.min(hi, v));
const smoothstep = (/** @type {number} */ e0, /** @type {number} */ e1, /** @type {number} */ x) => {
  const t = clamp((x - e0) / (e1 - e0), 0, 1);
  return t * t * (3 - 2 * t);
};

// Monotonic rotor-spin LUT so the maple samara spins smoothly and lands without reversing.
const SAMARA_LUT = (() => {
  const vals = [0];
  let acc = 0;
  for (let i = 1; i <= SAMARA_N; i++) {
    const u = i / SAMARA_N;
    acc += smoothstep(0, 0.14, u) * (1 - smoothstep(0.76, 1, u));
    vals.push(acc);
  }
  return vals.map(v => v / (acc || 1));
})();

const samaraSpin = (/** @type {number} */ u) => {
  const c = clamp(u, 0, 1) * SAMARA_N;
  const i = Math.min(SAMARA_N - 1, Math.floor(c));
  const f = c - i;
  return SAMARA_LUT[i] * (1 - f) + SAMARA_LUT[i + 1] * f;
};

const isVisible = () => !!(sim.hint && !sim.hint.hidden && sim.hint.offsetParent !== null && !document.hidden);
/** Free space to the left (negative) and to the right at the height of the object. @returns {[number, number]} */
const free = () => sim.way ? room(sim.way, -sim.y) : [-60, 60];
/** Bends v softly so that it never passes the limit. @param {number} v @param {number} lim */
const soft = (v, lim) => lim > .01 ? lim * Math.tanh(v / lim) : 0;
const stack = pile.createPile(sim, { visible: isVisible, fall: () => fall(), replay: () => replay(), position: () => position(sim) });
/** Swap SVG path data via createElementNS and keep the 72x48 viewBox constant. False when the drawing finds no place in the pile. @param {LeafModel} m @returns {boolean} */
function applyModel(m, still = false) {
  sim.model = m; sim.x = 0;
  tipClear(sim.svg);
  if (!sim.svg || !sim.hint) return true;
  sim.svg.style.transformOrigin = m.origin;
  sim.hint.dataset.leafKind = m.id;
  const lf = document.createElementNS(SVG_NS, "path");
  lf.setAttribute("class", "lf");
  lf.setAttribute("d", m.blade);
  const vn = document.createElementNS(SVG_NS, "path");
  vn.setAttribute("d", m.veins);
  vn.style.cssText = "stroke-width:1.5;opacity:.78";
  const shade = lf.cloneNode();
  sim.svg.replaceChildren(lf, vn);
  const placed = stack.place(still);
  if (shade instanceof SVGPathElement && !m.id.startsWith("snow-")) {
    shade.removeAttribute("class");
    shade.style.cssText = "stroke:none;fill:var(--accent);opacity:.14;clip-path:polygon(0 53%,100% 47%,100% 100%,0 100%)";
    sim.svg.insertBefore(shade, vn);
  }
  return placed;
}

/** @param {string} [kind] */
function pickModel(kind) {
  if (kind && families.some(ids => ids.includes(kind))) return modelFor(kind);
  const family = season(new Date().getMonth());
  const ids = families[family];
  // A different drawing from every one in the pile (a short pile cannot use up the 20 of a season).
  for (let k = 0; ; k++) {
    const id = ids[drawIndex(family, ids.indexOf(sim.model.id))];
    if (k > 24 || !sim.landed.some(it => it.id === id)) return modelFor(id);
  }
}

function renderLeaf() {
  if (!sim.svg) return;
  if (sim.regime === "idle") {
    sim.svg.style.transform = sim.x || sim.rest || sim.tilt ? `translate3d(${sim.x}px,${sim.rest}px,0) rotate(${sim.tilt}deg)` : "";
    sim.svg.style.opacity = "";
    if (sim.sh) { sim.sh.style.opacity = sim.floor ? "0.12" : "0"; sim.sh.style.transform = `translate3d(${sim.x.toFixed(2)}px,0,0) scale(1.1,1)`; }   // the shadow stays under the landed object, at its widest
    return;
  }
  const rz = ((sim.angle * 180) / Math.PI + sim.tilt).toFixed(2);   // it falls already turned the way it will lie
  sim.svg.style.transform =
    `perspective(420px) translate3d(${sim.x.toFixed(2)}px,${(sim.y + sim.rest).toFixed(2)}px,0) ` +
    `rotateZ(${rz}deg) rotateX(${sim.rx.toFixed(2)}deg) rotateY(${sim.ry.toFixed(2)}deg)`;
  sim.svg.style.opacity = sim.opacity.toFixed(3);
  if (sim.sh) {
    const hr = clamp(-sim.y / sim.drop, 0, 1.3);
    const op = !sim.floor ? 0 : sim.opacity * 0.12 * (1 - 0.68 * clamp(hr, 0, 1));
    const near = 1 - clamp(hr, 0, 1);   // 0 high up, 1 on the floor: the shadow grows a little as the object comes down
    const sx = 0.8 + 0.3 * near;
    const sy = 0.75 + 0.25 * near;
    sim.sh.style.opacity = op.toFixed(3);
    sim.sh.style.transform = `translate3d(${sim.x.toFixed(2)}px,0,0) scale(${sx.toFixed(3)},${sy.toFixed(3)})`;
  }
}

function settleNow() {
  if (sim.raf) { FRAME.cancel(sim.raf); sim.raf = 0; }
  sim.active = false;
  sim.regime = "idle";
  sim.x = 0;
  sim.y = 0; sim.vx = 0; sim.vy = 0;
  sim.angle = 0; sim.omega = 0;
  sim.rx = 0; sim.vrx = 0; sim.vry = 0; sim.vspin = 0;
  sim.ry = sim.model.mode === "samara" ? Math.round(sim.ry / 360) * 360 : 0;
  sim.samaraTarget = null;
  sim.opacity = 1;
  renderLeaf();
  tipSet(sim.svg, sim.model.id);
}

/** @param {number} dt */
function stepFall(dt) {
  const prevX = sim.x, prevY = sim.y, prevA = sim.angle, prevRy = sim.ry;
  sim.fallElapsed += dt;
  sim.opacity = Math.min(1, sim.fallElapsed / 0.25);
  const s = sim.fallSide;
  if (sim.fallElapsed <= sim.fallT) {
    const u = clamp(sim.fallElapsed / sim.fallT, 0, 1);
    if (sim.model.mode === "samara") {
      const f = /** @type {SamaraCfg} */ (sim.model.fall);
      const sp = samaraSpin(u), spinDeg = 360 * f.turns * sp;
      const airIn = smoothstep(0, 0.14, u), airOut = 1 - smoothstep(0.76, 1, u);
      const dropU = clamp(u + 0.07 * Math.sin(Math.PI * u), 0, 1);
      sim.y = -sim.drop * Math.pow(1 - dropU, 1.15);
      sim.x = s * 7 * Math.pow(1 - u, 1.25) + 4 * Math.pow(1 - u, 1.1) * Math.sin((spinDeg * Math.PI) / 180) * airIn;
      sim.angle = ((f.coneDeg * Math.PI) / 180) * airIn * airOut;
      sim.rx = f.viewTiltDeg * Math.sin(Math.PI * Math.pow(u, 0.7)) * airOut + 8 * airIn * airOut;
      sim.ry = spinDeg;
    } else {
      const f = /** @type {FlutterCfg} */ (sim.model.fall);
      const omega = (f.swings + 0.5) * Math.PI, phase = omega * u + .24 * Math.sin(2 * Math.PI * u) * s;
      sim.x = s * f.amp * Math.pow(1 - u, 1.08) * Math.cos(phase);
      const baseY = -sim.drop * Math.pow(1 - u, 1.08);
      const bowl = 23 * f.beta * Math.pow(1 - u, 1.06) * smoothstep(0, 0.14, u);
      const cup = Math.sin(phase - 0.2);
      sim.y = Math.min(0, baseY + bowl * (cup * cup - 0.35));
      sim.angle = ((-s * f.thetaDeg * Math.pow(1 - u, 0.88) * Math.cos(phase - f.lag)) * Math.PI) / 180;
      const bank = Math.pow(1 - u, 1.12);
      sim.rx = f.rxMax * bank * (0.65 * Math.sin(phase) + 0.35 * Math.sin(2 * phase - 0.5));
      sim.ry = s * f.ryMax * bank * Math.sin(phase - 0.35);
    }
    // Solid neighbours and walls: the sway fits the free lane, and the object turns only as far as the space around it allows.
    const [l, r] = free();
    sim.x += clamp((l + r) / 2, -24, 24) * Math.min(1, 2 * (1 - u));
    sim.x = sim.x < 0 ? -soft(-sim.x, -l) : soft(sim.x, r);
    sim.angle = soft(sim.angle, Math.min(r - sim.x, sim.x - l) / REACH);
  } else {
    const tau = sim.fallElapsed - sim.fallT;
    sim.x = 0; sim.y = 0;
    sim.angle = ((s * (sim.landed.length ? .3 : 1) * sim.model.fall.settleDeg * Math.exp(-9 * tau) * Math.sin(14 * tau)) * Math.PI) / 180;
    sim.rx *= Math.exp(-12 * dt);
    if (sim.model.mode === "samara") sim.ry = 360 * /** @type {SamaraCfg} */ (sim.model.fall).turns;
    else sim.ry *= Math.exp(-12 * dt);
  }
  if (dt > 0.0005) {
    sim.vx = (sim.x - prevX) / dt; sim.vy = (sim.y - prevY) / dt; sim.omega = (sim.angle - prevA) / dt;
    if (sim.model.mode === "samara") sim.vspin = Math.max(0, (sim.ry - prevRy) / dt);
  }
}

/** @param {number} dt */
function stepSamaraWind(dt) {
  const w = sim.model.wind, gf = clamp((sim.y + 14) / 14, 0, 1), inAir = sim.y < -1.2 || sim.vy < -2;
  if (inAir && sim.y < -18) {
    sim.samaraTarget = null;
    sim.vspin += (Math.max(430 * clamp(-sim.y / 32, 0, 1), sim.vspin) - sim.vspin) * 2.2 * dt;
    sim.ry += sim.vspin * dt;
  } else {
    if (sim.samaraTarget === null) {
      sim.samaraTarget = Math.ceil(sim.ry / 360) * 360;
      if (sim.y < -1.2 && sim.samaraTarget - sim.ry < 45) sim.samaraTarget += 360;
    }
    sim.vspin = clamp((sim.samaraTarget - sim.ry) * (inAir ? 5.2 : 7), 0, 520);
    sim.ry += sim.vspin * dt;
  }
  const air = clamp(-sim.y / 20, 0, 1);
  const ay = w.g - w.rotorLift * Math.abs(sim.vspin) * (0.35 + 0.65 * air) - (w.kPerp * 0.55 + gf * 8) * sim.vy;
  const ax = -w.kPar * (1 + gf * 6) * sim.vx + (inAir ? -1.45 * sim.x : 0);
  sim.vx += ax * dt; sim.vy += ay * dt; sim.x += sim.vx * dt; sim.y += sim.vy * dt;
  if (!inAir) { sim.vx *= Math.exp(-9 * dt); sim.x *= Math.exp(-4.5 * dt); }
  const tA = inAir ? ((-14 * Math.PI) / 180) * clamp(sim.vspin / 360, 0, 1) * air : 0;
  sim.omega += ((tA - sim.angle) * 28 - sim.omega * 6.5) * dt;
  sim.angle += sim.omega * dt;
  const tRx = inAir ? 22 * air * clamp(sim.vspin / 360, 0, 1.1) : 0;
  sim.vrx += ((tRx - sim.rx) * 36 - sim.vrx * 7.2) * dt;
  sim.rx += sim.vrx * dt;
}

/** @param {number} dt */
function stepFlutterWind(dt) {
  const w = sim.model.wind, gf = clamp((sim.y + 14) / 14, 0, 1), inAir = sim.y < -1.2 || sim.vy < -2;
  const c = Math.cos(sim.angle), s = Math.sin(sim.angle);
  const vPar = sim.vx * c + sim.vy * s, vPerp = -sim.vx * s + sim.vy * c, sp = Math.hypot(sim.vx, sim.vy);
  const fPar = -w.kPar * (1 + 0.006 * Math.abs(vPar)) * vPar, fPerp = -w.kPerp * (1 + 0.012 * Math.abs(vPerp)) * vPerp;
  let ax = fPar * c - fPerp * s, ay = fPar * s + fPerp * c + w.g;
  if (sp > 3 && inAir) {
    const lift = (w.cLift * vPar * vPerp) / (sp + 18);
    ax += (sim.vy / sp) * lift; ay += (-sim.vx / sp) * lift;
  }
  if (inAir) {
    ax -= 1.35 * sim.x;
    if (sim.vy > 0) ax -= clamp((sim.x * sim.vy) / Math.max(-sim.y, 18), -52, 52) * 0.45;
  } else { ax -= 9.5 * sim.vx; ay -= 10 * sim.vy; }
  const aAlpha = -w.cTorque * vPar * vPerp * (1 - 0.7 * gf) - (2.8 + gf * 16) * sim.angle - (2.1 + gf * 4.8) * sim.omega;
  sim.vx += ax * dt; sim.vy += ay * dt; sim.x += sim.vx * dt; sim.y += sim.vy * dt;
  if (!inAir && Math.abs(sim.vx) < 28) sim.x *= Math.exp(-4.5 * dt);
  sim.omega += aAlpha * dt; sim.angle = clamp(sim.angle + sim.omega * dt, -0.68, 0.68);
  const tRx = inAir ? clamp(sim.vx * 0.24, -36, 36) : 0, tRy = inAir ? clamp(-sim.angle * 36, -28, 28) : 0;
  sim.vrx += ((tRx - sim.rx) * 44 - sim.vrx * 7.2) * dt; sim.vry += ((tRy - sim.ry) * 44 - sim.vry * 7.2) * dt;
  sim.rx += sim.vrx * dt; sim.ry += sim.vry * dt;
}

/** @param {number} dt */
function stepWind(dt) {
  sim.opacity = 1;
  if (sim.model.mode === "samara") stepSamaraWind(dt);
  else stepFlutterWind(dt);
  if (sim.y < -sim.ceil && sim.vy < 0) { sim.y = -sim.ceil; sim.vy *= -0.15; }
  if (sim.y > 0) { sim.y = 0; if (sim.vy > 0) sim.vy = 0; }
  // The lane narrows on the way down, so the object slides along its neighbours into its place.
  const [l, r] = free();
  if (sim.x > r) { sim.x = r; if (sim.vx > 0) sim.vx *= -0.2; }
  else if (sim.x < l) { sim.x = l; if (sim.vx < 0) sim.vx *= -0.2; }
  const turn = Math.max(.02, Math.min(r - sim.x, sim.x - l) / REACH);
  if (Math.abs(sim.angle) > turn) { sim.angle = clamp(sim.angle, -turn, turn); sim.omega *= .5; }
}

function isWindSettled() {
  const sp = Math.hypot(sim.vx, sim.vy);
  if (Math.abs(sim.y) >= 0.35 || Math.abs(sim.x) >= 0.35 || sp >= 1.2 || Math.abs(sim.rx) >= 0.6) return false;
  if (sim.model.mode === "samara") {
    const mod = ((sim.ry % 360) + 540) % 360 - 180;
    return Math.abs(sim.vspin) < 3 && Math.abs(mod) < 1.2 && Math.abs(sim.angle) < 0.015;
  }
  return Math.abs(sim.angle) < 0.01 && Math.abs(sim.omega) < 0.03 && Math.abs(sim.ry) < 0.6;
}

function startLoop() {
  if (FRAME.calm() || !isVisible()) { settleNow(); return; }
  if (sim.active || sim.svg?.style.visibility === "hidden") return;   // hidden: the pile is fading out
  tipClear(sim.svg);
  clearTimeout(sim.timer); sim.timer = 0;
  sim.active = true;
  sim.lastMs = performance.now();
  const tick = (/** @type {number} */ ms) => {
    if (!sim.active) return;
    if (FRAME.calm() || !isVisible()) { settleNow(); return; }
    const dt = Math.min(Math.max(0.001, (ms - sim.lastMs) / 1000), 0.033);
    sim.lastMs = ms;
    if (sim.regime === "fall") {
      stepFall(dt);
      renderLeaf();
      if (sim.fallElapsed >= sim.fallT + SETTLE_S) { settleNow(); stack.after(); return; }
    } else {
      stepWind(dt / 2);
      stepWind(dt / 2);
      renderLeaf();
      if (isWindSettled()) { settleNow(); stack.after(); return; }
    }
    sim.raf = FRAME.next(tick);
  };
  sim.raf = FRAME.next(tick);
}

/** @param {number} dx @param {number} dy @param {number} rx @param {number} ry @param {number} dts */
function stroke(dx, dy, rx, ry, dts) {
  const distance = Math.hypot(dx, dy), speed = distance / dts;
  if (speed < 40) return;
  // The object is dragged toward a share of the pointer velocity: the push grows with the pointer speed
  // and not with the event rate (couple scales with dt). The cap keeps a fast flick inside the panel.
  const near = 1 - smoothstep(14, 70, Math.hypot(rx, ry));
  const couple = clamp(near * smoothstep(40, 160, speed) * dts * PUSH_RATE * sim.model.wind.gustGain, 0, .6);
  if (couple < .01) return;
  sim.regime = "wind";
  const ux = dx / distance, uy = dy / distance, v = Math.min(speed, 1400) * PUSH_SHARE;
  sim.vx += (clamp(ux * v, -PUSH_MAX, PUSH_MAX) - sim.vx) * couple;
  const up = clamp((uy - 1.4 * Math.abs(ux)) * v * .6, -PUSH_MAX, PUSH_MAX);
  sim.vy += (Math.max(up, -260) - sim.vy) * couple;
  if (sim.model.mode === "samara") { sim.vspin = Math.min(620, sim.vspin + v * couple * 3); sim.samaraTarget = null; }
  else sim.omega = clamp(sim.omega + (ux + (rx * uy - ry * ux) / 32) * v * couple * .02, -4, 4);
  startLoop();
}

/** Starts again from an empty floor. @param {string} [kind] */
function replay(kind) {
  if (!mount()) return;
  stack.empty();
  if (!fall(kind)) settleNow();   // a panel too narrow for the drawing
}

/** False when the pile has no place left for the drawing. @param {string} [kind] */
function fall(kind) {
  input?.reset(); input?.sync();
  if (!applyModel(pickModel(kind))) return false;
  if (FRAME.calm() || !isVisible()) { settleNow(); return true; }
  sim.regime = "fall";
  sim.fallElapsed = 0; sim.fallT = sim.model.fall.dur * (0.95 + Math.random() * 0.1) * clamp(Math.sqrt(sim.drop / DROP_H), .7, 1.3);
  sim.fallSide = Math.random() < 0.5 ? -1 : 1;
  sim.vx = 0; sim.vy = 0; sim.omega = 0; sim.vrx = 0; sim.vry = 0; sim.vspin = 0; sim.samaraTarget = null;
  sim.ry = 0;
  stepFall(0.001);
  sim.vx = sim.vy = sim.omega = sim.vspin = 0;
  renderLeaf(); startLoop();
  return true;
}

/** @param {MouseEvent} [ev] */
function gust(ev) {
  if (!mount() || FRAME.calm() || !isVisible() || !sim.svg) return;
  const r = sim.svg.getBoundingClientRect();
  const dx = ev ? r.left + r.width / 2 - ev.clientX : 0;
  // Keep the hollow centers tappable without counting the empty corners of the SVG.
  if (ev && ev.target === sim.svg && Math.hypot(dx / r.width, (r.top + r.height / 2 - ev.clientY) / r.height) > .5) return;
  sim.regime = "wind"; sim.samaraTarget = null; input?.reset();
  const dir = ev ? clamp(dx / 24, -1, 1) : Math.random() > .5 ? 1 : -1;
  const gain = sim.model.wind.gustGain;
  sim.vx = sim.vx * .35 + dir * 75 * gain;
  sim.vy = -245 * gain;
  if (sim.model.mode === "samara") {
    sim.vspin = 520; sim.vrx = 100;
  } else sim.omega = -dir * 3.5;
  startLoop();
}

function mount() {
  if (sim.mounted) return true;
  const hint = document.getElementById("fl-hint");
  const svg = /** @type {SVGSVGElement | null} */ (hint && hint.querySelector("svg.leaf"));
  if (!hint || !svg) return false;
  sim.hint = hint;
  sim.svg = svg;
  const sh = document.createElement("span");
  sh.className = "leaf-sh";
  sh.setAttribute("aria-hidden", "true");
  hint.insertBefore(sh, svg);
  sim.sh = sh;
  hint.dataset.leafLive = "1";
  input = magnet(hint, svg, sim, { live: isVisible, wake: startLoop, settle: settleNow, tap: gust, stroke });
  FRAME.ro(hint, stack.resized);
  sim.mounted = true;
  return true;
}

function pause() {
  sim.wasVisible = false;
  if (sim.mounted) stack.empty();
  input?.pause();
  if (sim.mounted) settleNow();
}

function sync() {
  if (!mount()) return;
  const vis = isVisible();
  if (!vis) { pause(); return; }
  input?.sync();
  if (sim.wasVisible) return;
  sim.wasVisible = true;
  if (FRAME.calm()) {
    stack.empty();
    // Match the season without consuming a draw or shifting the static first paint.
    applyModel(modelFor(families[season(new Date().getMonth())][0]), true);
    settleNow();
    return;
  }
  replay();
}

/** @type {LeafWindApi} */
const api = {
  sync,
  pause,
  replay,
  gust,
  state: () => ({ active: sim.active, regime: sim.regime, kind: sim.model.id, x: sim.x, y: sim.y, pile: sim.landed.length }),
  guests,
  species: MODELS.map(m => m.id)
};

if (typeof window !== "undefined") {
  (/** @type {{ LEAFWIND?: LeafWindApi }} */ (/** @type {unknown} */ (window))).LEAFWIND = api;
}

export { sync, pause, replay, gust };
export const species = api.species;
export const state = api.state;
