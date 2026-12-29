// @ts-check
// Orthographic view of the signed field and the conformer, in the same angstrom frame.
import { ramp, scaleOf, scaleBar, highest, nameValue, placeValues } from "./disegno-fukui-map.js";
import { surface } from "./disegno-fukui-volume.js";

/** @typedef {import("./disegno-fukui-map.js").View} View */
/** @typedef {import("./disegno-fukui-map.js").Index} Index */
/** @typedef {{x:number,y:number,z:number}} Point */
const colour = (/** @type {number} */ t) => `rgb(${ramp(t).join(",")})`;
const escapeXml = (/** @type {string} */ s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
const initial = () => ({ yaw: 0, pitch: 0, magnification: 1 });
const camera = initial();
export function resetCamera() { Object.assign(camera, initial()); }

/** @param {HTMLElement} pic @param {() => void} draw */
export function controls(pic, draw) {
  const move = (dx = 0, dy = 0, factor = 1) => {
    camera.yaw += dx;
    camera.pitch += dy;
    camera.magnification = Math.min(4, Math.max(0.5, camera.magnification * factor));
    draw();
  };
  const reset = () => { resetCamera(); draw(); };
  const actions = new Map([
    ["ArrowLeft", () => move(-0.2)], ["ArrowRight", () => move(0.2)],
    ["ArrowUp", () => move(0, -0.2)], ["ArrowDown", () => move(0, 0.2)],
    ["+", () => move(0, 0, 1.2)], ["-", () => move(0, 0, 1 / 1.2)], ["Home", reset]
  ]);
  pic.addEventListener("keydown", e => {
    const act = actions.get(e.key);
    if (!act || pic.tabIndex < 0 || e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault(); e.stopPropagation(); act();
  });
  let x = 0, y = 0, frame = 0;
  pic.addEventListener("pointerdown", e => {
    if (pic.tabIndex < 0 || !e.isPrimary || e.button !== 0) return;
    x = e.clientX; y = e.clientY;
    pic.setPointerCapture(e.pointerId);
  });
  pic.addEventListener("pointermove", e => {
    if (pic.tabIndex < 0 || !e.isPrimary || !pic.hasPointerCapture(e.pointerId)) return;
    camera.yaw += (e.clientX - x) * 0.015;
    camera.pitch += (e.clientY - y) * 0.015;
    if (!frame) frame = FRAME.next(() => { frame = 0; draw(); });
    x = e.clientX; y = e.clientY;
  });
  return { reset, zoomIn: actions.get("+"), zoomOut: actions.get("-") };
}

const WIDE = 480, TALL = 408;
/** Keep the centre and scale fixed as the user rotates or changes index: the sphere around the heavy atoms fills the picture. @param {View} v */
function projection(v) {
  const heavy = v.atoms.filter(a => a.el !== "H"), all = heavy.length ? heavy : v.atoms;
  const centre = (/** @type {keyof Point} */ k) => (minOf(all.map(a => a[k])) + maxOf(all.map(a => a[k]))) / 2;
  const cx = centre("x"), cy = centre("y"), cz = centre("z");
  const radius = Math.max(3.4, maxOf(all.map(a => Math.hypot(a.x-cx,a.y-cy,a.z-cz))) + 1.3);
  const k = Math.min(218 / radius, 54) * camera.magnification;
  const c = Math.cos(camera.yaw), s = Math.sin(camera.yaw), u = Math.cos(camera.pitch), t = Math.sin(camera.pitch);
  return (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ z) => {
    x -= cx; y -= cy; z -= cz;
    const depth = c*z - s*x;
    return { x: WIDE/2 + k*(c*x + s*z), y: TALL/2 - k*(u*y - t*depth), z: k*(t*y + u*depth), k };
  };
}

/** Hydrogens on carbon: more than half of the atoms, never among the sites. @param {View} v */
function plainHydrogens(v) {
  if (v.atoms.length < 6) return new Set();
  const lone = (/** @type {number} */ i, /** @type {number} */ j) => (v.atoms[i].el === "H" && v.atoms[j].el === "C" ? [i] : []);
  return new Set(v.bonds.flatMap(([i,j]) => [...lone(i,j), ...lone(j,i)]));
}

/** @type {WeakMap<Float32Array, Float32Array>} */
const kept = new WeakMap();
/** The faces that are not on a hydrogen left out: its cloud would float with no atom in it. @param {Float32Array} mesh @param {View} v */
function onShown(mesh, v) {
  const old = kept.get(mesh), out = plainHydrogens(v);
  if (old || !out.size) return old || mesh;
  const next = new Float32Array(mesh.length); let n = 0;
  for (let i = 0; i < mesh.length; i += 9) {
    let best = Infinity, on = 0;
    for (const a of v.atoms) {
      const d = (a.x-mesh[i])**2 + (a.y-mesh[i+1])**2 + (a.z-mesh[i+2])**2;
      if (d < best) { best = d; on = a.i; }
    }
    if (!out.has(on)) { next.set(mesh.subarray(i, i+9), n); n += 9; }
  }
  const part = next.slice(0, n);
  kept.set(mesh, part);
  return part;
}

/** Shade each face by its normal. Batch neighbouring depths and shades into paths to limit DOM work.
 * @param {Float32Array} mesh @param {number} sign @param {ReturnType<typeof projection>} project
 * @param {Map<number,string[]>} layers */
function faces(mesh, sign, project, layers) {
  const point = (i = 0) => project(mesh[i],mesh[i+1],mesh[i+2]);
  const xy = (/** @type {Point} */ p) => p.x.toFixed(1) + " " + p.y.toFixed(1);
  for (let i = 0; i < mesh.length; i += 9) {
    const a = point(i), b = point(i+3), c = point(i+6);
    const x = b.x-a.x, y = b.y-a.y, z = b.z-a.z;
    const X = c.x-a.x, Y = c.y-a.y, Z = c.z-a.z;
    const nx = y*Z-z*Y, ny = z*X-x*Z, nz = x*Y-y*X;
    if (!nz) continue;
    const light = Math.abs(0.4*nx + 0.5*ny + 0.76*nz) / Math.hypot(nx,ny,nz);
    const shade = Math.round(7 * light);
    const key = Math.floor((a.z+b.z+c.z)/24)*16 + (sign > 0 ? 8 : 0) + shade;
    if (!layers.has(key)) layers.set(key, []);
    layers.get(key)?.push("M" + xy(a) + "L" + xy(nz > 0 ? b : c) + " " + xy(nz > 0 ? c : b) + "Z");
  }
}

/** Balls and sticks: the colour and size of a ball are the value of its atom, as in the 2D view; the far side fades. Only the three highest atoms carry a label,
 * and the hydrogens on carbon are left out.
 * @param {View} v @param {Index} index @param {ReturnType<typeof projection>} project */
function molecule(v, index, project) {
  const S = scaleOf(v, "atoms", index), n1 = (/** @type {number} */ x) => +x.toFixed(1);
  const points = v.atoms.map(a => ({...project(a.x,a.y,a.z), a})).sort((p,q) => p.a.i-q.a.i);
  const plain = plainHydrogens(v);
  const near = minOf(points.map(p => p.z)), deep = Math.max(1, maxOf(points.map(p => p.z)) - near);
  const ink = (/** @type {number} */ z) => { const f = 1 - (z-near)/deep; return `rgb(${[40,51,66].map(c => Math.round(c + (165-c)*f*0.75)).join(",")})`; };
  const hetero = (/** @type {string} */ el) => el !== "C" && el !== "H";
  const k = points[0].k, letter = Math.max(13, Math.min(22, k * 0.5));
  const size = (/** @type {View["atoms"][number]} */ a) => a.el === "H" ? k * 0.09
    : Math.max(hetero(a.el) ? letter * 0.68 : 0, k * (0.14 + 0.3 * Math.sqrt(Math.abs(a[index]) / S.top)));
  const parts = v.bonds.filter(([i,j]) => !plain.has(i) && !plain.has(j)).map(([i,j]) => {
    const a = points[i], b = points[j], z = (a.z+b.z)/2, thin = a.a.el === "H" || b.a.el === "H";
    return { z, svg:`<line x1="${n1(a.x)}" y1="${n1(a.y)}" x2="${n1(b.x)}" y2="${n1(b.y)}" stroke="${ink(z)}" stroke-width="${n1(k * (thin ? 0.05 : 0.12))}" stroke-linecap="round"/>` };
  });
  for (const {x,y,z,a} of points) {
    if (plain.has(a.i)) continue;
    const h = a.el === "H", t = a[index] / S.top;
    const text = hetero(a.el) ? `<text x="${n1(x)}" y="${n1(y + letter*0.35)}" font-size="${n1(letter)}" font-weight="700" pointer-events="none"${t > 0.6 ? ' fill="#fff"' : ""}>${escapeXml(a.el)}</text>` : "";
    parts.push({z:z+0.01,svg:`<circle cx="${n1(x)}" cy="${n1(y)}" r="${n1(size(a))}" fill="${h ? "#fff" : colour(t)}" stroke="${ink(z)}" stroke-width="1.5"><title>${escapeXml(nameValue(a, index, 3))}</title></circle>${text}`});
  }
  const top = highest(v, index).filter(a => a[index] > 0), ids = new Set(top.map(a => a.i)), fs = 21;
  const discs = [...top.map(a => ({ x: points[a.i].x, y: points[a.i].y, r: size(a), t: nameValue(a, index, 2) })),
    ...points.filter(p => p.a.el !== "H" && !ids.has(p.a.i)).map(p => ({ x: p.x, y: p.y, r: size(p.a), t: "" }))];
  const lines = v.bonds.filter(([i,j]) => points[i].a.el !== "H" && points[j].a.el !== "H").map(([i,j]) => [points[i].x, points[i].y, points[j].x, points[j].y]);
  const labels = placeValues(discs, lines, WIDE, TALL, fs, 6).map((p, i) => p
    ? (p.lead ? `<line x1="${n1(discs[i].x)}" y1="${n1(discs[i].y)}" x2="${n1(p.lead[0])}" y2="${n1(p.lead[1])}" stroke="#7b8696" stroke-width="1.4"/>` : "") + `<text x="${n1(p.x)}" y="${n1(p.y + fs*0.35)}" font-size="${fs}" font-weight="700" stroke="#fff" stroke-width="5" stroke-linejoin="round" paint-order="stroke" pointer-events="none">${escapeXml(discs[i].t)}</text>` : "").join("");
  return parts.sort((a,b) => a.z-b.z).map(p => p.svg).join("") + labels;
}

/** @param {View} v @param {Index} index @param {string} label @param {string} [note] an exported picture: title, scale of the atoms and method */
export function volumeSvg(v, index, label, note = "") {
  const mesh = surface(v, index);
  if (!mesh) return "";
  const project = projection(v), layers = new Map();
  const negative = onShown(mesh.negative, v);
  faces(negative, -1, project, layers);
  faces(onShown(mesh.positive, v), 1, project, layers);
  const paths = [...layers.keys()].sort((a,b) => a-b).map(k => {
    const n = k & 15, fill = colour((n < 8 ? -1 : 1) * (0.72 - (n % 8)*0.06));
    return `<path d="${layers.get(k).join("")}" fill="${fill}" stroke="${fill}" stroke-width=".6"/>`;
  }).join("");
  const notes = note.split("\n"), level = Number(mesh.level.toPrecision(2)), over = note ? 34 : 0, height = TALL + 32 + over + (note ? 60 + 14 * notes.length : 0);
  const key = (/** @type {number} */ x, /** @type {string} */ sign, /** @type {number} */ t) => `<circle cx="${x}" cy="${TALL + 13}" r="7" fill="${colour(t)}" opacity=".6"/><text x="${x + 13}" y="${TALL + 19}" text-anchor="start">${sign}${level} e/Å³</text>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDE}" height="${height}" viewBox="0 0 ${WIDE} ${height}" role="img" aria-label="${escapeXml(label)}" font-family="Inter,system-ui,sans-serif" text-anchor="middle" fill="#1c2733">
    <rect width="${WIDE}" height="${height}" fill="white"/>
    ${note ? `<text x="10" y="22" text-anchor="start" font-size="16" font-weight="600">${escapeXml(label)}</text>` : ""}
    <g transform="translate(0 ${over})"><svg width="${WIDE}" height="${TALL}" overflow="hidden"><g opacity=".5">${paths}</g>${molecule(v, index, project)}</svg>
    <g font-size="17">${key(negative.length ? 100 : 180, "+", 0.6)}${negative.length ? key(280, "−", -0.6) : ""}</g></g>
    ${note ? scaleBar(scaleOf(v, "atoms", index), WIDE, TALL + 72, "", 12) + notes.map((line, i) => `<text x="10" y="${TALL + 118 + 14*i}" text-anchor="start" font-size="11" fill="#5b6675">${escapeXml(line)}</text>`).join("") : ""}
  </svg>`;
}
