// @ts-check
// @ts-strict
// @ts-noany
// Capture one molfile when opening the menu. Both Indigo and selection/1 see the
// same fragment, even if the user changes the selection before copying it.
import { copyImage, pngSupported } from "./disegno-appunti.js";
import { copyText, ctxRow, ctxShow } from "./disegno-menu.js";

/** @typedef {{molfile: string, part: boolean, smiles: string, smilesFull?: string, mass: (d: {nominal: number, mass: number, mz?: number, charge: number}) => string, convert: (format: string) => Promise<string>, image?: () => Promise<Blob>}} Source */
/** @typedef {{id: string, text: string, run: () => void}} Item */
const short = (/** @type {string} */ s) => s.length > 22 ? s.slice(0, 19) + "…" : s;

export async function copyRows(/** @type {Source} */ h) {
  const sub = /** @type {Item[]} */ ([]);
  const add = (/** @type {string} */ id, /** @type {string} */ text, /** @type {string} */ value) => {
    if (value) sub.push({ id: "copy-" + id, text, run: () => { copyText(value); } });
  };
  if (h.molfile) {
    const sel = await import("./disegno-selezione.js").then(m => m.selOf(h.molfile, h.part)).catch(() => null);
    if (sel?.label) {
      const l = /** @type {typeof sel.label & {nominal: number}} */ (sel.label);
      const mass = h.mass(l);
      add("formula", I18N.t("draw.copy.formula", { formula: short(l.text) }), l.text);
      add("mass", I18N.t(l.charge ? "draw.copy.mz" : "draw.copy.mass", { mass }), mass);
    }
  }
  add("smiles", I18N.t("draw.ctx.copySmilesOf", { smiles: short(h.smiles) }), h.smilesFull || h.smiles);
  if (h.molfile) {
    for (const [id, name, format] of [["inchi", "InChI", "chemical/x-inchi"], ["inchikey", "InChIKey", "chemical/x-inchi-key"]]) {
      try { add(id, name, await h.convert(format)); } catch (_) { /* unavailable identifier */ }
    }
    const image = h.image;
    if (image && pngSupported()) sub.push({ id: "copy-image", text: I18N.t("draw.copy.image"), run: () => { copyImage(image); } });
  }
  return [{ text: I18N.t(h.part ? "draw.copy.fragment" : "draw.copy.drawing"), sub }];
}

// A label already identifies a molecule. Keep its two direct shortcuts.
export function labelMenu(/** @type {MouseEvent} */ ev, /** @type {{text: string, q: number}} */ d,
  /** @type {string} */ mass, /** @type {HTMLElement} */ fr, /** @type {boolean} */ kbd) {
  const m = document.getElementById("ctx");
  if (!m) return;
  const frame = fr.getBoundingClientRect();
  m.replaceChildren();
  m.setAttribute("aria-label", I18N.t("draw.copy.options"));
  const item = (/** @type {string} */ label, /** @type {string} */ text) => {
    // Keep the label inline when typography adds emphasis inside a flex menu row.
    const row = ctxRow(m, "", () => { copyText(text); m.hidden = true; });
    const caption = document.createElement("span");
    caption.textContent = label;
    row.append(caption);
  };
  // Plain Hill formula, charge last. Brackets distinguish [C3H2O4]2- from a subscript.
  item(I18N.t("draw.ctx.copyFormula", { formula: d.text }), d.text);
  item(I18N.t(d.q ? "draw.ctx.copyMassMz" : "draw.ctx.copyMass", { mass }), mass);
  ctxShow(m, frame.left + ev.clientX, frame.top + ev.clientY, 270, kbd);
}
