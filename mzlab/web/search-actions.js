// @ts-strict
"use strict";
// Row actions of the search box (lazy: loadScript("search-actions.js"); keys and guide: docs/agenti/search-actions.md). On a result row Tab or → opens its actions
// (copy m/z, copy formula, copy as a text line, extract, extract with the dialog, mark on the open spectrum, open PubChem, copy the group as TSV); ← goes back.
// ☆ pins the typed search: pinned searches come first when the field is empty (up to 10, moved or removed with their own actions). Pins live only in
// localStorage of this browser or app, never in a session file. Interface only: the rows and their values come from the engine (search/1); nothing is read here.

const SA_PINS_KEY = "mzlab.pal.pins", SA_PINS_MAX = 10, SA_TSV_HEAD = "kind\tname\tformula\tadduct\tm/z\tdetail";
const SA_CSS = `#paletta .pal-b{position:relative}#pal-in{padding-right:40px}#paletta .pal-pin{position:absolute;right:44px;top:6px;border:0;background:none;color:var(--muted);font-size:1.1rem;line-height:1;min-width:28px;min-height:28px;border-radius:6px;cursor:pointer}
#paletta .pal-pin[aria-pressed=true]{color:var(--accent)}#paletta .pal-pin:hover{background:var(--soft)}#paletta .pal-pin[hidden]{display:none}
#pal-l li.pal-h{display:flex;justify-content:space-between;align-items:center}#pal-l li.pal-act-h{text-transform:none}`;

/** The pinned searches (texts), newest pin last; an unreadable store is none. */
function saPins() {
  try { const a = JSON.parse(localStorage.getItem(SA_PINS_KEY) || "[]"); return Array.isArray(a) ? a.filter(x => typeof x === "string" && x).slice(0, SA_PINS_MAX) : []; } catch (_) { return []; }
}
function saSave(/** @type {string[]} */ a) { try { localStorage.setItem(SA_PINS_KEY, JSON.stringify(a.slice(0, SA_PINS_MAX))); } catch (_) { /* no storage: the pins last until the page closes */ } }
/** Pins the text, or takes the pin away when it is there. Returns true when it is pinned afterwards (false when full: the oldest pin stays, the new one is refused). */
function saToggle(/** @type {string} */ q) {
  const t = q.trim(), a = saPins();
  if (!t) return false;
  if (a.includes(t)) { saSave(a.filter(x => x !== t)); return false; }
  if (a.length >= SA_PINS_MAX) return false;
  saSave([...a, t]); return true;
}
/** Moves a pin up (d = -1) or down (d = 1). */
function saMove(/** @type {string} */ q, /** @type {number} */ d) {
  const a = saPins(), i = a.indexOf(q), j = i + d;
  if (i < 0 || j < 0 || j >= a.length) return;
  [a[i], a[j]] = [a[j], a[i]]; saSave(a);
}

/** What the engine's row says: m/z, formula, adduct and name, wherever its values or its action carry them. @param {Bag} raw */
function saVals(raw) {
  const v = raw.values || {}, a = (raw.action && raw.action.args) || {};
  const mz = v.mz ?? a.mz ?? (Array.isArray(a.mzs) ? a.mzs[0] : null), ad = v.adduct ?? (Array.isArray(a.adducts) ? a.adducts[0] : null);
  return { mz: mz == null || mz === "" ? null : Number(mz), formula: String(v.formula ?? v.f ?? a.formula ?? ""), adduct: ad ? String(ad) : "", name: String(v.name ?? "") };
}
/** `C9H8O4 [M-H]- 179.0350`: the ion as one text line (formula, adduct, m/z as the row shows it: 4 decimals, or a whole number in low resolution); "" when one part is missing. @param {Bag} raw */
function saLine(raw) {
  const v = saVals(raw);
  return v.formula && v.adduct && v.mz != null && isFinite(v.mz) ? `${v.formula} ${v.adduct} ${Number.isInteger(v.mz) ? v.mz : v.mz.toFixed(4)}` : "";
}
const saPlain = (/** @type {string} */ html) => { const d = document.createElement("div"); d.innerHTML = html; return (d.textContent || "").replace(/\s+/g, " ").trim(); };
const saCell = (/** @type {unknown} */ s) => String(s ?? "").replace(/[\t\r\n]+/g, " ").trim();
// the kinds of rows that are compounds, ions or losses (a table of them makes sense); «go to», «where» and help rows are not
const SA_DATA_KINDS = new Set(["ion", "adduct", "loss", "contaminant", "formula", "feature", "pattern"]);
const saData = (/** @type {Bag[]} */ rows) => rows.filter(r => r.raw && SA_DATA_KINDS.has(r.raw.kind));
/** A group as TSV: a header line, then one line per compound, ion or loss row (kind, text, formula, adduct, m/z, detail). Other rows (commands, jumps) are left out. @param {Bag[]} rows */
function saTsv(rows) {
  const lines = saData(rows).map(r => {
    const v = saVals(r.raw);
    return [r.raw.kind, saPlain(r.html || ""), v.formula, v.adduct, v.mz == null ? "" : v.mz, r.detail].map(saCell).join("\t");
  });
  return [SA_TSV_HEAD, ...lines].join("\n");
}

/** One action: its label (i18n key), what it does. @param {string} id @param {string} key @param {() => void} run @param {boolean} [stay] the box stays open after it */
const saAct = (id, key, run, stay = false) => ({ id, label: I18N.t(key), run, stay });
/** The extraction dialog or the chromatogram for the ion of a row. @param {Bag} raw @param {boolean} direct extract now (true) or open the dialog to edit (false) */
function saXic(raw, direct) {
  const v = saVals(raw);
  if (typeof openXic !== "function") return;
  if (v.formula) openXic(null, { formula: v.formula, adduct: v.adduct || undefined, adducts: v.adduct ? [v.adduct] : undefined, diretto: direct });
  else if (v.mz != null) openXic(null, { mz: v.mz, diretto: direct });
}
/** The actions that fit a result row, in a fixed order; none for a row that is not a result. @param {Bag} row a row of the box (`raw` = the engine's row, `grp` = its group's rows) @param {boolean} hr */
function saForRow(row, hr) {
  const raw = row.raw; if (!raw) return [];
  const v = saVals(raw), out = [], line = saLine(raw), scans = typeof ricHasScans === "function" && ricHasScans();
  if (v.mz != null && isFinite(v.mz)) out.push(saAct("copy-mz", "pal.act.copyMz", () => ricCopy(String(v.mz))));
  if (v.formula) out.push(saAct("copy-formula", "pal.act.copyFormula", () => ricCopy(v.formula)));
  if (line) out.push(saAct("copy-line", "pal.act.copyLine", () => ricCopy(line)));
  if (scans && (v.formula || v.mz != null)) {
    out.push(saAct("xic", "pal.act.xic", () => (raw.action && raw.action.verb === "xic" ? ricRun(raw.action, hr)() : saXic(raw, true))));
    out.push(saAct("xic-dialog", "pal.act.xicDialog", () => saXic(raw, false)));
  }
  const sp = typeof ricSpec === "function" ? ricSpec() : null;
  if (sp && v.mz != null && typeof measSet === "function") out.push(saAct("mark", "pal.act.mark", () => { setActive(sp); measSet(sp, v.mz); }));
  const q = v.name || v.formula;
  if (q) out.push(saAct("pubchem", "pal.act.pubchem", () => { window.open("https://pubchem.ncbi.nlm.nih.gov/#query=" + encodeURIComponent(q), "_blank", "noopener"); }));
  if (row.grp && saData(row.grp).length > 1 && SA_DATA_KINDS.has(raw.kind)) out.push(saAct("copy-group", "pal.act.copyGroup", () => ricCopy(saTsv(row.grp))));
  return out;
}
/** The actions of a pinned search: use it, move it, remove it. @param {Bag} row a pin row (`pin` = its text) @param {() => void} redraw @param {(q: string) => void} use */
function saForPin(row, redraw, use) {
  const a = saPins(), i = a.indexOf(row.pin), out = [saAct("pin-use", "pal.act.pinUse", () => use(row.pin), true)];
  if (i > 0) out.push(saAct("pin-up", "pal.act.pinUp", () => { saMove(row.pin, -1); redraw(); }, true));
  if (i >= 0 && i < a.length - 1) out.push(saAct("pin-down", "pal.act.pinDown", () => { saMove(row.pin, 1); redraw(); }, true));
  out.push(saAct("pin-del", "pal.act.pinDel", () => { saSave(a.filter(x => x !== row.pin)); redraw(); }, true));
  return out;
}
/** The ☆ button of the box: pins the typed search or takes the pin away; `sync()` follows the field. @param {HTMLInputElement} input @param {() => void} changed */
function saMountPin(input, changed) {
  if (!document.getElementById("sa-style")) { const st = document.createElement("style"); st.id = "sa-style"; st.textContent = SA_CSS; document.head.appendChild(st); }
  const b = document.createElement("button"); b.type = "button"; b.className = "pal-pin"; b.hidden = true; b.tabIndex = -1;
  b.addEventListener("mousedown", e => e.preventDefault());                       // the field keeps the focus
  const sync = () => {
    const q = input.value.trim(), on = saPins().includes(q);
    b.hidden = !q; b.textContent = on ? "\u2605" : "\u2606"; b.setAttribute("aria-pressed", String(on));
    b.setAttribute("aria-label", I18N.t(on ? "pal.pin.off" : "pal.pin.on")); b.title = b.getAttribute("aria-label") || "";
  };
  b.addEventListener("click", () => { saToggle(input.value); sync(); changed(); input.focus(); });
  input.after(b); input.addEventListener("input", sync);
  return { sync, button: b };
}

const SEARCHACT = { plain: saPlain, pins: saPins, forRow: saForRow, forPin: saForPin, tsv: saTsv, copyable: (/** @type {Bag[]} */ rows) => saData(rows).length > 1, line: saLine, mountPin: saMountPin, toggle: saToggle };
if (typeof window !== "undefined") window.SEARCHACT = SEARCHACT;
