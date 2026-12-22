// @ts-strict
// @ts-noany
// Quick draw box (Disegno): the SMILES field is also a search box over the molecules database (name, synonym, formula; the one search of the engine).
// A text that reads as a SMILES is never searched; choosing a suggestion puts its SMILES in the field and draws it with the «Draw» button, as a pasted SMILES.
import { field } from "./molecules-field.js";
import { ready, search, getMolecule } from "./molecules-archive.js";
import { isCdxml } from "./disegno-file.js";
import { ask } from "./disegno-verifica.js";

/** True when `t` is made only of SMILES tokens (atoms, bonds, branches, ring digits, charges): "CC(=O)O", "c1ccccc1", "[Na+].[Cl-]". A name such as "caffeine" has letters no SMILES atom uses. */
export function looksLikeSmiles(/** @type {string} */ t) {
  return /^(?:Cl|Br|[BCNOPSFIcnops]|\[[^\]\s]+\]|[0-9%=#$:/\\.@+\-()*])+$/.test(t.trim()) && /[A-Za-z\[]/.test(t);
}

/** The typed text without accents, as the names of the database have none that matter ("caffeìna" finds "caffeina"). */
export const withoutAccents = (/** @type {string} */ t) => t.normalize("NFD").replace(/[̀-ͯ]/g, "");

/** True for a text that is drawn as typed: a SMILES or an InChI. Anything else is a compound name. */
export const isStructureText = (/** @type {string} */ t) => looksLikeSmiles(t) || /^InChI=/i.test(t.trim());

/** The molfile of a plain SMILES laid out by the own engine (`draw/1`, layout new: long axis horizontal, rings above their substituents, the same bytes as `mzlab-cli mol draw`),
 * so Quick draw does not leave the tilt of Ketcher's own layout; `null` for anything else (InChI, reaction, CXSMILES) or on any failure, and the caller sends the text as typed.
 * @param {string} text */
export async function laidOut(text) {
  if (!looksLikeSmiles(text) || /[>|]/.test(text)) return null;
  try { const mf = await ask(JSON.stringify({ spec: "smiles:" + text.trim(), format: "molfile", layout: "new" }), "draw"); return /M {2}END/.test(mf) ? mf : null; } catch (_) { return null; }
}

/** What `#ex-load` draws for the typed text: a SMILES or InChI as typed, a name as the SMILES of its first suggestion (as a click on it would); `null` (with the note shown) when nothing is found or the compound has no structure.
 * @param {string} text @param {(text: string) => void} note @param {(key: string) => string} t translator
 * @param {(name:string)=>void} [resolved] */
export async function nameToSmiles(text, note, t, resolved) {
  if (isStructureText(text)) return text;
  const r = await search(withoutAccents(text.trim()), 8, 5).catch(() => []);
  if (!r.length) { note(t("draw.quick.notFound")); return null; }
  if (!r[0].smiles) { /** @type {HTMLInputElement} */ (document.getElementById("ex-smi")).value = ""; note(t("draw.quick.noStructure")); return null; }
  if (resolved) {
    const m = await getMolecule(r[0].id).catch(() => null);
    const alias = m?.synonyms?.find(s => s.toLowerCase() === text.trim().toLowerCase());
    resolved(alias ? alias.charAt(0).toUpperCase() + alias.slice(1) : r[0].name);
  }
  return r[0].smiles;
}

/** True for one line that is a structure as written: a SMILES or InChI, a reaction SMILES ("CC=O.OCC>>CC(=O)OCC"), either one followed by a title (a .smi line, "CCO ethanol") or by a CXSMILES block ("|...|").
 * Before a title, a word with an aromatic atom and no ring digit, or with a ring that never closes, is not a SMILES: "Co nitrate", "In vitro" and "CO2 emissions" are names. */
const isStructureLine = (/** @type {string} */ t) => {
  const first = t.split(/\s+/)[0], parts = first.split(">"), alone = first === t;
  const ok = (/** @type {string} */ w) => {
    if (!looksLikeSmiles(w)) return false;
    if (alone) return true;
    const bare = w.replace(/Cl|Br|\[[^\]]*\]|%\d\d/g, ""), digits = bare.replace(/\D/g, "");
    return [...new Set(digits)].every(d => digits.split(d).length % 2 === 1) && (!!digits || !/[cnops]/.test(bare));
  };
  return isStructureText(t) || /^InChI=/i.test(first) || ok(first) || (parts.length === 3 && parts.some(Boolean) && parts.every(x => !x || ok(x)));
};

/** True for one line that Ketcher's reader would turn into query atoms: not a structure line, not the start of a KET ("{") or of a base64 CDX ("VmpDRD"), not a CDXML (`isCdxml`). A compound name, or junk. */
export const isNameLine = (/** @type {string} */ t) => { t = t.trim(); return !!t && !/[\r\n]/.test(t) && !/^(?:\{|VmpDRD)/.test(t) && !isCdxml(t) && !isStructureLine(t); };

/** Watches the paste events of the editor document: a single line on the canvas that is a name (`isNameLine`) is not handed to Ketcher, which would draw query atoms; `note` says so.
 * A paste inside one of Ketcher's own fields (text tool, Open dialog, atom label) is that field's business.
 * @param {Document} doc @param {() => void} note shows the «not found» note */
export function guardPaste(doc, note) {
  doc.addEventListener("paste", e => {
    const el = /** @type {any} */ (e.target);                              // the iframe has its own Element: no instanceof
    if (el && el.matches && !el.matches(".cliparea,[data-cliparea]") && (["INPUT", "TEXTAREA", "SELECT"].includes(el.nodeName) || el.isContentEditable)) return;
    if (!isNameLine((e.clipboardData && e.clipboardData.getData("text/plain")) || "")) return;
    e.preventDefault(); e.stopImmediatePropagation(); note();
  }, true);
}

let started = false;
/** Once, when the Disegno tab is first shown: turns `#ex-smi` into the combobox, Enter draws as the button does, and the database loads on the first focus (not before).
 * @param {(key: string, p?: Record<string, any>) => string} t translator
 * @param {(text: string) => void} note shows a message under the box (empty text clears it) */
export function initCerca(t, note) {
  if (started) return;
  started = true;
  const smi = /** @type {HTMLInputElement} */ (document.getElementById("ex-smi")), load = /** @type {HTMLButtonElement} */ (document.getElementById("ex-load"));
  field(/** @type {HTMLElement} */ (smi.parentElement), {
    input: smi,
    texts: { label: t("draw.quick.label"), none: t("draw.quick.none"), count: n => t("draw.quick.count", { n }), levels: { imported: t("mol.level.imported"), user: t("mol.level.user") } },
    manage: null,
    limit: 8,
    ppm: 5,
    skip: looksLikeSmiles,
    prepare: async q => withoutAccents(q),
    onPick: m => {
      if (!m.smiles) { smi.value = ""; note(t("draw.quick.noStructure")); return; }
      smi.value = m.smiles;
      load.dataset.record = m.name;
      try { load.click(); } finally { delete load.dataset.record; }
    },
  });
  smi.addEventListener("focus", () => { ready().catch(() => { /* the search tries again when the user types */ }); }, { once: true });
  smi.addEventListener("keydown", e => { if (e.key === "Enter" && !e.defaultPrevented) load.click(); });   // after the combobox's own handler; a name with no highlighted row is resolved by the button's handler (first suggestion)
}

/** Where Ketcher's `addFragment` puts the top left corner of the next structure: 2 bond lengths to the right of the drawing, tops in line. Without a position every
 * structure lands at the same place, so the third one covered the second. `undefined` on an empty canvas. @param {any} st the drawing (Ketcher's Struct) */
export function beside(st) {
  if (st.isBlank()) return undefined;
  const b = st.getCoordBoundingBox();
  return { position: { x: b.max.x + 2, y: -b.min.y } };   // the API of Ketcher counts y upwards
}
