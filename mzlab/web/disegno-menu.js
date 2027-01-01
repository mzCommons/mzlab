// @ts-check
// Rows of the Draw context menu (#ctx) as real menu items: role, roving tabindex, arrows / Enter / Space / Esc, the pattern of explore.js menu().
// Shared by the canvas menu and the label menu of draw.js; the canvas rows come from an ordered registry (menuAdd) so modules add rows without editing draw.js,
// and a row can open a submenu (ctxSub).
// The button a menu came from can sit in the drawing frame: Firefox focuses it only once its window has the focus.
function giveBack(/** @type {HTMLElement} */ el) {
  const w = el.ownerDocument.defaultView;
  if (w && w !== window) w.focus();
  el.focus();
}
// Firefox does not scroll the menu to a row that is only half hidden when it takes the focus.
function goTo(/** @type {HTMLElement} */ el) { el.focus(); el.scrollIntoView({ block: "nearest" }); }
export function ctxRow(/** @type {HTMLElement} */ m, /** @type {string} */ text, /** @type {() => void} */ fn, /** @type {string | undefined} */ title = undefined) {
  const e = document.createElement("div");
  e.textContent = text; e.setAttribute("role", "menuitem"); e.tabIndex = -1; e.onclick = fn;
  if (title) e.title = title;
  e.addEventListener("keydown", (/** @type {KeyboardEvent} */ k) => {
    const its = [...m.children].filter(x => x.getAttribute("role") === "menuitem"), i = its.indexOf(e), up = /** @type {any} */ (m)._up;
    if (k.key === "ArrowDown" || k.key === "ArrowUp") { k.preventDefault(); k.stopPropagation(); goTo(/** @type {HTMLElement} */ (its[(i + (k.key === "ArrowDown" ? 1 : -1) + its.length) % its.length])); }
    else if (k.key === "Home" || k.key === "End") { k.preventDefault(); k.stopPropagation(); goTo(/** @type {HTMLElement} */ (its[k.key === "Home" ? 0 : its.length - 1])); }
    else if (k.key === "ArrowRight" && e.getAttribute("aria-expanded") === "true") { k.preventDefault(); k.stopPropagation(); /** @type {HTMLElement | null} */ (e.nextElementSibling?.querySelector("[role=menuitem]:not([hidden]):not([data-back])"))?.focus(); }
    else if (k.key === "Enter" || k.key === " " || (k.key === "ArrowRight" && e.hasAttribute("aria-haspopup"))) { k.preventDefault(); k.stopPropagation(); e.click(); }
    else if (up && (k.key === "Escape" || k.key === "ArrowLeft")) { k.preventDefault(); k.stopPropagation(); up.close(true); }   // a submenu: back to its row
    else if (k.key === "Escape") { k.preventDefault(); k.stopPropagation(); m.hidden = true; const r = /** @type {any} */ (m)._ret; if (r && r.focus) giveBack(r); }
  });
  m.appendChild(e);
  return e;
}
// A row that opens a submenu (ARIA menu button inside the menu): hover, click or tap, Enter / Space / Right arrow open it on its first row; Left arrow or Esc
// come back to the row. The submenu sits beside the row (left of it when there is no room on the right) and its rows close the whole menu like any other.
export function ctxSub(/** @type {HTMLElement} */ m, /** @type {string} */ text, /** @type {{ text: string, title?: string, id?: string, heading?: string, run?: () => void }[]} */ items, /** @type {() => void} */ done, /** @type {string | undefined} */ title = undefined) {
  const sub = document.createElement("div"); sub.className = "ctx-sub"; sub.setAttribute("role", "menu"); sub.setAttribute("aria-label", text); sub.hidden = true;
  let t = 0;
  // Touch synthesizes mouse events after a tap. Only an actual mouse may
  // open on hover, and leaving must not dismiss a keyboard-owned submenu.
  const compact = () => m.firstElementChild?.hasAttribute("data-scroll-menu") || innerWidth < 520 || matchMedia("(pointer: coarse)").matches;
  const back = ctxRow(sub, "‹ " + text, () => /** @type {any} */ (sub)._up.close(true));
  back.addEventListener("click", ev => ev.stopPropagation());
  back.dataset.back = "";
  back.remove();
  const open = (/** @type {boolean} */ focus) => {
    clearTimeout(t); m.querySelectorAll(":scope > .ctx-sub").forEach(o => { if (o !== sub) /** @type {any} */ (o)._up.close(false); });
    if (!m.isConnected || m.hidden) return;
    sub.hidden = false; row.setAttribute("aria-expanded", "true");
    if (compact()) sub.prepend(back); else back.remove();
    sub.style.maxHeight = "";
    const r = row.getBoundingClientRect(), box = m.getBoundingClientRect(), w = sub.offsetWidth, h = sub.getBoundingClientRect().height;
    if (compact()) {
      // Cover the parent level. Keep the back row in the same scrolling menu.
      for (const child of m.children) if (child !== sub) /** @type {HTMLElement} */ (child).style.visibility = "hidden";
      sub.style.position = "fixed";
      sub.style.left = Math.max(4, Math.min(box.left, innerWidth - w - 4)) + "px";
      sub.style.top = Math.max(4, Math.min(box.top, innerHeight - h - 4)) + "px";
      sub.style.maxHeight = "calc(100dvh - 8px)";
      sub.style.overflowY = "auto";
      sub.scrollTop = 0;
      if (focus) /** @type {HTMLElement | null} */ (sub.querySelector("[role=menuitem]:not([data-back])"))?.focus();
      return;
    }
    sub.style.position = "";
    sub.style.overflowY = "";
    const right = box.right + w <= innerWidth - 4, left = box.left >= w + 4;
    const x = right ? box.right : left ? box.left - w : Math.min(r.left + 12, innerWidth - w - 4);
    let y = r.top - 4;
    if (!right && !left) {
      const above = r.top - 4, below = innerHeight - r.bottom - 4;
      sub.style.maxHeight = Math.max(above, below) + "px";
      y = below >= above ? r.bottom : r.top - Math.min(h, above);
    }
    sub.style.left = Math.round(x - box.left - m.clientLeft) + "px";
    sub.style.top = (Math.max(4, Math.min(y, innerHeight - sub.getBoundingClientRect().height - 4)) - box.top - m.clientTop) + "px";
    if (focus) { const f = sub.querySelector("[role=menuitem]:not([hidden]):not([data-back])"); if (f) /** @type {HTMLElement} */ (f).focus(); }
  };
  const row = ctxRow(m, text, () => { if (sub.hidden) open(true); else /** @type {any} */ (sub)._up.close(true); }, title);
  row.setAttribute("aria-haspopup", "menu"); row.setAttribute("aria-expanded", "false"); row.classList.add("ctx-has");
  row.addEventListener("click", ev => ev.stopPropagation());       // the page closes #ctx on any click that reaches the document (explore.js)
  /** @type {any} */ (sub)._up = { close: (/** @type {boolean} */ focus) => { clearTimeout(t);
    if (sub.contains(back)) for (const child of m.children) /** @type {HTMLElement} */ (child).style.removeProperty("visibility");
    sub.hidden = true; row.setAttribute("aria-expanded", "false"); if (focus) row.focus(); } };
  const later = () => { clearTimeout(t); if (compact() || sub.contains(document.activeElement)) return; t = window.setTimeout(() => /** @type {any} */ (sub)._up.close(false), 300); };
  row.addEventListener("pointerenter", ev => { if (ev.pointerType !== "mouse" || compact()) return; clearTimeout(t); t = window.setTimeout(() => open(false), 120); });
  row.addEventListener("mouseleave", later); sub.addEventListener("mouseenter", () => clearTimeout(t)); sub.addEventListener("mouseleave", later);
  for (const it of items) {
    if (it.heading) {
      const h = document.createElement("span"); h.className = "ctx-heading"; h.textContent = it.heading; h.setAttribute("aria-hidden", "true"); sub.appendChild(h);
    }
    const e = ctxRow(sub, it.text, () => { done(); if (it.run) it.run(); }, it.title);
    if (it.id) e.dataset.row = it.id;
  }
  m.appendChild(sub);
  return row;
}
export function ctxShow(/** @type {any} */ m, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ w, /** @type {boolean} */ kbd) {
  m.setAttribute("role", "menu"); m._ret = kbd ? document.activeElement : null; m._lp = false;
  m.hidden = false;
  // The shared menu replaces its rows between uses. Only a tall menu needs
  // scrolling and the compact submenu, since overflow clips side flyouts.
  const first = m.firstElementChild;
  first?.removeAttribute("data-scroll-menu");
  if (m.offsetHeight > innerHeight - 8) first?.setAttribute("data-scroll-menu", "");
  m.scrollTop = 0;
  // with a finger the menu opens beside it (above it when there is no room below): the finger never rests on a row
  const off = document.documentElement.classList.contains("touch") ? 16 : 0, h = m.offsetHeight;
  let top = y + off; if (off && top + h > innerHeight - 8) top = y - off - h;
  m.style.left = Math.max(4, Math.min(x + off, innerWidth - Math.max(w, m.offsetWidth + 4))) + "px"; m.style.top = Math.max(4, Math.min(top, innerHeight - h - 8)) + "px";
  if (kbd) { const f = m.querySelector("div[role=menuitem]"); if (f) f.focus(); }
}
// Copies to the clipboard and tells the truth: «Copied» only when the browser accepted it, otherwise «Copy failed» (never an unhandled rejection).
export async function copyText(/** @type {string} */ text, /** @type {string} */ okKey = "draw.copy.done") {
  let ok = false;
  try { await clipboardCopy({ "text/plain": text }); ok = true; } catch (_) { /* clipboard refused or missing */ }
  if (window.toast) toast(I18N.t(ok ? okKey : "draw.copy.fail"));
  return ok;
}

/** a grey row: reachable with the arrows, says why in its tooltip, does nothing */
function dim(/** @type {HTMLElement} */ m, /** @type {string} */ text, /** @type {string} */ why) {
  const e = ctxRow(m, text, () => {}, why); e.classList.add("dim"); e.setAttribute("aria-disabled", "true"); return e;
}
// Registry of the canvas menu. An entry: {id, when: "selection" | "whole" | "any", order, label: i18n key or (ctx) => text,
// title?: key or (ctx) => text, show?: (ctx) => boolean, why?: (ctx) => reason ("" = usable; else the row is grey with it), run: (ctx) => void} or, for rows computed at open time, {id, when, order, rows: async (ctx) => [{text, title?, id?, run}]} (id: the row's data-row, else the entry's);
// a computed row with `sub: [{text, title?, id?, run}]` (and no run) opens a submenu of those rows.
// ctx: {K, ev, sel, atoms (Set of atom ids), bonds (selected bond ids), whole (no selection), smiles, x, y, kbd}. Same id = replaced.
/** @type {any[]} */
const REG = [];
export function menuAdd(/** @type {any} */ e) {
  if (!e || !e.id || (!e.run && !e.rows)) throw new Error("menu entry needs id and run or rows");
  const i = REG.findIndex(r => r.id === e.id); const x = { when: "any", order: 100, ...e };
  if (i >= 0) REG[i] = x; else REG.push(x);
  REG.sort((a, b) => a.order - b.order);
}
export const menuIds = () => REG.map(r => r.id);
const txt = (/** @type {any} */ v, /** @type {any} */ c) => typeof v === "function" ? v(c) : v ? I18N.t(v) : undefined;
// Fills #ctx with the rows that apply; the menu's name (aria-label) says what it acts on, the selection or the whole drawing.
// A row that fails is left out: one module's error never takes the whole menu with it.
/** fills the menu from the registry; false when a newer fill took over */
export async function menuFill(/** @type {any} */ m, /** @type {any} */ c) {
  m.hidden = true; m.innerHTML = ""; m.setAttribute("aria-label", c.whole ? I18N.t("draw.ctx.head.whole") : I18N.t("draw.ctx.head.sel", { n: c.atoms.size }));
  const gen = m._gen = (m._gen || 0) + 1;                                // a newer fill (a second right click) wins: the older one stops instead of adding its rows twice
  const done = () => { m.hidden = true; };
  for (const r of REG) {
    if (c.blank && !r.blank) continue;                                   // an empty canvas: only the rows that say so (paste)
    if (r.when === "selection" ? c.whole : r.when === "whole" ? !c.whole : false) continue;
    try {
      const why = r.why ? r.why(c) : "";                                 // a row that cannot act on this drawing: kept in place, grey, with the reason
      if (r.rows) {
        const rows = await r.rows(c); if (m._gen !== gen) return false;
        for (const it of rows) {
          if (it.sub && !why) { if (it.sub.length) ctxSub(m, it.text, it.sub, done, it.title).dataset.row = it.id || r.id; continue; }
          (why ? dim(m, it.text, why) : ctxRow(m, it.text, () => { done(); if (it.run) it.run(); }, it.title)).dataset.row = it.id || r.id;
        }
        continue;
      }
      if (r.show && !r.show(c)) continue;
      (why ? dim(m, txt(r.label, c), why) : ctxRow(m, txt(r.label, c), () => { done(); r.run(c); }, txt(r.title, c))).dataset.row = r.id;
    } catch (_) { /* this row is not offered */ }
  }
  return true;
}

// Reaction captions belong to the scheme, never to the curved electron arrows.
menuAdd({ id: "scheme", order: 40, when: "whole", label: "draw.scheme.open",
  show: (/** @type {any} */ c) => !!c.K.editor.struct().rxnArrows?.size,
  run: (/** @type {any} */ c) => import("./disegno-schema.js").then(m => m.openScheme(c.K, c.sel))
    .catch(() => toast(I18N.t("draw.scheme.failed"))) });
// The Reactivity tab of the side panel (disegno-fukui.js), also when the panel is hidden.
menuAdd({ id: "fukui", when: "whole", order: 75, label: "draw.ctx.fukui",
  run: () => { if (document.getElementById("v-draw")?.classList.contains("noside")) document.getElementById("side-toggle")?.click();
    document.getElementById("draw-reactivity")?.click(); } });

// Export always saves the entire canvas. Reuse the sidebar dialog even when its card is hidden.
menuAdd({ id: "export", when: "whole", order: 80, label: "draw.export.heading", run: () => {
  const view = document.getElementById("v-draw"), dialog = document.getElementById("ex-dlg");
  if (!view || !dialog) return;
  if (dialog.parentElement !== view) view.append(dialog);
  const back = /** @type {any} */ (document.getElementById("ctx"))._ret;
  if (back) dialog.addEventListener("close", () => giveBack(back), { once: true });
  document.getElementById("ex-open")?.click();
} });
