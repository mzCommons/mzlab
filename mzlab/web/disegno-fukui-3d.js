// @ts-check
// Orthographic view of the signed field and the conformer, in the same angstrom frame.
import { ramp } from "./disegno-fukui-map.js";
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

/** Keep the centre and scale fixed as the user rotates or changes index. @param {View} v */
function projection(v) {
  const centre = (/** @type {keyof Point} */ k) => v.atoms.reduce((s,a) => s + a[k], 0) / v.atoms.length;
  const cx = centre("x"), cy = centre("y"), cz = centre("z");
  const radius = v.atoms.reduce((r,a) => Math.max(r, Math.hypot(a.x-cx,a.y-cy,a.z-cz)), 0) + 2;
  const k = 178 * camera.magnification / radius;
  const c = Math.cos(camera.yaw), s = Math.sin(camera.yaw), u = Math.cos(camera.pitch), t = Math.sin(camera.pitch);
  return (/** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ z) => {
    x -= cx; y -= cy; z -= cz;
    const depth = c*z - s*x;
    return { x: 240 + k*(c*x + s*z), y: 184 - k*(u*y - t*depth), z: k*(t*y + u*depth) };
  };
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

/** @param {View} v @param {ReturnType<typeof projection>} project */
function molecule(v, project) {
  const points = v.atoms.map(a => ({...project(a.x,a.y,a.z), a})).sort((p,q) => p.a.i-q.a.i);
  const parts = v.bonds.map(([i,j]) => {
    const a = points[i], b = points[j];
    return { z:(a.z+b.z)/2, svg:`<line x1="${a.x}" y1="${a.y}" x2="${b.x}" y2="${b.y}" stroke="#384353" stroke-width="3"/>` };
  });
  for (const {x,y,z,a} of points) {
    const label = escapeXml(a.el) + (a.i+1);
    const h = a.el === "H", r = h ? 4 : Math.max(14, label.length * 5);
    const text = h ? "" : `<text x="${x}" y="${y+5}" font-size="16">${label}</text>`;
    parts.push({z:z+r,svg:`<circle cx="${x}" cy="${y}" r="${r}" fill="white" stroke="#384353"><title>${label}</title></circle>${text}`});
  }
  return parts.sort((a,b) => a.z-b.z).map(p => p.svg).join("");
}

/** @param {View} v @param {Index} index @param {string} label @param {string} [note] */
export function volumeSvg(v, index, label, note = "") {
  const mesh = surface(v, index);
  if (!mesh) return "";
  const project = projection(v), layers = new Map();
  faces(mesh.negative, -1, project, layers);
  faces(mesh.positive, 1, project, layers);
  const paths = [...layers.keys()].sort((a,b) => a-b).map(k => {
    const n = k & 15, fill = colour((n < 8 ? -1 : 1) * (0.86 - (n % 8)*0.075));
    return `<path d="${layers.get(k).join("")}" fill="${fill}" stroke="${fill}" stroke-width=".6"/>`;
  }).join("");
  const level = Number(mesh.level.toPrecision(3));
  const height = note ? 454 : 408;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="480" height="${height}" viewBox="0 0 480 ${height}" role="img" aria-label="${escapeXml(label)}" font-family="system-ui,sans-serif" text-anchor="middle" fill="#243044">
    <rect width="480" height="${height}" fill="white"/>
    <svg width="480" height="368" overflow="hidden"><g opacity=".84">${paths}</g>${molecule(v, project)}</svg>
    <g font-size="20" font-weight="600"><text x="112" y="395" fill="${colour(-0.86)}">−${level} e/Å³</text><text x="368" y="395" fill="${colour(0.86)}">+${level} e/Å³</text></g>
    ${note ? `<text x="240" y="420">${escapeXml(label)}</text><text x="240" y="442" font-size="12">${escapeXml(note)}</text>` : ""}
  </svg>`;
}
