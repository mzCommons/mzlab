// @ts-strict
// @ts-noany
// Drop-down toolbar of the editor (Disegno). Ketcher has no API to rearrange its toolbars, so a group of its buttons is replaced by ONE proxy button
// that opens a small menu; choosing an item clicks the real (hidden) Ketcher button, and the proxy mirrors which one is selected.
// To add a group: one entry of GROUPS (the data-testid of the real buttons + a key of lang/ for each tooltip). An item with `icon` is a tool of
// mzLab, not of Ketcher (the radical mark): `mountBar` gets what it does and whether it is on from the page (`own`).
// Self-check: a group whose real buttons are not all found is left as Ketcher draws it; if the bar is removed from the page the native toolbars come back.

import { mountPalette } from "./disegno-tavolozza.js";
import { mountToolGroups } from "./disegno-contesto.js";
mountToolGroups();

/** @typedef {{ id: string, tip: string, icon?: string }} Item */
/** @typedef {Record<string, { run: () => void, on: () => boolean }>} Own */
/** @typedef {{ id: string, tool: string | null, tip: string, cols: number, items: Item[], hide: string[] }} Group */

/** @type {Group[]} */
export const GROUPS = [
  { id: "rings", tool: "rings", tip: "draw.bar.rings", cols: 3, hide: ['[class*="BottomToolbar-module_root"]'], items: [
    { id: "template-0", tip: "draw.bar.ring.benzene" }, { id: "template-1", tip: "draw.bar.ring.cyclopentadiene" }, { id: "template-2", tip: "draw.bar.ring.cyclohexane" },
    { id: "template-3", tip: "draw.bar.ring.cyclopentane" }, { id: "template-4", tip: "draw.bar.ring.cyclopropane" }, { id: "template-5", tip: "draw.bar.ring.cyclobutane" },
    { id: "template-6", tip: "draw.bar.ring.cycloheptane" }, { id: "template-7", tip: "draw.bar.ring.cyclooctane" }, { id: "template-lib", tip: "draw.bar.ring.library" }] },
  { id: "charge", tool: null, tip: "draw.bar.charge", cols: 3, hide: ['[data-testid="charge-plus"]', '[data-testid="charge-minus"]'], items: [
    { id: "charge-plus", tip: "draw.bar.charge.plus" }, { id: "charge-minus", tip: "draw.bar.charge.minus" },
    { id: "radical", tip: "draw.bar.radical", icon: '<svg viewBox="0 0 24 24" aria-hidden="true"><text x="3" y="19" font-size="16" font-family="sans-serif" fill="currentColor">C</text><circle cx="18" cy="6" r="2.6" fill="currentColor"/></svg>' }] },
  // one item = a plain toggle button, no menu
  { id: "variable", tool: null, tip: "draw.bar.variable", cols: 1, hide: [], items: [
    { id: "variable", tip: "draw.bar.variable", icon: '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M11 4.5l6.9 4v8L11 20.5l-6.9-4v-8z"/><path d="M11 12.5l5.9-9.8"/></svg>' }] },
  // the brackets with a Δ (disegno-parziali.js) on the selected atoms: the student chooses the kind; the formula and m/z of the label follow
  { id: "brackets", tool: null, tip: "draw.bar.brackets", cols: 3, hide: [], items: [
    { id: "brackets-square", tip: "draw.brk.square", icon: '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4H5.5v16H9M15 4h3.5v16H15"/></svg>' },
    { id: "brackets-round", tip: "draw.brk.round", icon: '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 4Q4 12 9 20M15 4q5 8 0 16"/></svg>' },
    { id: "brackets-curly", tip: "draw.brk.curly", icon: '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M10 4Q7 4 7 7v2q0 3-2.5 3Q7 12 7 15v2q0 3 3 3M14 4q3 0 3 3v2q0 3 2.5 3-2.5 0-2.5 3v2q0 3-3 3"/></svg>' }] },
];

const CSS = `:root{--tpb-bg:#fff;--tpb-line:#b8bcc4;--tpb-sel:var(--k-tint,#ecedf0);--tpb-focus:#0b57d0}
[class*="LeftToolbar-module_root"]{overflow:visible!important}
[class*="LeftToolbar-module_root"][data-tp-cols]{flex-direction:row!important;align-items:flex-start!important;width:auto!important}
[class*="LeftToolbar-module_root"][data-tp-cols]>[class*="LeftToolbar-module_buttons"]{flex:none!important}
#tp-bar{display:flex;flex-direction:column;align-items:center;gap:0;padding:0 2px;width:36px;margin-top:6px;align-self:flex-start;box-sizing:border-box;position:relative;z-index:5;background:var(--tpb-bg);border-radius:4px;box-shadow:0 2px 5px rgba(103,104,132,.15)}   /* the same box as Ketcher's own groups (padding, radius, shadow, 28 px buttons) so the columns line up */
#tp-bar[hidden],#tp-bar .tpb-g[hidden]{display:none}
#tp-bar[data-tp-two]:not([hidden]){display:grid;grid-template-columns:auto auto;align-content:start;justify-items:center;width:auto}
#tp-bar .tpb-g{position:relative}
#tp-bar button{cursor:pointer;position:relative;display:flex;align-items:center;justify-content:center;min-width:28px;min-height:28px;padding:0;border:0;border-radius:4px;background:transparent;color:inherit}
#tp-bar button:hover{background:var(--k-tint,#ecedf0);color:var(--k-acc,#4a4f5a)}
#tp-bar button.tp-sel{background:var(--tpb-sel);color:var(--k-acc,inherit)}
#tp-bar button:focus-visible{outline:2px solid var(--tpb-focus);outline-offset:1px}
#tp-bar button svg{width:24px;height:24px;flex:none}
#tp-bar .tpb-caret{position:absolute;right:1px;bottom:1px;width:7px!important;height:7px!important}   /* the corner triangle of Ketcher's own menus */
#tp-bar [role=menu]{position:absolute;z-index:1;left:100%;top:0;margin-left:4px;display:grid;gap:2px;padding:4px;background:var(--tpb-bg);border:1px solid var(--tpb-line);border-radius:6px;box-shadow:0 2px 8px rgba(0,0,0,.2)}
#tp-bar [role=menu][hidden]{display:none}
@media (pointer:coarse){#tp-bar button{min-width:calc(40px / var(--ksz,1));min-height:calc(40px / var(--ksz,1))}}
@media (prefers-reduced-motion:no-preference){#tp-bar button{transition:background .1s}}
html.tp-rad [class*="StructEditor-module_canvas"] svg,html.tp-var [class*="StructEditor-module_canvas"] svg{cursor:crosshair!important}
html.tp-var [class*="StructEditor-module_canvas"]{touch-action:none}`;

/** the corner triangle of a button that opens a menu */
function caret(/** @type {Document} */ d) {
  const c = d.createElementNS("http://www.w3.org/2000/svg", "svg"); c.setAttribute("viewBox", "0 0 1000 1000"); c.setAttribute("class", "tpb-caret"); c.setAttribute("aria-hidden", "true");
  c.innerHTML = '<path d="M876 751c0 71-58 129-129 129H201c-71 0-129-58-129-129L748 76c71 0 129 58 129 129v546z" fill="currentColor"/>';
  return c;
}
/** a proxy button that is a plain toggle (one tool, no menu) */
function toggle(/** @type {HTMLButtonElement} */ btn, /** @type {() => void} */ run) { btn.removeAttribute("aria-haspopup"); btn.removeAttribute("aria-expanded"); btn.onclick = run; }

// Bond cleavage has its own button, distinct from Ketcher's clipboard scissors. mountCutLine binds the toggle.
function cutButton(/** @type {Document} */ d, /** @type {(key: string) => string} */ t, /** @type {() => void} */ closeAll) {
  const cut = d.createElement("button"); cut.type = "button"; cut.dataset.tp = "bond-cuts";
  cut.setAttribute("aria-label", t("draw.cut.heading")); cut.setAttribute("aria-pressed", "false");
  cut.title = t("draw.cut.heading") + " · " + t("draw.cut.line.title");
  cut.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><circle cx="4" cy="12" r="2"/><circle cx="20" cy="12" r="2"/><path d="M6 12h3m6 0h3"/><path stroke-dasharray="3 3" d="M15 3L9 21"/></svg>';
  cut.onclick = () => closeAll();
  return cut;
}

/** the visible way to the right-click menu, for touch and mouse users who do not know it */
function moreButton(/** @type {Document} */ d, /** @type {(key: string) => string} */ t, /** @type {() => void} */ closeAll, /** @type {(at: DOMRect, back?: HTMLElement) => void} */ onMore) {
  const more = d.createElement("button"); more.type = "button"; more.dataset.tp = "more"; more.setAttribute("aria-haspopup", "menu");
  more.setAttribute("aria-label", t("draw.bar.more")); more.title = t("draw.bar.more");
  more.innerHTML = '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.9"/><circle cx="12" cy="12" r="1.9"/><circle cx="19" cy="12" r="1.9"/></svg>';
  more.onclick = ev => { closeAll(); onMore(more.getBoundingClientRect(), ev.detail === 0 ? more : undefined); };   // detail 0 = Enter / Space: the menu takes the focus and Esc gives it back to this button
  return more;
}

function focusArrows() {
  const list = document.getElementById("mech-list");
  if (!list) return;
  document.dispatchEvent(new CustomEvent("mzlab-card-open", {detail:list.closest(".card")}));
  list.tabIndex = -1;
  list.focus();
}

/** @param {Document} d @param {Group[]} usable @param {(key:string)=>string} t */
function createBar(d, usable, t) {
  const style = d.createElement("style"); style.id = "tp-bar-css";
  style.textContent = CSS + usable.flatMap(g => g.hide).join(",") + "{display:none!important}";
  const bar = d.createElement("div"); bar.id = "tp-bar"; bar.setAttribute("role", "toolbar"); bar.setAttribute("aria-label", t("draw.bar.label"));
  return {style, bar};
}

/** In a short frame (phone, split view, low window) ours squeezes Ketcher's column until its tools are clipped and covered: then the two stand side by
 * side, and ours takes two columns when even alone it is too tall. @param {HTMLElement} root @param {HTMLElement} bar */
function watchRoom(root, bar) {
  const native = /** @type {HTMLElement | null} */ (root.querySelector('[class*="LeftToolbar-module_buttons"]'));
  const Observer = /** @type {any} */ (root.ownerDocument.defaultView)?.ResizeObserver;
  if (!native || !Observer) return;
  const seen = new Observer(() => {
    bar.removeAttribute("data-tp-two");                                  // measured as one column, whatever the layout is now
    const own = bar.offsetHeight + 6;
    root.toggleAttribute("data-tp-cols", native.scrollHeight + own > root.clientHeight);
    bar.toggleAttribute("data-tp-two", own > root.clientHeight);
  });
  for (const e of [root, bar, ...native.children, ...bar.children]) seen.observe(e);
}

/** @param {HTMLElement} bar @param {{menu:HTMLElement, box:HTMLElement}[]} views @param {()=>void} closeAll */
function watchGroups(bar, views, closeAll) {
  const d = bar.ownerDocument;
  // Keep Ketcher's mouseup handler from stealing focus from the context menu.
  bar.addEventListener("mouseup", e => {
    if (e.button === 2 && bar.querySelector('[data-palette][aria-expanded="true"]')) e.stopPropagation();
  });
  // Focus can also move to native editor controls outside the bar without a pointer event.
  const outside = (/** @type {Event} */ e) => {
    // Ketcher briefly focuses its clipboard textarea before a second click toggles the menu.
    if (e.type === "focusin" && d.activeElement?.matches(".cliparea,[data-cliparea]")) return;
    if (views.some(v => !v.menu.hidden && !e.composedPath().includes(v.box))) closeAll();
  };
  d.addEventListener("pointerdown", outside);
  d.addEventListener("focusin", outside);
  return () => {
    d.removeEventListener("pointerdown", outside);
    d.removeEventListener("focusin", outside);
    closeAll();
  };
}

/** Builds the bar in the document `d` of Ketcher's iframe.
 * @param {Document} d
 * @param {(key: string) => string} t translator
 * @param {Own} [own] the mzLab tools of the items with `icon`
 * @param {(at: DOMRect, back?: HTMLElement) => void} [onMore] opens the canvas menu next to the «more actions» button (the visible way to the right-click menu)
 * @returns {{ update: (choice: Record<string, boolean>) => void, destroy: () => void, sync: () => void, state: string } | null} null when nothing could be replaced */
export function mountBar(d, t, own = {}, onMore = undefined) {
  const root = d.querySelector('[class*="LeftToolbar-module_root"]');
  const found = (/** @type {string} */ id) => /** @type {HTMLElement | null} */ (d.querySelector(`[data-testid="${id}"]`));
  const usable = GROUPS.filter(g => g.items.every(i => i.icon ? !!own[i.id] : found(i.id) && found(i.id)?.querySelector("svg")));
  const missing = GROUPS.filter(g => !usable.includes(g)).map(g => g.id);
  if (missing.length) console.warn("Ketcher toolbar: native buttons kept for", missing.join(", "), "(a button was not found)");
  if (!root || !usable.length) { d.documentElement.dataset.tpBar = "native"; return null; }

  const {style, bar} = createBar(d, usable, t);
  // Ketcher marks the active tool with a "selected" class
  const isSel = (/** @type {Element} */ e) => [...e.classList].some(c => /selected/i.test(c));

  /** @type {{ g: Group, box: HTMLElement, btn: HTMLButtonElement, menu: HTMLElement, items: HTMLButtonElement[], cur: number }[]} */
  const views = [];
  const closeAll = (/** @type {boolean} */ focus = false) => views.forEach(v => { if (!v.menu.hidden) { window.CLOSABLE?.remove(v.menu); v.menu.hidden = true; v.btn.setAttribute("aria-expanded", "false"); if (focus) v.btn.focus(); } });
  const own1 = (/** @type {string} */ svg) => { const h = d.createElement("span"); h.innerHTML = svg; return h.firstElementChild; };
  const icon = (/** @type {Item} */ it) => /** @type {SVGElement} */ (it.icon ? own1(it.icon) : found(it.id)?.querySelector("svg")?.cloneNode(true));
  const press = (/** @type {Item} */ it) => { if (it.icon) own[it.id].run(); else found(it.id)?.click(); };
  const on = (/** @type {Item} */ it) => { if (it.icon) return own[it.id].on(); const e = found(it.id); return !!e && isSel(e); };

  for (const g of usable) {
    const box = d.createElement("div"); box.className = "tpb-g";
    const btn = d.createElement("button"); btn.type = "button"; btn.setAttribute("aria-haspopup", "menu"); btn.setAttribute("aria-expanded", "false");
    btn.setAttribute("aria-label", t(g.tip)); btn.title = t(g.tip); btn.dataset.tp = g.id;
    const menu = d.createElement("div"); menu.setAttribute("role", "menu"); menu.setAttribute("aria-label", t(g.tip)); menu.hidden = true;
    menu.style.gridTemplateColumns = `repeat(${g.cols}, auto)`;
    const items = g.items.map(it => {
      const b = d.createElement("button"); b.type = "button"; b.setAttribute("role", "menuitem"); b.tabIndex = -1;
      b.setAttribute("aria-label", t(it.tip)); b.title = t(it.tip); b.appendChild(icon(it));
      if (it.icon) b.dataset.tpOwn = "";
      b.dataset.tpItem = it.id;
      b.onclick = () => { press(it); v.cur = g.items.indexOf(it); closeAll(true); sync(); };
      menu.appendChild(b); return b;
    });
    const v = { g, box, btn, menu, items, cur: 0 }; if (g.items.length === 1) { toggle(btn, () => { closeAll(); press(g.items[0]); sync(); }); box.append(btn); bar.appendChild(box); views.push(v); continue; }   // a single tool: the button itself toggles it
    // opening a group also selects its current tool (the one drawn on the button), so one click is enough to start drawing; the menu then offers the variants
    const open = (/** @type {number} */ at) => { closeAll(); if (!g.items[at].icon) press(g.items[at]); menu.hidden = false; btn.setAttribute("aria-expanded", "true");
      window.CLOSABLE?.add(menu, () => closeAll(), btn, { x: false });
      items[at].focus(); sync(); };
    btn.onclick = () => { if (menu.hidden) open(v.cur); else closeAll(); };
    btn.addEventListener("keydown", e => { if (e.key === "ArrowDown" || e.key === "ArrowRight") { e.preventDefault(); open(v.cur); } });
    menu.addEventListener("keydown", e => {
      const i = items.indexOf(/** @type {HTMLButtonElement} */ (d.activeElement)), n = items.length;
      const go = (/** @type {number} */ k) => { e.preventDefault(); items[(k + n) % n].focus(); };
      if (e.key === "ArrowDown" || e.key === "ArrowRight") go(i + 1);
      else if (e.key === "ArrowUp" || e.key === "ArrowLeft") go(i - 1);
      else if (e.key === "Home") go(0); else if (e.key === "End") go(n - 1);
      else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeAll(true); }
      else if (e.key === "Tab") closeAll();
    });
    box.append(btn, menu); bar.appendChild(box); views.push(v);
  }
  bar.append(cutButton(d, t, closeAll));   // icon only, under the brackets button; its look follows aria-pressed (tp-sel), set by mountCutLine
  const unmountPalette = mountPalette(bar, document, focusArrows);
  if (onMore) bar.append(moreButton(d, t, closeAll, onMore));
  const unwatch = watchGroups(bar, views, closeAll);

  // the proxy shows the icon of the item last chosen (or the selected one) and looks selected while one of its real buttons is
  function sync() {
    if (!bar.isConnected) { destroy(); return; }
    for (const v of views) {
      const mine = v.g.items.findIndex(it => !!it.icon && on(it)), sel = mine >= 0 ? mine : v.g.items.findIndex(on);   // a tool of mzLab that is on wins
      if (sel >= 0) v.cur = sel;
      v.btn.replaceChildren(icon(v.g.items[v.cur]));
      v.btn.classList.toggle("tp-sel", sel >= 0); v.btn.setAttribute("aria-pressed", String(sel >= 0));
      if (v.items.length === 1) continue;                               // a toggle: no caret, no menu
      v.btn.appendChild(caret(d));
      v.btn.classList.toggle("tp-sel", sel >= 0); v.btn.setAttribute("aria-pressed", String(sel >= 0));
      v.items.forEach((b, i) => b.classList.toggle("tp-sel", i === sel));
    }
  }
  const obs = new MutationObserver(sync), gone = new MutationObserver(() => { if (!bar.isConnected) destroy(); });
  function destroy() { unwatch(); unmountPalette(); obs.disconnect(); gone.disconnect(); bar.remove(); style.remove(); d.documentElement.dataset.tpBar = "native"; }

  d.head.appendChild(style); root.appendChild(bar); watchRoom(/** @type {HTMLElement} */ (root), bar);
  const app = d.querySelector('[class*="App-module_app"]') || d.body;
  obs.observe(app, { subtree: true, attributes: true, attributeFilter: ["class"] }); gone.observe(root, { childList: true });
  d.documentElement.dataset.tpBar = "menu"; sync();
  return {
    state: "menu", destroy, sync,
    /** The tool groups that the student switched off hide their proxy too. */
    update(choice) { for (const v of views) v.box.hidden = !!v.g.tool && choice[v.g.tool] === false; bar.hidden = views.every(v => v.box.hidden); if (bar.hidden) closeAll(); },
  };
}
