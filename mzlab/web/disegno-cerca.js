// @ts-strict
// @ts-noany
// Quick draw box (Disegno): the SMILES field is also a search box over the molecules database (name, synonym, formula; the one search of the engine).
// A text the common reader (read/1) reads as a structure is never searched; choosing a suggestion puts its SMILES in the field and draws it with the «Draw» button, as a pasted SMILES.
import { field } from "./molecules-field.js";
import { ready, search, getMolecule } from "./molecules-archive.js";
import { isCdxml, forEditor } from "./disegno-file.js";
import { ask } from "./disegno-verifica.js";

/** @typedef {{ kind: string, smiles?: string, inchi?: string, title?: string, cxsmiles?: string, reaction?: boolean }} StructureReading */
/** @type {{ text: string, answer: Promise<StructureReading | null | undefined> }} */
let last = { text: "", answer: Promise.resolve(null) };
/** The structure one line holds, as the common reader says (read/1: a SMILES, a reaction or an InChI, with the title or CXSMILES block after it): null when it holds none, undefined when the reader cannot be reached.
 * The last answer is kept: the field, the button and the layout ask for the same text.
 * @param {string} line */
export function structureIn(line) {
  const text = line.trim();
  if (text !== last.text) {
    const mine = last = { text, answer: fetch("api/read", { method: "POST", body: JSON.stringify({ text, want: ["smiles", "inchi"] }) }).then(r => r.json()).then(a => (a.readings && a.readings[0]) || null).catch(() => { if (last === mine) last = { text: "", answer: Promise.resolve(null) }; return undefined; }) };
  }
  return last.answer;
}
/** True for a text that is drawn as typed: a structure and nothing after it but a CXSMILES block («N oxide» is a name). @param {string} text */
const drawnAsTyped = async text => { const r = await structureIn(text); return !!r && !r.title; };

/** The typed text without accents, as the names of the database have none that matter ("caffeìna" finds "caffeina"). */
export const withoutAccents = (/** @type {string} */ t) => t.normalize("NFD").replace(/[̀-ͯ]/g, "");

/** The molfile of a plain SMILES laid out by the own engine (`draw/1`, layout new: long axis horizontal, rings above their substituents, the same bytes as `mzlab-cli mol draw`),
 * so Quick draw does not leave the tilt of Ketcher's own layout; `null` for anything else (InChI, reaction, CXSMILES) or on any failure, and the caller sends the text as typed.
 * @param {string} text */
export async function laidOut(text) {
  const r = await structureIn(text);
  if (!r || !r.smiles || r.reaction || r.cxsmiles || r.title) return null;
  try { const mf = await ask(JSON.stringify({ spec: "smiles:" + text.trim(), format: "molfile", layout: "new" }), "draw"); return /M {2}END/.test(mf) ? await forEditor(mf) : null; } catch (_) { return null; }
}

/** The molecules whose name, short name or formula is the text itself, with different structures counted once. @param {import("./molecules-archive.js").Found[]} found */
const sameName = found => found.filter((m, i) => m.score === 0 && found.findIndex(o => o.smiles === m.smiles) === i);

/** True for a structure that is also the short name of a compound («BPS» is a SMILES and bisphenol S): the list shows the compound, «Draw» still draws what is typed. @param {string} text */
const alsoName = async text => /^[A-Za-z]{2,6}$/.test(text) && (await search(text, 8, 5).catch(() => [])).some(m => m.score === 0 && m.formula !== text);

/** What `#ex-load` draws for the typed text: a SMILES or InChI as typed, a name as the SMILES of its first suggestion (as a click on it would); `null` (with the note shown) when nothing is found, the compound has no structure or
 * several compounds have that very name («CBZ»): the list under the field then shows them and the person picks.
 * @param {string} text @param {(text: string) => void} note @param {(key: string) => string} t translator
 * @param {(name:string)=>void} [resolved] */
export async function nameToSmiles(text, note, t, resolved) {
  if (await drawnAsTyped(text)) return text;
  const r = await search(withoutAccents(text.trim()), 8, 5).catch(() => []);
  if (!r.length) { note(t("draw.quick.notFound")); return null; }
  if (sameName(r).length > 1) { note(t("draw.quick.several")); const box = document.getElementById("ex-smi"); box?.focus(); box?.dispatchEvent(new Event("input", { bubbles: true })); return null; }
  if (!r[0].smiles) { /** @type {HTMLInputElement} */ (document.getElementById("ex-smi")).value = ""; note(t("draw.quick.noStructure")); return null; }
  if (resolved) {
    const m = await getMolecule(r[0].id).catch(() => null);
    const alias = m?.synonyms?.find(s => s.toLowerCase() === text.trim().toLowerCase());
    resolved(alias ? alias.charAt(0).toUpperCase() + alias.slice(1) : r[0].name);
  }
  return r[0].smiles;
}

/** True for text whose first characters say its format, or for more lines than one: Ketcher's readers know them (KET «{», base64 CDX «VmpDRD», CDXML). Anything else on one line is a structure or a name. */
const hasFormat = (/** @type {string} */ t) => !t || /[\r\n]/.test(t) || /^(?:\{|VmpDRD)/.test(t) || isCdxml(t);

/** True for one line that Ketcher's reader would turn into query atoms: not a structure for the reader of the engine (`structureIn`), not one of Ketcher's own formats. A compound name, or junk. Without the reader the text is Ketcher's.
 * @param {string} line */
export const isNameLine = async line => { const t = line.trim(); return !hasFormat(t) && await structureIn(t) === null; };

/** The rows of a text with one structure a line, as from a column of a table or a .smi file without names; null when it is not such a column.
 * @param {string} text */
const column = text => {
  const t = text.trim(), rows = t.split(/\s*[\r\n]+\s*/);
  return rows.length > 1 && rows.length <= 50 && !/^(?:\{|VmpDRD|<)/.test(t) && rows.every(r => /^\S+$/.test(r)) ? rows : null;
};

/** The first words of the rows of a .smi file with a name after each SMILES (`CCO ethanol`), by shape alone: two lines or more, none of them a molfile, an SDF or one of the formats Ketcher knows; null for anything else.
 * @param {string} text */
const namedShape = text => {
  const t = text.trim(), rows = t.split(/\s*[\r\n]+\s*/);
  if (rows.length < 2 || rows.length > 50 || /^(?:\{|VmpDRD|<)/.test(t) || /V[23]000|^M  END|\$\$\$\$/m.test(t) || !rows.every(r => /^\S+(?:[ \t]+\S.*)?$/.test(r))) return null;
  return rows.map(r => r.split(/[ \t]+/)[0]);
};

/** The SMILES of the rows of such a file when the reader takes every first word for a SMILES; null otherwise.
 * @param {string} text */
const named = async text => {
  const first = namedShape(text);
  if (!first) return null;
  const read = await Promise.all(first.map(r => structureIn(r)));
  return read.every(r => r?.kind === "smiles" && !r.reaction) ? first : null;
};

/** A column as one text for Ketcher's reader (`a.b.c` when every row is a SMILES, else as it came); null when the reader takes a row for no structure.
 * @param {string[]} rows @param {string} text */
const joined = async (rows, text) => {
  const read = await Promise.all(rows.map(r => structureIn(r)));
  return read.includes(null) ? null : read.every(r => r?.kind === "smiles" && !r.reaction) ? rows.join(".") : text;
};

/** The text of a dropped file or a dropped text as Ketcher reads it: a column of SMILES becomes one drawing, as when it is pasted; anything else is unchanged, so Ketcher still refuses what is malformed.
 * @param {string} text */
export const columnText = async text => { const rows = column(text) || await named(text); return rows && await joined(rows, text) || text; };

/** Gives a held paste back to the editor. Where the browser has the asynchronous clipboard Ketcher reads it again during the event: it gets the text already in hand, as that reading may need a new permission or a new gesture by now.
 * @param {Document} doc @param {EventTarget} to @param {ClipboardEvent} ev */
function handBack(doc, to, ev) {
  const w = /** @type {any} */ (doc.defaultView), clip = w.navigator.clipboard, own = !!(clip && clip.read && w.ClipboardItem);
  const text = /** @type {DataTransfer} */ (ev.clipboardData).getData("text/plain");
  if (own) Object.defineProperty(clip, "read", { configurable: true, value: async () => [new w.ClipboardItem({ "text/plain": new w.Blob([text], { type: "text/plain" }) })] });
  try { to.dispatchEvent(ev); } finally { if (own) delete clip.read; }
}

/** Watches the paste events of the editor document: one line of plain text on the canvas waits for the reader; a structure then goes to Ketcher, a name (`isNameLine`) does not, as Ketcher would draw query atoms, and `note` says so.
 * A paste inside one of Ketcher's own fields (text tool, Open dialog, atom label) is that field's business.
 * @param {Document} doc @param {() => void} note shows the «not found» note */
export function guardPaste(doc, note) {
  const passed = new WeakSet();
  doc.addEventListener("paste", async e => {
    const el = /** @type {any} */ (e.target), data = e.clipboardData;                              // the iframe has its own Element: no instanceof
    if (passed.has(e) || !data) return;
    if (el && el.matches && !el.matches(".cliparea,[data-cliparea]") && (["INPUT", "TEXTAREA", "SELECT"].includes(el.nodeName) || el.isContentEditable)) return;
    const raw = data.getData("text/plain"), shaped = namedShape(raw);
    let t = raw.trim(), list = column(t);
    if (hasFormat(t) && !list && !shaped || [...data.types].some(x => !x.startsWith("text/"))) return;          // a drawing copied with its own format beside the text is Ketcher's
    e.preventDefault(); e.stopImmediatePropagation();                                                            // before any wait: the paste is held while the reader answers
    if (shaped && !list) { list = await named(t); if (!list) t = raw; }                                          // lines that are not such a file go to Ketcher as they came
    if (list) { const one = await joined(list, t); if (one === null) { note(); return; } t = one; }
    else if (!shaped && await isNameLine(t)) { note(); return; }
    const w = /** @type {any} */ (doc.defaultView), dt = new w.DataTransfer();
    dt.setData("text/plain", t);   // Ketcher does not read a structure with a space in front
    const again = new w.ClipboardEvent("paste", { clipboardData: dt, bubbles: true, cancelable: true });
    if (again.clipboardData?.getData("text/plain") !== t) Object.defineProperty(again, "clipboardData", { value: dt });   // Firefox leaves out the `clipboardData` given to the constructor
    passed.add(again);
    handBack(doc, el, again);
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
    skip: async q => await drawnAsTyped(q) && !(await alsoName(q)),
    prepare: async q => withoutAccents(q),
    onPick: m => {
      if (!m.smiles) { smi.value = ""; note(t("draw.quick.noStructure")); return; }
      smi.value = m.smiles;
      load.dataset.record = m.name;
      try { load.click(); } finally { delete load.dataset.record; }
    },
  });
  smi.addEventListener("focus", () => { ready().catch(() => { /* the search tries again when the user types */ }); }, { once: true });
  smi.addEventListener("input", e => { if (e.isTrusted) note(""); });      // the message was about the text before
  smi.addEventListener("keydown", e => { if (e.key === "Enter" && !e.defaultPrevented) load.click(); });   // after the combobox's own handler; a name with no highlighted row is resolved by the button's handler (first suggestion)
}

/** Where Ketcher's `addFragment` puts the top left corner of the next structure: 2 bond lengths to the right of the drawing, tops in line. Without a position every
 * structure lands at the same place, so the third one covered the second. `undefined` on an empty canvas. @param {any} st the drawing (Ketcher's Struct) */
export function beside(st) {
  if (st.isBlank()) return undefined;
  const b = st.getCoordBoundingBox();
  return { position: { x: b.max.x + 2, y: -b.min.y } };   // the API of Ketcher counts y upwards
}

/** `addFragment` with a position, as one step of the history. Ketcher adds a placed structure without writing it in the undo history (`update(action, true)`), so Ctrl+Z
 * would undo the step before it: the whole drawing. @param {any} K @param {string} text @param {any} at the answer of `beside` */
export async function addUndoable(K, text, at) {
  const ed = K.editor;
  if (!at) { await K.addFragment(text); return; }   // an empty canvas: Ketcher writes the step itself, and its centring would become a second one
  /** @this {any} @param {any[]} a */ ed.structToAddFragment = function (...a) {
    this.update = (/** @type {any} */ action) => Object.getPrototypeOf(this).update.call(this, action);
    try { return Object.getPrototypeOf(this).structToAddFragment.apply(this, a); } finally { delete this.update; }
  };
  try { await K.addFragment(text, at); } finally { delete ed.structToAddFragment; }
}
