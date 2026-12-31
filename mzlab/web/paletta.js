// @ts-strict
// @ts-check
"use strict";
// Search box (the 🔍 button of the toolbar, Ctrl+K / ⌘K): one field for commands, numbers and formulas.
// Words are looked up among the commands of BARRA.commands by the engine (name, label, keywords; letters in order, one typo); a number or a
// formula also gets "compatible with" rows from ricerca.js (shown above the commands). Empty: first what is not in the bar at this width, then the recent commands.
// Enter runs, ↑ ↓ move, Tab moves the mark too, Esc closes (keys only, no printed hint). The keys, the list and the screen-reader line are the page's combobox
// (combobox.js); this file gives the rows. The list of commands is the one of barra.js: nothing is registered here.

// Pure helpers of the box, outside the module closure (the closure keeps only the state and the DOM).
const PAL_GROUPS = ["tools", "hr", "panel", "graphs", "app"], PAL_RECENT = "mzlab.pal.recent", PAL_RECENT_N = 5;
const palGroupOf = (/** @type {any} */ c) => (c.group || (c.item || c.hr ? "hr" : "tools"));
const palKw = (/** @type {any} */ c) => I18N.t(`cmd.${c.id}.kw`);

// The engine (Rust, `cmd-fuzzy/1`) scores every command: each word of the query must be in the name, the short label or the keywords,
// in order but not side by side ("intgr"), or one typo away ("xci"); exact words first, then the recent commands, then the group order.
const palPlain = (/** @type {unknown} */ s) => String(s == null ? "" : s).normalize("NFD").replace(/[̀-ͯ]/g, "");
async function palSearch(/** @type {string} */ q, /** @type {any[]} */ cands) {
  const body = { q: palPlain(q), recent: palRecentIds(), items: cands.map(c => ({ id: c.id, name: palPlain(BARRA.name(c)), label: palPlain(BARRA.lab(c)), kw: palPlain(palKw(c)), group: PAL_GROUPS.indexOf(palGroupOf(c)) })) };
  try {
    const r = await (await fetch("api/cmd_fuzzy", { method: "POST", body: JSON.stringify(body) })).json();
    const byId = new Map(cands.map(c => [c.id, c]));
    return (r.hits || []).map((/** @type {any} */ h) => byId.get(h.id)).filter(Boolean);
  } catch (_) { return []; }   // no engine for this route (reference engine of the tests): no command is listed
}

// recent commands (ids in localStorage, optional: the page works without it)
const palRecentIds = () => { try { const a = JSON.parse(localStorage.getItem(PAL_RECENT) || "[]"); return Array.isArray(a) ? a.filter(x => typeof x === "string") : []; } catch (_) { return []; } };
const palRemember = (/** @type {string} */ id) => { try { localStorage.setItem(PAL_RECENT, JSON.stringify([id, ...palRecentIds().filter(x => x !== id)].slice(0, PAL_RECENT_N))); } catch (_) { /* no storage */ } };

// the key of a command that is also an action of the registry (field `azione`): the text of its shortcut, as the system writes it
const palKey = (/** @type {any} */ c) => { const a = c.azione && typeof AZIONI !== "undefined" ? AZIONI.get(c.azione) : null; return a && a.shortcut ? `<kbd class="pal-k">${EH(AZIONI.keyText(a.shortcut))}</kbd>` : ""; };

// a selectable row: icon, text (html), tail (html), accessible name, action
// a command the open files cannot run stays in the list, grey, its reason in place of the group (BARRA.why)
const palCmdRow = (/** @type {any} */ c) => { const dis = BARRA.why(c); return { ic: c.ic(), html: EH(BARRA.name(c)), dis, tail: palKey(c) + `<span class="pal-g">${EH(dis || I18N.t(`pal.grp.${palGroupOf(c)}`))}</span>`, run: () => { if (!c.teo) palRemember(c.id); c.run(); } }; };
const palResRow = (/** @type {any} */ r) => ({ ic: r.ic, html: r.html, tail: (r.chip ? `<span class="pal-c">${EH(r.chip)}</span>` : "") + (r.detail ? `<span class="pal-g">${EH(r.detail)}</span>` : ""), run: r.run, raw: r.raw, detail: r.detail, expand: r.expand ? r.expand.map(palResRow) : null });

// the blocks with a row that has «expand» (the other ions) replaced by its rows
const palExpanded = (/** @type {{title: string, rows: any[]}[]} */ blocks, /** @type {any} */ r) => blocks.map(b => ({ ...b, rows: b.rows.flatMap(x => x === r ? r.expand : [x]) }));

// ---- row actions (search-actions.js, lazy). Tab or → on a marked result (or pinned search) opens its actions in the list; ← goes back; Esc closes the box.
const palA = { on: false, back: /** @type {any} */ (null) };
const palStar = '<svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true" focusable="false"><path d="M8 1.8l1.9 4 4.3.5-3.2 2.9.9 4.3L8 11.4 4.1 13.5 5 9.2 1.8 6.3l4.3-.5z"/></svg>';
/** The pinned searches as a block of rows (shown first when the field is empty); null when there are none. */
function palPinBlock() {
  const a = window.SEARCHACT ? SEARCHACT.pins() : [];
  return a.length ? { title: I18N.t("pal.grp.pinned"), rows: a.map(q => ({ ic: palStar, html: EH(q), tail: "", pin: q, run: () => { /* a pick fills the field (palPick) */ } })) } : null;
}
/** Each row of a group of results knows its group (for «copy the group»). */
const palGrp = (/** @type {any[]} */ rows) => rows.map(r => ({ ...r, grp: rows }));
/** A pick on a pinned search puts it in the field and searches it; an action that keeps the box open runs here. True when the pick is done. */
function palPick(/** @type {any} */ r, /** @type {HTMLInputElement} */ input) {
  if (r.stay) { r.run(); return true; }
  if (r.pin == null) return false;
  input.value = r.pin; input.dispatchEvent(new Event("input", { bubbles: true }));
  return true;
}
/** The actions of a marked row, as rows of the list; [] when it has none. */
function palActRows(/** @type {any} */ row, /** @type {HTMLInputElement} */ input, /** @type {(q: string) => void} */ render) {
  if (!row || !window.SEARCHACT) return [];
  const use = (/** @type {string} */ q) => { input.value = q; input.dispatchEvent(new Event("input", { bubbles: true })); };
  const hr = typeof window.TBL_HR === "function" ? !!window.TBL_HR() : false;
  const list = row.pin != null ? SEARCHACT.forPin(row, () => render(input.value), use) : SEARCHACT.forRow(row, hr);
  return list.map((/** @type {any} */ a) => ({ ic: "", html: EH(a.label), tail: "", run: a.run, stay: a.stay }));
}
/** Keys of the box. Esc closes it all; Tab or → (the caret at the end) on a row with actions opens them; ← leaves them; any other key is the combobox's. True when handled. */
function palKeys(/** @type {KeyboardEvent} */ e, /** @type {any} */ combo, /** @type {HTMLInputElement} */ input, /** @type {(q: string) => void} */ render, /** @type {() => void} */ close, /** @type {() => any} */ shown, /** @type {(b: any) => void} */ paint) {
  const eat = () => { e.preventDefault(); e.stopPropagation(); };
  if (e.key === "Escape") { eat(); close(); return true; }
  if (palA.on) { if (e.key !== "ArrowLeft") return false; eat(); palA.on = false; paint(palA.back.blocks); combo.mark(palA.back.at, true); return true; }
  // Back out of the first result to the star. Other rows keep their previous-row key.
  if (e.key === "Tab" && e.shiftKey && combo.index <= 0) {
    const pin = document.getElementById("pal-pin");
    if (pin && !pin.hidden) { eat(); pin.focus(); return true; }
  }
  const end = input.selectionStart === input.value.length && input.selectionEnd === input.value.length;
  if (!((e.key === "ArrowRight" && end) || (e.key === "Tab" && !e.shiftKey))) return false;
  const row = combo.rows[combo.index], acts = palActRows(row, input, render);
  if (!acts.length) return false;
  eat(); palA.back = { blocks: shown(), at: combo.index }; palA.on = true;
  combo.show([{ heading: row.pin != null ? row.pin : SEARCHACT.plain(row.html) }, ...acts]);
  combo.status.textContent = I18N.t("pal.act.count", { n: acts.length });
  combo.mark(0, true);
  return true;
}
/** Once the lazy file is there: the ☆ button and the line a screen reader hears about the actions. */
function palMount(/** @type {HTMLInputElement} */ input, /** @type {() => void} */ again) {
  if (!window.SEARCHACT || document.getElementById("pal-pin")) return;
  input.setAttribute("aria-description", I18N.t("pal.act.keys"));
  const p = SEARCHACT.mountPin(input, again); p.button.id = "pal-pin"; p.sync();
  p.button.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => {
    if (e.key === "Tab") { e.preventDefault(); input.focus(); }
  });
}

// blocks [{title, rows}] -> the rows of the combobox (a group title only with several blocks or an empty query, as a heading row) and the «nothing found» line
function palList(/** @type {{title: string, rows: any[]}[]} */ blocks, /** @type {string} */ query, /** @type {boolean} */ pending) {
  const full = blocks.filter(b => b.rows.length), items = [];
  for (const b of full) {
    // a group of results has a small «Copy» button: the group as TSV (the keyboard has it among the actions of a row)
    const act = window.SEARCHACT && SEARCHACT.copyable(b.rows) ? { label: I18N.t("pal.act.copyGroupShort"), run: () => ricCopy(SEARCHACT.tsv(b.rows)) } : null;
    if (full.length > 1 || !query) items.push({ heading: b.title, act });
    items.push(...b.rows);
  }
  // the «nothing found» line lives outside the listbox, which must hold options only
  const note = query && !items.length && !pending ? I18N.t("pal.empty") : "";
  return { items, note };
}

// the inside of a row: icon, text (html), tail (html); the html is built from escaped parts (EH) by the row makers above
function palRowHtml(/** @type {any} */ r, /** @type {HTMLElement} */ li) {
  const inner = '<span class="pal-i" aria-hidden="true">' + r.ic + '</span><span class="pal-t">' + r.html + "</span>" + r.tail;
  li.innerHTML = inner;
}

const PALETTE = (() => {
  let box = null, input = null, note = null, combo = null;
  let shown = [];      // the blocks on screen
  let prev = null;
  let seq = 0, timer = 0;
  const MAX_CMD = 12;

  const t = (k, p) => I18N.t(k, p);

  function candidates() {
    return BARRA.commands.filter(c => c.run && !c.items && !c.link && c.id !== "search" && BARRA.visible(c, true));      // found with any data: what the files cannot do is a grey row with the reason
  }
  const search = q => palSearch(q, candidates());

  function build() {
    box = document.createElement("div");
    box.id = "paletta";
    box.hidden = true;
    box.setAttribute("role", "dialog");
    box.setAttribute("aria-modal", "true");
    box.setAttribute("aria-label", t("pal.title"));
    box.innerHTML = `<div class="pal-b"><input type="text" id="pal-in" role="combobox" aria-expanded="false" aria-controls="pal-l" aria-autocomplete="list" aria-label="${EH(t("pal.title"))}" placeholder="${EH(t("pal.placeholder"))}" autocomplete="off" autocapitalize="off" spellcheck="false">` +
      `<ul id="pal-l" role="listbox" aria-label="${EH(t("pal.title"))}"></ul><div id="pal-e" class="pal-e"></div><span id="pal-n" role="status" aria-live="polite" class="pal-sr"></span></div>`;
    document.body.appendChild(box);
    input = box.querySelector("#pal-in");
    note = box.querySelector("#pal-e");
    combo = COMBO.attach(input, {
      list: box.querySelector("#pal-l"), status: box.querySelector("#pal-n"), optionId: i => "pal-o-" + i, headingClass: "pal-h",
      min: 0, autoMark: true, tab: "mark", blur: false, count: n => t("pal.count", { n }), none: t("pal.empty"),
      render: palRowHtml, query: q => render(q), pick: (r, i) => run(r, i),
      before: e => palKeys(e, combo, input, render, () => close(true), () => shown, b => paint(b, false)),      // Esc closes the whole box
    });
    box.addEventListener("pointerdown", e => { if (e.target === box) close(true); });
  }

  function paint(blocks, pending) {
    shown = blocks;
    const r = palList(blocks, input.value.trim(), pending);
    const egg = window.EGGS ? EGGS.lineHtml(input.value) : "";      // EGGS: a joke line above the rows, never an option
    let lead = null;
    if (egg) { const tpl = document.createElement("template"); tpl.innerHTML = egg; lead = tpl.content; }
    combo.show(r.items, { lead, pending });
    note.textContent = window.EGGS ? EGGS.empty(r.note) : r.note;
  }

  async function render(q) {
    const my = ++seq, s = q.trim(); palA.on = false;
    clearTimeout(timer);
    combo.reset(); combo.chip("");
    const found = s ? await search(q) : [];
    if (my !== seq) return;
    const outIds = new Set(s ? [] : BARRA.notInBar().map(c => c.id));
    const cmds = s ? found.slice(0, MAX_CMD).map(palCmdRow) : palRecentIds().filter(id => !outIds.has(id)).map(id => candidates().find(c => c.id === id)).filter(Boolean).map(palCmdRow);
    const out = s ? [] : BARRA.notInBar().map(palCmdRow);      // the tools and links that are not in the bar at this width come first
    const cmdBlock = { title: t(s ? "pal.grp.commands" : "pal.grp.recent"), rows: cmds };
    const rich = s && window.RICERCA;      // the engine reads the text (search/1): a number, a formula, a jump, or a name of the lists (rows below the commands)
    const pin = s ? null : palPinBlock();      // pinned searches first when the field is empty
    paint([...(pin ? [pin] : []), ...(out.length ? [{ title: t("pal.grp.notinbar"), rows: out }] : []), cmdBlock], !!rich);
    if (!rich) return;
    // numbers and formulas ask the engine: a short wait so that a fast typist does not send every key
    timer = window.setTimeout(async () => {
      const r = await RICERCA.risultati(s);
      if (my !== seq) return;
      const blk = g => ({ title: g.title, rows: palGrp(g.rows.map(palResRow)) });
      paint(r.kind === "word" ? [cmdBlock, ...r.groups.map(blk)] : [...r.groups.map(blk), cmdBlock], false);
      const first = r.kind === "word" ? null : r.groups.flatMap(g => g.rows).find(x => x.chip);      // what the text was read as: the chip of its first row
      combo.chip(first ? first.chip : "");
    }, 150);
  }

  function run(r, i) {
    if (!r || r.dis) return;      // what the open files cannot do: the reason is on the row, nothing runs
    if (palPick(r, input)) return "keep";
    if (r.expand) { paint(palExpanded(shown, r), false); combo.mark(i, false); return "keep"; }      // «other ions»: shown in place, the box stays open
    close(false);
    setTimeout(() => { if (prev && document.contains(prev)) { try { prev.focus({ preventScroll: true }); } catch (_) { /* gone */ } } r.run(); }, 0);
  }

  function open() {
    // A dialog may have opened while the palette or combobox script was loading.
    if (document.querySelector("dialog:modal")) return Promise.resolve();
    if (typeof COMBO === "undefined") return loadScript("combobox.js").then(open);      // the field and its list are the page's combobox (lazy)
    loadScript("ricerca.js").catch(e => console.error(e));
    loadScript("search-commands.js").then(() => { if (box && !box.hidden && input.value) render(input.value); }).catch(e => console.error(e));      // the commands only this box lists
    loadScript("m:eggs.js").then(() => { if (box && !box.hidden && input.value) render(input.value); }).catch(e => console.error(e));      // EGGS      // the results part: not in the start-up list, there before the first key is typed
    if (!box) build();
    loadScript("search-actions.js").then(() => { palMount(input, () => {}); if (box && !box.hidden && !input.value) render(""); }).catch(e => console.error(e));      // pins and row actions
    if (!box.hidden) { input.focus(); return Promise.resolve(); }
    prev = document.activeElement;
    box.hidden = false; const pb = /** @type {HTMLElement | null} */ (box.querySelector(".pal-b")); if (pb) { window.CLOSABLE?.add(pb, () => close(true)); pb.style.paddingRight = "0"; if (input) { input.style.width = `calc(100% - ${matchMedia("(pointer:coarse)").matches ? 44 : 34}px)`; input.style.borderBottomWidth = "0"; } if (combo.list) combo.list.style.borderTop = "1px solid var(--line)"; }      // the box keeps no side room: the X sits right of the field (no overlap), and the line under the field is the top border of the list, so it spans the whole window like the results
    input.value = "";
    // Clearing the field here emits no input event. Do not offer a pin for an empty search.
    const pin = document.getElementById("pal-pin");
    if (pin) pin.hidden = true;
    render("");
    input.focus();
    return Promise.resolve();
  }

  function close(restore) {
    if (!box || box.hidden) return;
    box.hidden = true;
    if (restore && prev && document.contains(prev)) { try { prev.focus({ preventScroll: true }); } catch (_) { /* gone */ } }
  }

  document.addEventListener("keydown", e => {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && (e.key === "k" || e.key === "K")) {
      if (document.documentElement.classList.contains("phone") || document.querySelector("dialog:modal")) return;
      e.preventDefault();
      if (box && !box.hidden) close(true); else open();
    }
  }, true);

  return { open, close, search, get isOpen() { return !!box && !box.hidden; } };
})();

if (typeof window !== "undefined") window.PALETTE = PALETTE;
