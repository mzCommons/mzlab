// @ts-strict
"use strict";
// The one text field with suggestions for the whole page (ARIA 1.2 combobox + listbox; no <datalist>: Safari and iPad draw it badly).
// Used by the search box (paletta.js), the question dialog and the names under the formula fields (explore.js ask, iso-form.js, xic-nomi.js),
// the molecule search (molecules-field.js) and Quick draw on top of it. Lazy: loadScript("combobox.js"). Guide: docs/agenti/combobox.md.
// The caller gives the rows (`rows` for a text, or `query` that may push them with `show`); the component has no reading logic: what a text is stays in Rust.
// Same keys everywhere: ↑ ↓ move (round), Enter uses the marked row, Esc closes the list only (a second Esc clears the field), Tab accepts the marked row.
const COMBO = (() => {
  const HIST_N = 10, HIST_KEY = "mzlab.combo.";
  const CSS = `.combo-line{display:flex;flex-wrap:wrap;align-items:center;gap:2px 8px;margin:2px 0}
.combo-line[hidden]{display:none}
.combo-chip{font-size:.75rem;line-height:1.4;border:1px solid var(--line);border-radius:999px;padding:0 8px;color:var(--ink);background:var(--bg);white-space:nowrap}
.combo-chip[hidden],.combo-line .campo-msg[hidden]{display:none}
.combo-line .campo-msg{flex:1 1 12em;min-width:0;font-size:.8125rem}
.combo-bad{background:none;color:var(--bad);font-family:monospace;text-decoration:underline wavy}
.combo-sr{position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap;border:0}
.combo-hist{color:var(--muted)}
.combo-list{list-style:none;margin:2px 0 0;padding:2px;max-height:11.5em;overflow:auto;border:1px solid var(--line);border-radius:6px;background:var(--panel);color:var(--ink)}
.combo-list[hidden]{display:none}
.combo-list li{display:flex;flex-wrap:wrap;gap:2px 10px;justify-content:space-between;align-items:center;min-height:24px;padding:2px 8px;border-radius:4px;cursor:pointer}
.combo-list li:hover{background:var(--soft)}
.combo-list li[aria-selected=true]{background:var(--sel);outline:2px solid var(--accent);outline-offset:-2px}
.combo-list .nm,.combo-list .fm{min-width:0;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.combo-list .fm{color:var(--muted);font-family:monospace}
@media (pointer:coarse){.combo-list li{min-height:40px}}`;
  let uid = 0;

  /** The last texts of a kind of field (localStorage, optional: the page works without it). */
  const histRead = (/** @type {string} */ kind) => { try { const a = JSON.parse(localStorage.getItem(HIST_KEY + kind) || "[]"); return Array.isArray(a) ? a.filter(x => typeof x === "string").slice(0, HIST_N) : []; } catch (_) { return []; } };
  const histAdd = (/** @type {string} */ kind, /** @type {string} */ text) => {
    const t = text.trim(); if (!t) return;
    try { localStorage.setItem(HIST_KEY + kind, JSON.stringify([t, ...histRead(kind).filter(x => x !== t)].slice(0, HIST_N))); } catch (_) { /* no storage */ }
  };

  /** The default look of a row: a name and, to the right, its formula (the names of the lists, the groups of Draw). */
  function plainRow(/** @type {Bag} */ r, /** @type {HTMLElement} */ li) {
    const n = document.createElement("span"), f = document.createElement("span");
    n.className = "nm"; n.textContent = r.name; f.className = "fm"; f.textContent = r.formula || ""; f.title = r.formula || "";
    li.append(n, f);
  }

  /**
   * Turns `input` into the combobox. Returns the handle (`show`, `close`, `mark`, `chip`, `error`, `remember`, `refresh`, `detach`, `list`).
   * @param {HTMLInputElement} input
   * @param {Bag} o rows(q) | query(text, api): the rows for a text (a heading row is `{heading}`); render(row, li); text(row): what a pick writes in the field;
   *   pick(row, i): runs on a pick (return "keep" to keep the list open); list, status, optionId(i), id, cls, label: the elements and ids the page already has;
   *   min, delay, skip(q), kind (history), count(n), none, autoMark, tab ("accept" or "mark"), blur, before(e), ready()
   */
  function attach(input, o) {
    if (!document.getElementById("combo-style")) { const st = document.createElement("style"); st.id = "combo-style"; st.textContent = CSS; document.head.appendChild(st); }
    const n0 = ++uid, own = !o.list, min = o.min ?? 1;
    const ul = /** @type {HTMLElement} */ (o.list || document.createElement("ul"));
    if (own) { ul.id = o.id || "combo-" + n0; ul.className = o.cls || "combo-list"; ul.hidden = true; input.after(ul); }
    ul.setAttribute("role", "listbox"); if (o.label && !ul.hasAttribute("aria-labelledby")) ul.setAttribute("aria-label", o.label);
    const live = /** @type {HTMLElement} */ (o.status || document.createElement("div"));
    if (!o.status) { live.className = "combo-sr"; live.setAttribute("role", "status"); live.setAttribute("aria-live", "polite"); ul.after(live); }
    const was = ["role", "aria-autocomplete", "aria-controls", "aria-expanded", "aria-activedescendant", "aria-invalid", "aria-describedby", "autocomplete"].map(a => /** @type {[string, string | null]} */ ([a, input.getAttribute(a)]));
    input.setAttribute("role", "combobox"); input.setAttribute("aria-autocomplete", "list"); input.setAttribute("aria-controls", ul.id);
    input.setAttribute("aria-expanded", "false"); input.setAttribute("autocomplete", "off");
    const optionId = o.optionId || ((/** @type {number} */ i) => `${ul.id}-o${i}`);
    /** a row of the history is its text; any other row is the caller's @param {Bag} r @param {HTMLElement} li */
    const render = (r, li) => {
      if (r.hist) { const s = document.createElement("span"); s.className = "nm combo-hist"; s.textContent = r.text; li.append(s); } else (o.render || plainRow)(r, li);
    };
    const textOf = (/** @type {Bag} */ r) => (o.text ? o.text(r) : r.text ?? r.name ?? "");
    /** @type {Bag[]} */ let rows = [];                // the options on screen (no headings)
    let at = o.autoMark ? 0 : -1, seq = 0, busy = false, alive = true, last = Promise.resolve();
    /** @type {ReturnType<typeof setTimeout> | undefined} */ let wait;
    /** @type {HTMLElement | null} */ let line = null, chipEl = null, noteEl = null;
    /** @param {number} i @param {boolean} [scroll] */
    function mark(i, scroll = true) {
      if (!rows.length) { at = -1; input.removeAttribute("aria-activedescendant"); return; }
      at = (i + rows.length) % rows.length;
      ul.querySelectorAll("li[role=option]").forEach(li => li.setAttribute("aria-selected", String(+(/** @type {HTMLElement} */ (li).dataset.i || 0) === at)));
      input.setAttribute("aria-activedescendant", optionId(at));
      const li = document.getElementById(optionId(at));
      if (li && scroll) li.scrollIntoView({ block: "nearest" });
    }
    function close() {
      rows = []; at = o.autoMark ? 0 : -1; ul.hidden = true; ul.textContent = "";
      input.setAttribute("aria-expanded", "false"); input.removeAttribute("aria-activedescendant");
    }
    /** The options in the list. `rs` may hold heading rows; `lead` is a node above the rows (a joke line, never an option); `pending`: more rows are coming. @param {Bag[]} rs @param {{ lead?: Node | null, pending?: boolean }} [x] */
    function show(rs, x = {}) {
      if (!alive) return;
      ul.textContent = ""; rows = [];
      if (x.lead) ul.append(x.lead);
      for (const r of rs) {
        const li = document.createElement("li");
        if (r.heading != null) { li.setAttribute("role", "presentation"); li.className = o.headingClass || "combo-h"; li.textContent = r.heading; ul.append(li); continue; }
        const i = rows.push(r) - 1;
        li.id = optionId(i); li.dataset.i = String(i); li.setAttribute("role", "option"); li.setAttribute("aria-selected", "false");
        if (r.dis) { li.setAttribute("aria-disabled", "true"); li.title = r.dis; } else if (r.title) li.title = r.title;
        render(r, li); ul.append(li);
      }
      const q = input.value.trim();
      ul.hidden = !rows.length && !x.lead;
      input.setAttribute("aria-expanded", String(rows.length > 0));
      at = Math.min(at, rows.length - 1);
      if (o.autoMark && at < 0 && rows.length) at = 0;
      if (at >= 0) mark(at, false); else input.removeAttribute("aria-activedescendant");
      live.textContent = rows.length ? (q && o.count ? o.count(rows.length) : "") : x.pending || !q ? "" : o.none || "";
    }
    function pickAt(/** @type {number} */ i) {
      const r = rows[i];
      if (!r || r.dis) return;
      if (r.hist) { input.value = r.text; input.focus(); input.dispatchEvent(new Event("input", { bubbles: true })); return; }      // a past text goes back in the field and is searched again
      const keep = o.pick ? o.pick(r, i) : (() => { input.value = textOf(r); return undefined; })();
      if (o.kind && !r.hist) histAdd(o.kind, textOf(r));
      if (keep === "keep") return;
      close(); live.textContent = "";
      if (!o.pick) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
    }
    function history() {
      const h = o.kind ? histRead(o.kind) : [];
      show(h.map(t => ({ text: t, hist: true })));
    }
    const api = { show, close, mark, pick: pickAt, input };
    function run() {
      const my = ++seq, v = input.value, q = v.trim();
      clearTimeout(wait); error(null); busy = false;
      if (q.length < min || (o.skip && o.skip(q))) { if (!q && o.kind && histRead(o.kind).length) history(); else { show([]); } return; }
      const go = async () => {
        busy = true;
        /** @type {any} */ let r;
        try { r = o.query ? await o.query(v, api) : o.rows ? await o.rows(q.split("[")[0].trim()) : []; } catch (_) { r = []; }
        if (my === seq) { busy = false; if (Array.isArray(r)) show(r); }
      };
      if (o.delay) { wait = setTimeout(() => { last = go(); }, o.delay); busy = true; } else last = go();
    }
    const onInput = () => { at = o.autoMark ? 0 : -1; run(); };
    function onKey(/** @type {KeyboardEvent} */ e) {
      if (o.before && o.before(e)) return;
      const eat = () => { e.preventDefault(); e.stopImmediatePropagation(); };
      const open = !ul.hidden && rows.length > 0;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        eat();
        if (!open) { run(); return; }
        mark(at < 0 ? (e.key === "ArrowDown" ? 0 : rows.length - 1) : at + (e.key === "ArrowDown" ? 1 : -1));
      } else if (e.key === "Enter") {
        if (!open || (at < 0 && !busy)) return;
        eat();
        // a fast typist: the rows of the last key first
        if (busy) last.then(() => pickAt(at)); else pickAt(at);
      } else if (e.key === "Escape") {
        if (open || !ul.hidden) { eat(); close(); live.textContent = ""; }
        else if (input.value && o.clearOnEsc !== false) { eat(); input.value = ""; error(null); chip(""); input.dispatchEvent(new Event("input", { bubbles: true })); }
      } else if (e.key === "Tab" && open) {
        if (o.tab === "mark") { eat(); mark(at + (e.shiftKey ? -1 : 1)); }
        else if (at >= 0) { eat(); pickAt(at); }
        else close();
      }
    }
    /** the line under the field: the chip and the note @returns {HTMLElement} */
    function lineEl() {
      if (line) return line;
      line = document.createElement("div"); line.className = "combo-line"; line.hidden = true;
      chipEl = document.createElement("span"); chipEl.className = "combo-chip"; chipEl.hidden = true;
      noteEl = document.createElement("span"); noteEl.className = "campo-msg"; noteEl.id = "combo-note-" + n0; noteEl.setAttribute("role", "status"); noteEl.setAttribute("aria-live", "polite"); noteEl.hidden = true;
      line.append(chipEl, noteEl); input.after(line);
      return line;
    }
    /** The small chip that says what the text was read as ("formula", "m/z", "name"): the caller gives the word (from the engine, from an i18n key); empty hides it. @param {string} text */
    function chip(text) {
      if (!text && !chipEl) return;
      const l = lineEl(); /** @type {HTMLElement} */ (chipEl).textContent = text; /** @type {HTMLElement} */ (chipEl).hidden = !text;
      l.hidden = !text && /** @type {HTMLElement} */ (noteEl).hidden;
    }
    /** One calm note under the field, with the bad part of the text marked; never blocks. `null` clears it. @param {string | null} msg @param {{ from: number, to: number }} [span] */
    function error(msg, span) {
      if (!msg && !noteEl) return;
      const l = lineEl(), n = /** @type {HTMLElement} */ (noteEl);
      n.textContent = "";
      if (msg) {
        n.append(msg);
        if (span && span.to > span.from) { const m = document.createElement("mark"); m.className = "combo-bad"; m.textContent = input.value.slice(span.from, span.to); n.append(" ", m); }
        input.setAttribute("aria-invalid", "true"); input.setAttribute("aria-describedby", n.id);
      } else { input.removeAttribute("aria-invalid"); input.removeAttribute("aria-describedby"); }
      n.hidden = !msg;
      l.hidden = !msg && /** @type {HTMLElement} */ (chipEl).hidden;
    }
    input.addEventListener("input", onInput);
    input.addEventListener("keydown", onKey, true);
    /** @type {((e: Event) => void) | null} */ const onBlur = (o.blur ?? !own) === false ? null : () => { if (!ul.hidden) { close(); live.textContent = ""; } };
    if (onBlur) input.addEventListener("blur", onBlur);
    const mouse = (/** @type {Event} */ e) => /** @type {HTMLElement | null} */ (/** @type {HTMLElement} */ (e.target).closest("li[data-i]"));
    ul.addEventListener("mousedown", e => { if (mouse(e)) e.preventDefault(); });      // before the blur: the field keeps the focus
    ul.addEventListener("click", e => { const li = mouse(e); if (li) pickAt(+(li.dataset.i || 0)); });
    ul.addEventListener("pointermove", e => { const li = mouse(e); if (li && +(li.dataset.i || 0) !== at) mark(+(li.dataset.i || 0), false); });
    if (o.ready) o.ready().then(() => { if (alive && document.activeElement === input) run(); }).catch(() => {});
    return {
      show, close, mark, chip, error, input, list: ul, status: live,
      /** the text goes to the history of the field kind (a caller that does its own pick) */
      remember: (/** @type {string} */ t) => { if (o.kind) histAdd(o.kind, t); },
      refresh: run, reset: () => { at = o.autoMark ? 0 : -1; },
      get rows() { return rows; }, get index() { return at; },
      detach() {
        alive = false; clearTimeout(wait); input.removeEventListener("input", onInput); input.removeEventListener("keydown", onKey, true);
        if (onBlur) input.removeEventListener("blur", onBlur);
        if (own) ul.remove(); else { ul.textContent = ""; ul.hidden = true; }
        if (!o.status) live.remove();
        if (line) line.remove();
        for (const [a, v] of was) if (v == null) input.removeAttribute(a); else input.setAttribute(a, v);
      }
    };
  }
  return { attach };
})();

if (typeof window !== "undefined") window.COMBO = COMBO;
