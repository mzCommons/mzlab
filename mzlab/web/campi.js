// @ts-check
// One gate for typed numbers (<input type=number> or data-num) before the field's handlers: a refused text gets its old value back and one calm note.
// Last block: ↑ ↓ and Enter walk a column of fields (a table column, or every `data-col` field of one name).
// data-num, space-separated: «a:b» bounds, «>a» exclusive, «i» integer, «v» empty allowed, last «a» auto, «<=ID» / «>=ID» against field #ID.
(() => {
  /** @type {WeakMap<HTMLInputElement, string>} */
  const last = new WeakMap(), fed = new WeakSet();   // the value before the first key of an edit; an edit live handlers saw
  /** number | null (empty) | NaN (letters, «1,2.3», 1e999) @param {unknown} t */
  function num(t) {
    const s = String(t ?? "").trim().replace(/−/g, "-"), c = s.split(",").length - 1;
    if (s === "") return null;
    if (c > 1 || (c && s.includes("."))) return NaN;
    const d = s.replace(",", "."), v = Number(d);
    return /^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(d) && isFinite(v) ? v : NaN;
  }
  /** @param {HTMLInputElement} x */
  function spec(x) {
    const n = (/** @type {any} */ a) => (a == null || a === "" || !isFinite(+a) ? null : +a), r = x.dataset.num;
    const o = { lo: n(x.getAttribute("min")), hi: n(x.getAttribute("max")), gt: /** @type {number | null} */ (null), int: false, empty: r == null, le: "", ge: "" };
    for (const t of (r || "").split(" ")) {
      if (t === "i") o.int = true; else if (t === "v") o.empty = true;
      else if (t.startsWith("<=")) o.le = t.slice(2); else if (t.startsWith(">=")) o.ge = t.slice(2);
      else if (t[0] === ">") o.gt = n(t.slice(1));
      else if (t.includes(":")) { const [a, b] = t.split(":"); o.lo = n(a); o.hi = n(b); }
    }
    return o;
  }
  /** the refusal text, or "" @param {HTMLInputElement} x */
  function why(x) {
    const s = spec(x), v = num(x.value), T = I18N.t;
    const ot = (/** @type {string} */ id) => id ? num(/** @type {any} */ (document.getElementById(id))?.value) : null;
    if (/ a$/.test(x.dataset.num ?? "") && /^ *auto *$/i.test(x.value)) return "";
    if (x.validity.badInput || Number.isNaN(v)) return T("campo.num");
    if (v === null) return s.empty ? "" : T("campo.empty");
    if (s.int && !Number.isInteger(v)) return T("campo.int");
    if (s.gt != null && v <= s.gt) return T("campo.gt", { a: s.gt });
    if ((s.lo != null && v < s.lo) || (s.hi != null && v > s.hi))
      return s.lo != null && s.hi != null ? T("campo.range", { a: s.lo, b: s.hi }) : s.lo != null ? T("campo.min", { a: s.lo }) : T("campo.max", { b: s.hi });
    const le = ot(s.le), ge = ot(s.ge);
    return (le != null && v > le) || (ge != null && v < ge) ? T("campo.order") : "";
  }
  /** under the panel header (in its popover), else after the label; set after a clear so it is read again @param {string} msg @param {HTMLElement} x */
  function note(msg, x) {
    const pnl = /** @type {HTMLElement | null} */ (x.closest(".pnl")), pop = x.closest(".cpop, .sp-pop"), box = pop || pnl, at = x.closest("label") || x;
    /** @type {any} */
    let m = box ? box.querySelector(":scope > .xr-msg") : at.nextElementSibling?.classList.contains("campo-msg") ? at.nextElementSibling : null;
    if (!m) {
      m = document.createElement(box ? "div" : "span"); m.className = box ? (pop ? "xr-msg xr-in" : "xr-msg") : "campo-msg";
      m.setAttribute("role", "status"); m.setAttribute("aria-live", "polite");
      if (box) box.appendChild(m); else at.after(m);
    }
    const hd = pnl && !pop ? /** @type {HTMLElement | null} */ (pnl.querySelector(".hd")) : null, el = m;
    if (hd) el.style.top = hd.offsetTop + hd.offsetHeight + 2 + "px";
    el.hidden = false; el.textContent = "";
    setTimeout(() => { el.textContent = msg; }, 20);
    clearTimeout(el._t); el._t = setTimeout(() => { el.hidden = true; x.removeAttribute("aria-invalid"); }, 6000);
  }
  // A table drawn again under a text field being typed in loses the text (Firefox, Safari) or gives it to another row (Chrome), so the redraw waits.
  const typing = new WeakSet();   // typed in, no change event yet
  /** @type {(() => void) | null} */
  let owed = null;
  // a long table is drawn in pieces and its fields are wired with the last one: a change made before that is said again then
  const late = new Set();
  document.addEventListener("change", e => {
    const x = /** @type {any} */ (e.target);
    if (x.onchange || !x.matches?.("#flist [data-k], #flist [data-xk], #tunit, #cunit")) return;
    late.add(x);
    const again = (/** @type {number} */ left) => {
      if (!x.onchange && x.isConnected && left) return FRAME.next(() => again(left - 1));
      late.delete(x);
      if (x.onchange && x.isConnected) x.dispatchEvent(new Event("change", { bubbles: true }));
      if (owed) later();
    };
    FRAME.next(() => again(600));
  }, true);
  document.addEventListener("input", e => { if (e.target) typing.add(e.target); }, true);
  document.addEventListener("change", e => { if (e.target) typing.delete(e.target); }, true);
  const later = () => setTimeout(() => {
    const draw = owed, at = document.activeElement, label = at?.getAttribute("aria-label");
    if (!draw) return;
    draw();
    // the field the user went to was drawn again: the focus goes back to it
    if (!at || at.isConnected || !label) return;
    const x = /** @type {any} */ (document.querySelector(`${at.tagName}[aria-label="${CSS.escape(label)}"]`));
    x?.focus(); if (x?.type === "text") x.setSelectionRange(x.value.length, x.value.length);
  }, 0);
  /** true = `box` is being used (a field typed in, a press not yet released): `draw` runs after that @param {Element | null} box @param {() => void} draw */
  function hold(box, draw) {
    const a = /** @type {HTMLInputElement} */ (document.activeElement);
    // pressed (a redraw would take the click away) or holding a change its field has not heard yet
    if (FRAME.held(box, later) || [...late].some(x => box?.contains(x))) { owed = draw; return true; }
    owed = null;
    // a number field with half a number («1e») has an empty value
    if (!(box?.contains(a) && (a.type === "text" || a.type === "number") && typing.has(a) && (a.value !== a.defaultValue || a.validity.badInput))) return false;
    owed = draw;
    a.addEventListener("blur", later, { once: true });
    return true;
  }
  /** @param {any} t @returns {HTMLInputElement | null} */
  const field = t => t instanceof HTMLInputElement && (t.type === "number" || t.dataset.num != null) ? t : null;
  /** @param {HTMLInputElement} x @param {string} msg */
  function refuse(x, msg) {
    x.value = last.get(x) ?? x.defaultValue; x.setAttribute("aria-invalid", "true");
    if (fed.has(x)) x.dispatchEvent(new Event("input", { bubbles: true }));   // live views follow the value that is back
    last.delete(x); fed.delete(x); note(msg, x);
  }
  const on = (/** @type {string} */ k, /** @type {(e: any, x: HTMLInputElement) => void} */ f) => document.addEventListener(k, e => { const x = field(e.target); if (x) f(e, x); }, true);
  on("focusin", (e, x) => { if (x.type !== "number") { x.inputMode ||= "decimal"; x.autocomplete = "off"; } last.delete(x); });
  on("beforeinput", (e, x) => { if (!last.has(x)) last.set(x, x.value); });
  // <input type=number> drops the comma (Chrome, Safari in English: «7,5» = 75) or calls the text invalid (Firefox): a decimal comma goes in as a point, as in the data-num fields
  const point = (/** @type {Event} */ e, /** @type {HTMLInputElement} */ x, /** @type {string | null} */ t) => {
    if (x.type !== "number" || x.readOnly || !t?.includes(",") || (t !== "," && !num(t) && num(t) !== 0)) return;
    e.preventDefault(); document.execCommand("insertText", false, t.trim().replace(",", "."));
  };
  on("keydown", (e, x) => { if (e.key === "," && !e.ctrlKey && !e.metaKey && !e.altKey) point(e, x, ","); });   // Safari in English: a refused key gives no beforeinput
  on("beforeinput", (e, x) => point(e, x, e.data));                                                            // paste, on-screen keyboards
  on("input", (e, x) => { if (!e.isTrusted) return; if (why(x)) e.stopImmediatePropagation(); else fed.add(x); });
  on("change", (e, x) => { const m = why(x); if (!m) { last.delete(x); fed.delete(x); x.removeAttribute("aria-invalid"); } else { e.stopImmediatePropagation(); refuse(x, m); } });
  // Enter submits a form without a change
  document.addEventListener("submit", e => {
    const x = [.../** @type {HTMLFormElement} */ (e.target).querySelectorAll("input")].map(field).find(i => i && why(i));
    if (x) { e.preventDefault(); e.stopImmediatePropagation(); refuse(x, why(x)); x.focus(); }
  }, true);
  /** @type {any} */ (window).CAMPI = { num, note, why, spec, hold };
})();
// Typing down a list: Enter and ↓ go to the field below, Shift+Enter and ↑ to the one above, with its text selected.
// A column is the same cell of a table, or every field with the same data-col. A widget that used the key (defaultPrevented) keeps it.
(() => {
  /** @param {Element | null} x @returns {x is HTMLInputElement} */
  const typed = x => x instanceof HTMLInputElement && (x.type === "text" || x.type === "number") &&
    !x.matches("[list],[role=combobox],[aria-autocomplete],[aria-expanded]");
  /** @param {HTMLInputElement} x the fields of its column, itself among them, in page order */
  function column(x) {
    const usable = (/** @type {Element} */ i) => i === x || (typed(i) && !i.disabled && !i.readOnly && i.getClientRects().length > 0);
    if (x.dataset.col) return [...document.querySelectorAll(`input[data-col="${CSS.escape(x.dataset.col)}"]`)].filter(usable);
    const cell = x.closest("td"), table = cell?.closest("table");
    if (!cell || !table) return [];
    const at = cell.cellIndex, n = [...cell.querySelectorAll("input")].indexOf(x);
    return [...table.rows].map(r => r.cells[at]?.querySelectorAll("input")[n]).filter(i => !!i && usable(i));
  }
  /** the field a key has just reached: a table that draws itself again after the edit puts the caret at the end, so it is selected once more */
  let reached = /** @type {{ el: HTMLInputElement, label: string, until: number } | null} */ (null);
  document.addEventListener("keydown", e => {
    reached = null;
    const x = /** @type {Element} */ (e.target), enter = e.key === "Enter";
    if (e.defaultPrevented || e.isComposing || e.ctrlKey || e.metaKey || e.altKey || !typed(x)) return;
    if (!enter && (e.shiftKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown"))) return;
    const fields = column(x);
    if (!fields.length) return;
    const next = /** @type {HTMLInputElement | undefined} */ (fields[fields.indexOf(x) + (e.key === "ArrowUp" || e.shiftKey ? -1 : 1)]);
    // the arrows never step a number in a list; at the end of one, Enter still commits as usual
    if (!enter && (next || x.type === "number")) e.preventDefault();
    if (!next) return;
    e.preventDefault();
    reached = { el: next, label: next.getAttribute("aria-label") || "", until: Date.now() + 1000 };
    next.focus();
    next.select();
  });
  document.addEventListener("pointerdown", () => { reached = null; }, true);
  document.addEventListener("focusin", e => {
    const x = /** @type {Element} */ (e.target), r = reached;
    if (!r || x === r.el || !r.label || Date.now() > r.until || !typed(x) || x.getAttribute("aria-label") !== r.label) return;
    r.el = x;
    queueMicrotask(() => x.select());      // after the code that focused it has placed its caret
  });
})();
