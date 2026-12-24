// @ts-strict
// @ts-check
// The PNG of the 3D map viewer (mappa3d.js), loaded at the first export: the scene drawn once more in the light palette of the saved images,
// under a caption that says what it shows (the viewer has its own file, region and height scale, so the caption of the 2D panel would be wrong).
import { wrap } from "./panel-image.js";

const PAD = 14, LINE = 17;
/** @typedef {{ V: any, P: Record<string, any>, glc: HTMLCanvasElement, ovc: HTMLCanvasElement, lv: number, frame: (scale?: number) => void, upload: () => void, scale: (W: number, H: number, d: number) => number }} View3d */

/** File (and reference), level, region, height scale and background of the view. @param {View3d} o */
export function caption({ V, P, lv }) {
  const T = I18N.t, name = (/** @type {number} */ k) => E.files[k]?.label || "", title = T("m3d.title"), digits = V.hr ? 4 : 1;
  return [name(V.k) + (V.ref == null ? "" : ` − ${name(V.ref)}`), V.ref == null ? title : T("figure.cap.diff", { map: title }), V.pda ? "" : `MS${lv}`,
    `${V.pda ? "nm" : "m/z"} ${V.mz[0].toFixed(digits)}–${V.mz[1].toFixed(digits)}`, `RT ${V.rt[0].toFixed(2)}–${V.rt[1].toFixed(2)} min`,
    `${T("m3d.h")}: ${T("m3d.h." + P.hs)}`, V.g.bg ? T("m3d.auto.bg") : ""].filter(Boolean).join(" · ");
}

/** The image as a canvas; the viewer is left as it was. @param {View3d} o */
export function image(o) {
  const { V, glc, ovc } = o, dark = isDark(), out = document.createElement("canvas"), g = /** @type {CanvasRenderingContext2D} */ (out.getContext("2d"));
  g.font = "12px system-ui";
  const lines = wrap(g, caption(o), Math.max(60, V.W - 2 * PAD)), top = lines.length * LINE + 10, k = V.dpr * o.scale(V.W, V.H + top, V.dpr);
  const w0 = glc.width, h0 = glc.height, W = Math.round(V.W * k), H = Math.round(V.H * k), y0 = Math.round(top * k);
  out.width = W; out.height = H + y0; g.fillStyle = "#ffffff"; g.fillRect(0, 0, W, H + y0);
  EXPORTING = true;
  try {
    if (dark) o.upload();                                  // the slate palette and the contours follow the page theme
    for (const c of [glc, ovc]) { c.width = W; c.height = H; }
    o.frame(k / V.dpr); g.drawImage(glc, 0, y0); g.drawImage(ovc, 0, y0);
  } finally {
    EXPORTING = false;
    for (const c of [glc, ovc]) { c.width = w0; c.height = h0; }
    ovc.getContext("2d")?.setTransform(V.dpr, 0, 0, V.dpr, 0, 0);
    if (dark) o.upload();
    V.dirty = true;
  }
  g.scale(k, k); g.font = "12px system-ui"; g.textBaseline = "middle"; g.fillStyle = "#222";
  lines.forEach((s, i) => g.fillText(s, PAD, 5 + LINE * (i + 0.5)));
  return out;
}

/** @param {View3d} o */
export const savePng = o => image(o).toBlob(b => { if (b) saveBlob(b, `${E.files[o.V.k]?.label || "map"}_3d.png`); }, "image/png");
