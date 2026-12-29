// @ts-strict
"use strict";
// The one text field with suggestions for the whole page (ARIA 1.2 combobox + listbox; no <datalist>: Safari and iPad draw it badly).
// Used by the search box (paletta.js), the question dialog and the names under the formula fields (explore.js ask, iso-form.js, xic-nomi.js),
// the molecule search (molecules-field.js) and Quick draw on top of it. Lazy: loadScript("combobox.js"). Guide: docs/agenti/combobox.md.
// The caller gives the rows (`rows` for a text, or `query` that may push them with `show`); the component has no reading logic: what a text is stays in Rust.
// Same keys everywhere: ↑ ↓ move (round), Enter uses the marked row, Esc closes the list only (a second Esc clears the field; in a dialog it closes the dialog:
// everything closes with Esc), Tab accepts the marked row.
// One state object `s` per field; the functions below are small and take it first.

const CB_HIST_N = 10, CB_HIST_KEY = "mzlab.combo.";
const CB_CSS = `.combo-line{display:flex;flex-wrap:wrap;align-items:center;gap:2px 8px;margin:2px 0}
.combo-line[hidden]{display:none}
.combo-chip{font-size:.75rem;line-height:1.4;border:1px solid var(--line);border-radius:999px;padding:0 8px;color:var(--ink);background:var(--bg);white-space:nowrap}
.combo-chip[hidden],.combo-line .campo-msg[hidden]{display:none}
.combo-line .campo-msg{flex:1 1 12em;min-width:0;font-size:.8125rem}
.combo-bad{background:none;color:var(--bad);font-family:monospace;text-decoration:underline wavy}
.combo-sr{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0}
.combo-hist{color:var(--muted)}
.combo-hb{border:0;background:none;color:var(--muted);font:inherit;cursor:pointer;border-radius:4px;min-height:24px;padding:0 6px;text-transform:none;letter-spacing:0}
.combo-hb:hover{background:var(--soft);color:var(--ink)}
.combo-list{list-style:none;margin:2px 0 0;padding:2px;max-height:11.5em;overflow:auto;border:1px solid var(--line);border-radius:6px;background:var(--panel);color:var(--ink)}
.combo-list[hidden]{display:none}
.combo-list li{display:flex;flex-wrap:wrap;gap:2px 10px;justify-content:space-between;align-items:center;min-height:24px;padding:2px 8px;border-radius:4px;cursor:pointer}
.combo-list li:hover{background:var(--soft)}
.combo-list li[aria-selected=true]{background:var(--sel);outline:2px solid var(--accent);outline-offset:-2px}
.combo-list .nm,.combo-list .fm{min-width:0;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.combo-list .fm{color:var(--muted);font-family:monospace}
@media (pointer:coarse){.combo-list li{min-height:40px}}`;
let cbUid = 0;

/** @typedef {{ o: Bag, input: HTMLInputElement, ul: HTMLElement, live: HTMLElement, own: boolean, n: number, rows: Bag[], at: number, seq: number, busy: boolean, alive: boolean,
 *   last: Promise<unknown>, wait: ReturnType<typeof setTimeout> | undefined, line: HTMLElement | null, chipEl: HTMLElement | null, noteEl: HTMLElement | null }} CbState */

/** The last texts of a kind of field (localStorage, optional: the page works without it). */
const cbHistRead = (/** @type {string} */ kind) => { try { const a = JSON.parse(localStorage.getItem(CB_HIST_KEY + kind) || "[]"); return Array.isArray(a) ? a.filter(x => typeof x === "string").slice(0, CB_HIST_N) : []; } catch (_) { return []; } };
const cbHistAdd = (/** @type {string} */ kind, /** @type {string} */ text) => {
  const t = text.trim(); if (!t) return;
  try { localStorage.setItem(CB_HIST_KEY + kind, JSON.stringify([t, ...cbHistRead(kind).filter(x => x !== t)].slice(0, CB_HIST_N))); } catch (_) { /* no storage */ }
};

/** The default look of a row: a name and, to the right, its formula (the names of the lists, the groups of Draw). */
function cbPlainRow(/** @type {Bag} */ r, /** @type {HTMLElement} */ li) {
  const n = document.createElement("span"), f = document.createElement("span");
  n.className = "nm"; n.textContent = r.name; f.className = "fm"; f.textContent = r.formula || ""; f.title = r.formula || "";
  li.append(n, f);
}
/** a row of the history is its text; any other row is the caller's */
function cbRender(/** @type {CbState} */ s, /** @type {Bag} */ r, /** @type {HTMLElement} */ li) {
  if (r.hist) { const x = document.createElement("span"); x.className = "nm combo-hist"; x.textContent = r.text; li.append(x); } else (s.o.render || cbPlainRow)(r, li);
}
const cbOptionId = (/** @type {CbState} */ s, /** @type {number} */ i) => (s.o.optionId ? s.o.optionId(i) : `${s.ul.id}-o${i}`);
const cbTextOf = (/** @type {CbState} */ s, /** @type {Bag} */ r) => (s.o.text ? s.o.text(r) : r.text ?? r.name ?? "");
const cbStart = (/** @type {CbState} */ s) => (s.o.autoMark ? 0 : -1);

function cbMark(/** @type {CbState} */ s, /** @type {number} */ i, scroll = true) {
  if (!s.rows.length) { s.at = -1; s.input.removeAttribute("aria-activedescendant"); return; }
  s.at = (i + s.rows.length) % s.rows.length;
  s.ul.querySelectorAll("li[role=option]").forEach(li => li.setAttribute("aria-selected", String(+(/** @type {HTMLElement} */ (li).dataset.i || 0) === s.at)));
  s.input.setAttribute("aria-activedescendant", cbOptionId(s, s.at));
  const li = document.getElementById(cbOptionId(s, s.at));
  if (li && scroll) li.scrollIntoView({ block: "nearest" });
}
function cbClose(/** @type {CbState} */ s) {
  s.rows = []; s.at = cbStart(s); s.ul.hidden = true; s.ul.textContent = "";
  s.input.setAttribute("aria-expanded", "false"); s.input.removeAttribute("aria-activedescendant");
}
/** The options in the list. `rs` may hold heading rows; `lead` is a node above the rows (a joke line, never an option); `pending`: more rows are coming. */
/** A small button at the end of a heading row (`{heading, act: {label, run}}`): the mouse reaches it, the field keeps the focus; the keyboard has the same act in the row actions. */
function cbHeadAct(/** @type {HTMLElement} */ li, /** @type {{ label: string, run: () => void }} */ a) {
  const b = document.createElement("button"); b.type = "button"; b.className = "combo-hb"; b.textContent = a.label; b.tabIndex = -1; b.setAttribute("aria-hidden", "true");      // mouse only: a listbox holds options, the keyboard and the screen reader have the act among the row actions
  b.addEventListener("mousedown", e => e.preventDefault()); b.addEventListener("click", () => a.run());
  li.append(b);
}
function cbShow(/** @type {CbState} */ s, /** @type {Bag[]} */ rs, /** @type {{ lead?: Node | null, pending?: boolean }} */ x = {}) {
  if (!s.alive) return;
  s.ul.textContent = ""; s.rows = [];
  if (x.lead) s.ul.append(x.lead);
  for (const r of rs) {
    const li = document.createElement("li");
    if (r.heading != null) { li.setAttribute("role", "presentation"); li.className = s.o.headingClass || "combo-h"; li.textContent = r.heading; if (r.act) cbHeadAct(li, r.act); s.ul.append(li); continue; }
    const i = s.rows.push(r) - 1;
    li.id = cbOptionId(s, i); li.dataset.i = String(i); li.setAttribute("role", "option"); li.setAttribute("aria-selected", "false");
    if (r.dis) { li.setAttribute("aria-disabled", "true"); li.title = r.dis; } else if (r.title) li.title = r.title;
    cbRender(s, r, li); s.ul.append(li);
  }
  const q = s.input.value.trim();
  s.ul.hidden = !s.rows.length && !x.lead;
  s.input.setAttribute("aria-expanded", String(s.rows.length > 0));
  s.at = Math.min(s.at, s.rows.length - 1);
  if (s.o.autoMark && s.at < 0 && s.rows.length) s.at = 0;
  if (s.at >= 0) cbMark(s, s.at, false); else s.input.removeAttribute("aria-activedescendant");
  s.live.textContent = s.rows.length ? (q && s.o.count ? s.o.count(s.rows.length) : "") : x.pending || !q ? "" : s.o.none || "";
}
function cbPick(/** @type {CbState} */ s, /** @type {number} */ i) {
  const r = s.rows[i], o = s.o;
  if (!r || r.dis) return;
  if (r.hist) { s.input.value = r.text; s.input.focus(); s.input.dispatchEvent(new Event("input", { bubbles: true })); return; }      // a past text goes back in the field and is searched again
  const keep = o.pick ? o.pick(r, i) : (() => { s.input.value = cbTextOf(s, r); return undefined; })();
  if (o.kind) cbHistAdd(o.kind, cbTextOf(s, r));
  if (keep === "keep") return;
  cbClose(s); s.live.textContent = "";
  if (!o.pick) { s.input.focus(); s.input.setSelectionRange(s.input.value.length, s.input.value.length); }
}

/** the line under the field: the chip and the note */
function cbLine(/** @type {CbState} */ s) {
  if (s.line) return s.line;
  const line = s.line = document.createElement("div"); line.className = "combo-line"; line.hidden = true;
  const c = s.chipEl = document.createElement("span"); c.className = "combo-chip"; c.hidden = true;
  const m = s.noteEl = document.createElement("span"); m.className = "campo-msg"; m.id = "combo-note-" + s.n; m.setAttribute("role", "status"); m.setAttribute("aria-live", "polite"); m.hidden = true;
  line.append(c, m); s.input.after(line);
  return line;
}
/** The small chip that says what the text was read as ("formula", "m/z", "name"): the caller gives the word (from the engine, from an i18n key); empty hides it. */
function cbChip(/** @type {CbState} */ s, /** @type {string} */ text) {
  if (!text && !s.chipEl) return;
  const l = cbLine(s), c = /** @type {HTMLElement} */ (s.chipEl);
  c.textContent = text; c.hidden = !text;
  l.hidden = !text && !!(/** @type {HTMLElement} */ (s.noteEl)).hidden;
}
/** One calm note under the field, with the bad part of the text marked; never blocks. `null` clears it. */
function cbError(/** @type {CbState} */ s, /** @type {string | null} */ msg, /** @type {{ from: number, to: number } | undefined} */ span = undefined) {
  if (!msg && !s.noteEl) return;
  const l = cbLine(s), n = /** @type {HTMLElement} */ (s.noteEl);
  n.textContent = "";
  if (msg) {
    n.append(msg);
    if (span && span.to > span.from) { const m = document.createElement("mark"); m.className = "combo-bad"; m.textContent = s.input.value.slice(span.from, span.to); n.append(" ", m); }
    s.input.setAttribute("aria-invalid", "true"); s.input.setAttribute("aria-describedby", n.id);
  } else { s.input.removeAttribute("aria-invalid"); s.input.removeAttribute("aria-describedby"); }
  n.hidden = !msg;
  l.hidden = !msg && !!(/** @type {HTMLElement} */ (s.chipEl)).hidden;
}

/** The rows for the text in the field: `query` (free form), else `rows` for the trimmed text without the adduct after «[». */
function cbRun(/** @type {CbState} */ s) {
  const o = s.o, my = ++s.seq, v = s.input.value, q = v.trim();
  clearTimeout(s.wait); cbError(s, null); s.busy = false;
  if (q.length < (o.min ?? 1)) {
    if (!q && o.kind && cbHistRead(o.kind).length) cbShow(s, cbHistRead(o.kind).map(t => ({ text: t, hist: true })));
    else cbShow(s, []);
    return;
  }
  const api = { show: (/** @type {Bag[]} */ rs, /** @type {Bag} */ x) => cbShow(s, rs, x), close: () => cbClose(s), mark: (/** @type {number} */ i, /** @type {boolean} */ sc) => cbMark(s, i, sc), input: s.input };
  const go = async () => {
    s.busy = true;
    /** @type {any} */ let r;
    try { r = o.query ? await o.query(v, api) : o.rows ? await o.rows(q.split("[")[0].trim()) : []; } catch (_) { r = []; }
    if (my === s.seq) { s.busy = false; if (Array.isArray(r)) cbShow(s, r); }
  };
  if (o.delay) { s.wait = setTimeout(() => { s.last = go(); }, o.delay); s.busy = true; } else s.last = go();
}

function cbKey(/** @type {CbState} */ s, /** @type {KeyboardEvent} */ e) {
  if (e.isComposing) return;  // The input method owns candidate selection and dismissal.
  const o = s.o;
  if (o.before && o.before(e)) return;
  const eat = () => { e.preventDefault(); e.stopImmediatePropagation(); };
  const open = !s.ul.hidden && s.rows.length > 0, input = s.input;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    eat();
    if (!open) { cbRun(s); return; }
    cbMark(s, s.at < 0 ? (e.key === "ArrowDown" ? 0 : s.rows.length - 1) : s.at + (e.key === "ArrowDown" ? 1 : -1));
  } else if (e.key === "Enter") {
    if (!open && !(s.busy && o.autoMark) || (s.at < 0 && !s.busy)) return;      // autoMark: the first rows may still be on their way (the search box just opened)
    eat();
    if (s.busy) s.last.then(() => cbPick(s, s.at)); else cbPick(s, s.at);      // a fast typist: the rows of the last key first
  } else if (e.key === "Escape") {
    if (!s.ul.hidden || s.busy) { eat(); s.seq++; clearTimeout(s.wait); s.busy = false; cbClose(s); s.live.textContent = ""; }      // rows still on their way do not open the list after the Esc
    else if (input.value && (o.clearOnEsc ?? !input.closest("dialog"))) { eat(); input.value = ""; cbError(s, null); cbChip(s, ""); input.dispatchEvent(new Event("input", { bubbles: true })); }
  } else if (e.key === "Tab" && open) {
    if (o.tab === "mark") { eat(); cbMark(s, s.at + (e.shiftKey ? -1 : 1)); }
    else if (s.at >= 0) { eat(); cbPick(s, s.at); }
    else cbClose(s);
  }
}

/** the handlers on the field and its list; returns what `detach` takes away */
function cbWire(/** @type {CbState} */ s) {
  const { input, ul } = s, onInput = () => { s.at = cbStart(s); cbRun(s); }, onKey = (/** @type {KeyboardEvent} */ e) => cbKey(s, e);
  const onBlur = (s.o.blur ?? !s.own) === false ? null : () => { if (!ul.hidden) { cbClose(s); s.live.textContent = ""; } };
  input.addEventListener("input", onInput);
  input.addEventListener("keydown", onKey, true);
  if (onBlur) input.addEventListener("blur", onBlur);
  const row = (/** @type {Event} */ e) => /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("li[data-i]"));
  ul.addEventListener("mousedown", e => { if (row(e)) e.preventDefault(); });      // before the blur: the field keeps the focus
  ul.addEventListener("click", e => { const li = row(e); if (li) cbPick(s, +(li.dataset.i || 0)); });
  ul.addEventListener("pointermove", e => { const li = row(e); if (li && +(li.dataset.i || 0) !== s.at) cbMark(s, +(li.dataset.i || 0), false); });
  return () => {
    input.removeEventListener("input", onInput); input.removeEventListener("keydown", onKey, true);
    if (onBlur) input.removeEventListener("blur", onBlur);
  };
}

/**
 * Turns `input` into the combobox. Returns the handle (`show`, `close`, `mark`, `chip`, `error`, `remember`, `refresh`, `reset`, `detach`, `list`, `rows`, `index`).
 * @param {HTMLInputElement} input
 * @param {Bag} o rows(q) | query(text, api): the rows for a text (a heading row is `{heading}`); render(row, li); text(row): what a pick writes in the field;
 *   pick(row, i): runs on a pick (return "keep" to keep the list open); list, status, optionId(i), id, cls, label: the elements and ids the page already has;
 *   min, delay, kind (history), count(n), none, autoMark, tab ("accept" or "mark"), blur, before(e), ready()
 */
function cbAttach(input, o) {
  if (!document.getElementById("combo-style")) { const st = document.createElement("style"); st.id = "combo-style"; st.textContent = CB_CSS; document.head.appendChild(st); }
  const own = !o.list, ul = /** @type {HTMLElement} */ (o.list || document.createElement("ul"));
  if (own) { ul.id = o.id || "combo-" + (cbUid + 1); ul.className = o.cls || "combo-list"; ul.hidden = true; input.after(ul); }
  ul.setAttribute("role", "listbox"); if (o.label && !ul.hasAttribute("aria-labelledby")) ul.setAttribute("aria-label", o.label);
  const live = /** @type {HTMLElement} */ (o.status || document.createElement("div"));
  if (!o.status) { live.className = "combo-sr"; live.setAttribute("role", "status"); live.setAttribute("aria-live", "polite"); ul.after(live); }
  const was = ["role", "aria-autocomplete", "aria-controls", "aria-expanded", "aria-activedescendant", "aria-invalid", "aria-describedby", "autocomplete"].map(a => /** @type {[string, string | null]} */ ([a, input.getAttribute(a)]));
  input.setAttribute("role", "combobox"); input.setAttribute("aria-autocomplete", "list"); input.setAttribute("aria-controls", ul.id);
  input.setAttribute("aria-expanded", "false"); input.setAttribute("autocomplete", "off");
  /** @type {CbState} */
  const s = { o, input, ul, live, own, n: ++cbUid, rows: [], at: o.autoMark ? 0 : -1, seq: 0, busy: false, alive: true, last: Promise.resolve(), wait: undefined, line: null, chipEl: null, noteEl: null };
  const unwire = cbWire(s);
  if (o.ready) o.ready().then(() => { if (s.alive && document.activeElement === input) cbRun(s); }).catch(() => {});
  return {
    show: (/** @type {Bag[]} */ rs, /** @type {Bag} */ x) => cbShow(s, rs, x), close: () => cbClose(s), mark: (/** @type {number} */ i, /** @type {boolean} */ sc) => cbMark(s, i, sc),
    chip: (/** @type {string} */ t) => cbChip(s, t), error: (/** @type {string | null} */ m, /** @type {{ from: number, to: number }} */ sp) => cbError(s, m, sp),
    input, list: ul, status: live,
    /** the text goes to the history of the field kind (a caller that does its own pick) */
    remember: (/** @type {string} */ t) => { if (o.kind) cbHistAdd(o.kind, t); },
    refresh: () => cbRun(s), reset: () => { s.at = cbStart(s); },
    get rows() { return s.rows; }, get index() { return s.at; },
    detach() {
      s.alive = false; clearTimeout(s.wait); unwire();
      if (own) ul.remove(); else { ul.textContent = ""; ul.hidden = true; }
      if (!o.status) live.remove();
      if (s.line) s.line.remove();
      for (const [a, v] of was) if (v == null) input.removeAttribute(a); else input.setAttribute(a, v);
    }
  };
}
const COMBO = { attach: cbAttach };
if (typeof window !== "undefined") window.COMBO = COMBO;
