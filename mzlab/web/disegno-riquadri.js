// @ts-check
// Draw's side cards fold one by one: the chevron button in each header (disclosure: aria-expanded, aria-controls) shows or hides the body.
// The compound search has no header (always visible); the footer export button stays visible; the student's choice is kept in `qqq.draw.tabs`
// (the inline script after the aside in index.html applies it before the first paint). A card whose tool gives a result opens itself.

/** the cards that start open; every other card starts closed */
export const OPEN = ["exp-card"];
const KEY = typeof NOMI !== "undefined" ? NOMI.KEY("draw.tabs") : "qqq.draw.tabs";
const t = (/** @type {string} */ k, /** @type {Record<string, any>} */ p = {}) => I18N.t(k, p);
const CHEV = '<svg class="rq-chev" width="12" height="12" viewBox="0 0 10 10" fill="currentColor" aria-hidden="true" focusable="false"><path d="M1.5 3.5h7L5 7.5z"/></svg>';

/** the stored states, {card id: 1 open | 0 closed} */
function stored() {
  try { const s = JSON.parse(localStorage.getItem(KEY) || "{}"); return s && typeof s === "object" ? s : {}; } catch (_) { return {}; }
}
function remember(/** @type {string} */ id, /** @type {boolean} */ open) {
  try { const s = stored(); s[id] = open ? 1 : 0; localStorage.setItem(KEY, JSON.stringify(s)); } catch (_) { /* storage not available: the default stays */ }
}

const isOpen = (/** @type {Element} */ c) => c instanceof HTMLDetailsElement ? c.open : c.querySelector(".rq-tg")?.getAttribute("aria-expanded") === "true";

/** the accessible name of the toggle says what a press does, with the card title */
function label(/** @type {Element} */ c) {
  const b = c.querySelector(".rq-tg"), name = b?.querySelector("span")?.textContent || "";
  if (b) b.setAttribute("aria-label", t(isOpen(c) ? "draw.card.collapse" : "draw.card.expand", { name }));
}

/** shows or hides the body of card `c`; `keep` writes the choice (a press of the student, not a result that opened it) */
export function setOpen(/** @type {Element | null} */ c, /** @type {boolean} */ open, keep = false) {
  if (!c) return;
  if (c instanceof HTMLDetailsElement) c.open = open;
  else {
    const b = c.querySelector(".rq-tg"), body = b && document.getElementById(b.getAttribute("aria-controls") || "");
    if (!b || !body) return;
    b.setAttribute("aria-expanded", String(open)); body.hidden = !open; label(c);
  }
  if (keep) remember(c.id, open);
}

/** a card built by a module (h2 with data-i18n, an optional `.rq-d` description, then the controls) gets the same header and body */
function enhance(/** @type {HTMLElement} */ c) {
  if (c.querySelector(".rq-tg") || c instanceof HTMLDetailsElement || !c.id) return;
  const h = c.querySelector(":scope > h2");
  if (!h) return;
  const b = document.createElement("button"), s = document.createElement("span"), body = document.createElement("div");
  b.type = "button"; b.className = "rq-tg"; b.setAttribute("aria-controls", c.id + "-b");
  const k = h.getAttribute("data-i18n");
  if (k) { s.setAttribute("data-i18n", k); h.removeAttribute("data-i18n"); }
  s.textContent = h.textContent; h.textContent = ""; h.className = "rq-h";
  b.appendChild(s); b.insertAdjacentHTML("beforeend", CHEV); h.appendChild(b);
  // the explanations are no visible paragraphs: a tooltip on the header and, for assistive tech, the toggle's description
  const ds = [...c.querySelectorAll(":scope > .rq-d")];
  ds.forEach((d, n) => { d.id = d.id || c.id + "-d" + n; d.className = "sr-only"; });
  if (ds.length) b.setAttribute("aria-describedby", ds.map(d => d.id).join(" "));
  body.className = "rq-b"; body.id = c.id + "-b";
  [...c.children].filter(e => e !== h && !ds.includes(e) && e.tagName !== "STYLE").forEach(e => body.appendChild(e));
  c.appendChild(body);
  const st = stored()[c.id];
  setOpen(c, st == null ? OPEN.includes(c.id) || c.dataset.rqOpen === "1" : !!st);
}

/** the header tooltip repeats the hidden description, so it follows the catalog text (a literal title would be a long tooltip in the HTML) */
function tips(/** @type {Element} */ side) {
  side.querySelectorAll(".rq-tg[aria-describedby]").forEach((/** @type {Element} */ b) => {
    const h = b.closest(".rq-h"), v = (b.getAttribute("aria-describedby") || "").split(" ").map(id => document.getElementById(id)?.textContent || "").join(" ").trim();
    if (h instanceof HTMLElement && h.title !== v) h.title = v;
  });
}

// Analysis modules mount independently, some on first use. Move only the incoming card,
// leaving focus and any selection in existing controls intact.
const order = ["anal-card", "prop-card", "ev-card"];
// The rarely used checks and settings live in the Editor menu at the bottom, not in the Structure panel: the modules still mount
// their card after the analysis card, and it is moved here (in this order, after the editor tools).
const editorCards = ["lb-card", "sub-open", "sub-card", "chk-card", "cip-card"];
function placeCard(/** @type {HTMLElement} */ card) {
  const body = document.getElementById("draw-editor-body"), at = editorCards.indexOf(card.id);
  if (at >= 0 && body) {
    const next = editorCards.slice(at + 1).map(id => body.querySelector(":scope > #" + id)).find(Boolean);
    if (card.parentElement !== body || card.nextElementSibling !== (next || null)) body.insertBefore(card, next || null);
    return;
  }
  const panel = card.parentElement, index = order.indexOf(card.id);
  if (panel?.id !== "an-grp" || index < 0) return;
  const next = order.slice(index + 1).map(id => panel.querySelector("#" + id)).find(Boolean);
  if (card.nextElementSibling !== (next || null)) panel.insertBefore(card, next || null);
}

/** a status line of a closed card that gets a text (a cut, a check, an error) opens the card */
function opener(/** @type {MutationRecord[]} */ ms, /** @type {MutationObserver} */ _o, side = document.querySelector("#v-draw aside")) {
  for (const m of ms) {
    const n = m.target instanceof Element ? m.target : m.target.parentElement;
    const st = n && n.closest("[role=status]"), c = st && st.closest(".card");
    if (c && !isOpen(c) && (st.textContent || "").trim()) setOpen(c, true);
    if (m.type === "childList") m.addedNodes.forEach(x => { if (x instanceof HTMLElement && x.classList.contains("card")) { enhance(x); placeCard(x); } });
  }
  if (side) tips(side);
}

/** The Reactivity tab computes only while it is open; its module comes with the first visit. */
let visited = false;
function reactivity(/** @type {HTMLElement} */ panel, /** @type {boolean} */ open) {
  if (!open && !visited) return;
  visited = true;
  import("./disegno-fukui.js").then(m => m.showReactivity(panel, open && !panel.hidden)).catch(() => toast(t("draw.fukui.failed")));
}

/** Move between tool groups without recreating cards or changing the drawing. */
function mountSections(/** @type {Element} */ side) {
  const tabs = [...side.querySelectorAll("#draw-sections [role=tab]")];
  const panels = tabs.map(tab => document.getElementById(tab.getAttribute("aria-controls") || ""));
  function select(/** @type {number} */ index, focus = false) {
    if (!panels[index]) return;
    const move = focus || panels.some((p, i) => i !== index && p?.contains(document.activeElement));
    tabs.forEach((tab, i) => {
      tab.setAttribute("aria-selected", String(i === index));
      tab.setAttribute("tabindex", i === index ? "0" : "-1");
      const p = panels[i];
      // A hidden drawing tool must not keep intercepting pointer gestures on the canvas.
      if (p && !p.hidden && i !== index) {
        const tool = p.querySelector("#cut-line[aria-pressed=true], #mech-card button[aria-pressed=true]");
        if (tool instanceof HTMLButtonElement) tool.click();
      }
      const was = p && !p.hidden;
      if (p) p.hidden = i !== index;
      if (p?.id === "fk-grp" && was !== (i === index)) reactivity(p, i === index);
    });
    const active = tabs[index];
    if (move && active instanceof HTMLElement) active.focus();
    active?.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (index) setOpen(panels[index]?.querySelector(".card") || null, true);
  }
  tabs.forEach((tab, i) => {
    tab.addEventListener("click", () => select(i));
    tab.addEventListener("keydown", (/** @type {Event} */ e) => {
      if (!(e instanceof KeyboardEvent) || e.altKey || e.ctrlKey || e.metaKey) return;
      const n = tabs.length, dir = getComputedStyle(tab).direction === "rtl" ? -1 : 1;
      const next = e.key === "Home" ? 0 : e.key === "End" ? n - 1 :
        e.key === "ArrowLeft" ? (i + n - dir) % n : e.key === "ArrowRight" ? (i + dir) % n : -1;
      if (next < 0) return;
      e.preventDefault();
      select(next, true);
    });
  });
  // Activating Bond cuts from Ketcher's toolbar also reveals the cleavage options.
  const cut = side.querySelector("#cut-line");
  if (cut) new MutationObserver(() => {
    if (cut.getAttribute("aria-pressed") === "true") select(panels.findIndex(p => p?.contains(cut)));
  }).observe(cut, { attributes: true, attributeFilter: ["aria-pressed"] });
  document.addEventListener("mzlab-card-open", e => {
    const card = /** @type {CustomEvent} */ (e).detail;
    if (card instanceof Element) {
      const i = panels.findIndex(p => p?.contains(card));
      if (panels[i]?.hidden) select(i);
      setOpen(card, true);
    }
  });
}

/** Forward the shortcuts to the same tools as the canvas; never edit a second model. */
function mountTools(/** @type {Element} */ side) {
  import("./disegno-schema.js").then(m => m.mountCaptions()).catch(() => toast(t("draw.scheme.failed")));
  side.querySelectorAll("[data-draw-tool]").forEach(b => b.addEventListener("click", async () => {
    const id = b.getAttribute("data-draw-tool");
    if (id === "electrons") {
      const tab = side.querySelector('[aria-controls="mech-grp"]');
      if (tab instanceof HTMLButtonElement) { tab.click(); document.getElementById("mech-arrow")?.focus(); }
      return;
    }
    if (!id || id === "sub") return;
    if (id === "captions") {
      try {
        const K = await (await import("./disegno-verifica.js")).ketcher();
        await (await import("./disegno-schema.js")).openScheme(K, K.editor.selection() || {});
      } catch { toast(t("draw.scheme.failed")); }
      return;
    }
    await /** @type {any} */ (window).TPDraw.when();
    const frame = document.getElementById("kframe");
    const doc = frame instanceof HTMLIFrameElement && frame.contentDocument;
    if (!doc) return;
    const target = doc.querySelector(id === "variable" ? '[data-tp="variable"]' : '[data-tp-item="' + id + '"]');
    if (target) /** @type {HTMLButtonElement} */ (target).click();
    else toast(t("draw.quick.slow"));
  }));
}

/** The Editor menu holds the editor tools, the labels of the drawing, the substructure search, the drawing check and the stereodescriptors. */
function mountFooter(/** @type {Element} */ side) {
  const editor = side.querySelector("#draw-editor"), body = document.getElementById("draw-editor-body");
  if (!(editor instanceof HTMLButtonElement) || !body) return;
  // A legacy collapsed export card must not take away the only export button.
  setOpen(side.querySelector("#exp-card"), true);
  const showEditor = (/** @type {boolean} */ show) => {
    body.hidden = !show;
    editor.setAttribute("aria-expanded", String(show));
    // open, the menu takes its place in the column: on a short screen it would stay below the edge
    if (show) editor.closest("#draw-footer")?.scrollIntoView({ block: "end" });
  };
  editor.addEventListener("click", () => showEditor(body.hidden));
  // A press elsewhere in the panel closes the menu after its click: closing at the press moves the panel and the click is lost.
  let afterClick = false;
  document.addEventListener("pointerdown", e => {
    afterClick = false;
    if (body.hidden || !(e.target instanceof Element) || e.target.closest("#ed-grp")) return;
    if (side.contains(e.target)) afterClick = true; else showEditor(false);
  });
  document.addEventListener("click", () => { if (afterClick) { afterClick = false; showEditor(false); } });
  document.addEventListener("mzlab-card-open", e => {
    const card = /** @type {CustomEvent} */ (e).detail;
    if (card instanceof Element && body.contains(card)) showEditor(true);
  });
  document.addEventListener("mzlab-card-fold", e => { const card = /** @type {CustomEvent} */ (e).detail; if (card instanceof Element && body.contains(card)) showEditor(false); });
  side.addEventListener("keydown", e => {
    if (!(e instanceof KeyboardEvent) || e.key !== "Escape" || e.defaultPrevented || !(e.target instanceof Element)) return;
    if (!body.hidden && e.target.closest("#ed-grp")) { showEditor(false); editor.focus(); } else return;
    e.preventDefault(); e.stopPropagation();
  });
}

/** wires the static cards of index.html and the ones the modules add later */
export function mountCards() {
  const side = document.querySelector("#v-draw aside");
  if (!side || side.hasAttribute("data-rq")) return;
  side.setAttribute("data-rq", "1");
  side.querySelectorAll(".card").forEach((/** @type {Element} */ c) => { if (c instanceof HTMLElement) enhance(c); });
  for (const id of [...order, ...editorCards].reverse()) {
    const card = document.getElementById(id);
    if (card) placeCard(card);
  }
  mountFooter(side);
  mountTools(side);
  side.addEventListener("click", (/** @type {Event} */ e) => {
    const b = e.target instanceof Element && e.target.closest(".rq-tg"), c = b && b.closest(".card");
    if (c) setOpen(c, !isOpen(c), true);
  });
  side.addEventListener("toggle", (/** @type {Event} */ e) => { const d = e.target; if (d instanceof HTMLDetailsElement && d.classList.contains("card") && d.dataset.rqUser) { remember(d.id, d.open); delete d.dataset.rqUser; } }, true);
  side.addEventListener("click", (/** @type {Event} */ e) => { const s = e.target instanceof Element && e.target.closest("summary"), d = s && s.parentElement; if (d instanceof HTMLDetailsElement) d.dataset.rqUser = "1"; }, true);
  side.querySelectorAll(".rq-tg").forEach((/** @type {Element} */ b) => { const c = b.closest(".card"); if (c) label(c); });
  tips(side);
  // a <details> card opened from storage before draw.js listened: its content comes with a toggle event
  side.querySelectorAll("details.card[open]").forEach((/** @type {Element} */ d) => d.dispatchEvent(new Event("toggle")));
  new MutationObserver(opener).observe(side, { childList: true, subtree: true, characterData: true });
  // a module that brings the student to its card (a canvas menu row) asks for it open
  mountSections(side);
  document.addEventListener("mzlab-card-fold", e => setOpen(/** @type {CustomEvent} */ (e).detail, false));
}

// Use Ketcher's own arrow tool so drawing, undo and KET export share one model.
// If a future editor omits a variant, leave its native chooser open.
async function schemeArrow(/** @type {string} */ kind) {
  await /** @type {any} */ (window).TPDraw.when();
  const frame = document.getElementById("kframe");
  const doc = frame instanceof HTMLIFrameElement ? frame.contentDocument : null;
  const group = doc?.querySelector('[data-testid="arrows-drop-down-button"]');
  if (!doc || !group) { toast(t("draw.quick.slow")); return; }
  const action = new Map([["forward", "open-angle"], ["steps", "open-angle"], ["equilibrium", "equilibrium-open-angle"], ["resonance", "both-ends-filled-triangle"]]).get(kind);
  const selector = 'button[data-testid="reaction-arrow-' + action + '"]';
  // The electron-flow overlay would otherwise intercept the next canvas drag.
  /** @type {HTMLButtonElement | null} */ (document.querySelector('#mech-card button[aria-pressed="true"]'))?.click();
  if (!doc.querySelector(selector)) {
    const expand = group.querySelector('[data-testid="dropdown-expand"]');
    if (!expand) { toast(t("draw.quick.slow")); return; }
    expand.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    // React mounts the choices on the editor's frame, sometimes after the parent's next paint.
    for (let frame = 0; frame < 8; frame++) {
      await new Promise(resolve => FRAME.next(() => resolve(null)));
      if (doc.querySelector(selector)) break;
    }
  }
  const editor = /** @type {any} */ (frame).contentWindow.ketcher.editor, before = editor._tool;
  /** @type {HTMLButtonElement | null} */ (doc.querySelector(selector))?.click();
  if (kind !== "steps") return;
  for (let n = 0; n < 8 && editor._tool === before; n++) await new Promise(resolve => FRAME.next(() => resolve(null)));
  (await import("./disegno-steps-arrow.js")).drawSteps({ editor });
}
document.querySelectorAll("[data-scheme-arrow]").forEach(b => b.addEventListener("click", () => {
  const kind = b.getAttribute("data-scheme-arrow");
  if (kind) schemeArrow(kind).catch(() => toast(t("draw.quick.slow")));
}));

// Keep the glyph paths in the Drawing module. The shell reserves their space
// before it loads, so the first paint has the same row measurements.
const glyphs = [
  ["#quick-card .bar", "M13 13l4 4M14 8.5a5.5 5.5 0 1 1-11 0 5.5 5.5 0 1 1 11 0"],
  ["#ex-load", "M3 10h13m-5-5 5 5-5 5"],
  ["#ds-copy", "M6 13H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h6a2 2 0 0 1 2 2v1M9 8h6q2 0 2 2v5q0 2-2 2h-5q-2 0-2-2v-5q0-2 1-2"],
  ["#ds-status", "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M8 8a2 2 0 1 1 3 2l-1 1m0 3v.1"],
  ["#ds-status[data-state=ok]", "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M7 10l2 2 4-5"],
  ["#ds-ions summary", "M11 3a7 7 0 1 0 0 14M5 10h9m1-9v7m-3.5-3.5h7"],
  ["#anal-card summary", "M3 17h15M6 13V9m4 4V3m4 10V7"],
  ["#prop-card .rq-tg", "M7 2h6M8 2v6L3 16q-.5 2 2 2h10q2.5 0 2-2l-5-8V2M6 12h8"],
  ["#sub-open,#sub-card .rq-tg", "M3 6l6-3 6 3v7l-6 3-6-3zM14 13l4 5"],
  ["#cip-card .rq-tg", "M10 2l8 15H2zM10 2v15M6 10h8"],
  ["#chk-card .rq-tg", "M2 10l5 5L17 4"],
  ["#draw-editor", "M2 6h5m5 0h6M2 14h9m5 0h2M11 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M15 14a2 2 0 1 1-4 0 2 2 0 1 1 4 0"],
  ["#lb-card .rq-tg", "M3 3h7l8 8-7 7-8-8zM7 7h.2"],
  ["#ex-open", "M10 2v10m-4-4 4 4 4-4M3 12v3q0 2 2 2h10q2 0 2-2v-3"],
  ["#cut-card .rq-tg", "M3 16L17 4M7 4l6 12"],
  ["#mech-card .rq-tg,[data-draw-tool=\"electrons\"]", "M2 15Q4 0 16 9l-5 1m5-1-1-5"],
];
const masks = document.createElement("style");
masks.textContent = glyphs.map(([selector, path]) =>
  selector + "{--draw-icon:url(\"data:image/svg+xml,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20' fill='none' stroke='black' stroke-width='1.55' stroke-linecap='round' stroke-linejoin='round'><path d='" + path + "'/></svg>\")}"
).join("\n");
document.head.append(masks);

/** Palette commands (Ctrl/Cmd K) for the cards that live in the Editor menu: each shows the menu with its card open. Added to the bar's list by BARRA.late(). */
const inDraw = () => typeof S !== "undefined" && S.view === "draw";
function showCard(/** @type {string} */ id) {
  const card = document.getElementById(id === "sub-card" && !document.getElementById(id) ? "sub-open" : id);
  if (!card) return;
  if (card.id === "sub-open") card.click(); else document.dispatchEvent(new CustomEvent("mzlab-card-open", { detail: card }));
  /** @type {HTMLElement | null} */ (card.querySelector("button,summary,input") || (card.matches("button") ? card : null))?.focus();
}
/** @type {any} */ (window).DRAW_CMDS = [["dlabels", "lb-card", "M3 3h7l8 8-7 7-8-8zM7 7h.2"], ["dsub", "sub-card", "M3 6l6-3 6 3v7l-6 3-6-3zM14 13l4 5"],
  ["dcheck", "chk-card", "M2 10l5 5L17 4"], ["dcip", "cip-card", "M10 2l8 15H2zM10 2v15M6 10h8"]]
  .map(([id, card, path]) => ({ id, bar: false, group: "tools", icon: `<path transform="scale(.8)" d="${path}"/>`, visible: inDraw, run: () => showCard(card) }));
/** @type {any} */ (window).BARRA?.late?.();
