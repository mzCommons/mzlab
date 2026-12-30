// @ts-check
"use strict";
// Submenu of the right-click menu (menu() of explore.js): an entry with `sub` (its rows, asked again after a Ctrl/Shift click) opens beside it on hover (closing waits 350 ms, so the pointer can cross to it), click or the right
// arrow; a row has a colour swatch and a check mark, arrows move between the rows and Left or Esc go back to the entry. Used for the ions of a SIM file (sim-ui.js).
window.MENUSUB = {
  /** @param {HTMLElement} d the entry @param {{ sub: () => any[] }} it @param {HTMLElement} m the menu */
  wire(d, it, m) {
    d.tabIndex = -1; d.classList.add("hsub"); d.setAttribute("role", "menuitem"); d.setAttribute("aria-haspopup", "menu"); d.setAttribute("aria-expanded", "false");
    // submenu inside the entry: a label equal to its text fails label-in-name
    if (d.getAttribute("aria-label") === (d.textContent || "").trim()) d.removeAttribute("aria-label");
    const car = document.createElement("span"); car.className = "ck"; car.setAttribute("aria-hidden", "true"); car.textContent = "\u203A"; d.appendChild(car);
    const sm = document.createElement("div"); sm.className = "ctxsub"; sm.setAttribute("role", "menu"); sm.hidden = true; d.appendChild(sm);
    const rowsOf = () => [...sm.children].filter(x => x.tagName !== "HR");
    let gone = /** @type {any} */ (0);                              // the pointer may cross the rows below on its way to the submenu: closing waits a moment
    const fill = () => {
      sm.innerHTML = "";
      it.sub().forEach((/** @type {Bag} */ r) => {
        if (r.sep) { sm.appendChild(document.createElement("hr")); return; }
        const e = document.createElement("div"); e.tabIndex = -1; e.setAttribute("role", "check" in r ? "menuitemcheckbox" : "menuitem"); if ("check" in r) e.setAttribute("aria-checked", String(!!r.check)); e.setAttribute("aria-label", r.aria || r.name);
        if (r.color) { const sw = document.createElement("span"); sw.className = r.check ? "sw" : "sw off"; sw.setAttribute("aria-hidden", "true"); sw.style.background = r.color; if (r.tone) sw.style.color = r.tone; e.appendChild(sw); }
        if (r.hover) { const on = (/** @type {boolean} */ v) => () => r.hover(v); e.onmouseenter = e.onfocus = on(true); e.onmouseleave = e.onblur = on(false); }
        { const lb = document.createElement("span"); lb.textContent = r.name; e.appendChild(lb); }        // one flex item, so the italic m/z keeps its spaces
        if (r.check) { const ck = document.createElement("span"); ck.className = "ck"; ck.setAttribute("aria-hidden", "true"); ck.textContent = "\u2713"; e.appendChild(ck); }
        if (r.key) e.dataset.key = r.key;
        if (r.id) e.dataset.azione = r.id;
        // what the files cannot do: grey, its reason as the tooltip, runs nothing
        if (r.dis) { e.className = "dim"; e.setAttribute("aria-disabled", "true"); e.title = r.dis; e.onclick = (/** @type {MouseEvent} */ ev) => ev.stopPropagation(); sm.appendChild(e); return; }
        e.onclick = (/** @type {MouseEvent} */ ev) => { ev.stopPropagation(); const keep = r.keep && r.keep(ev); r.run(ev); if (keep) { fill(); const i = rowsOf().findIndex(x => x.getAttribute("aria-label") === (r.aria || r.name)); if (i >= 0) /** @type {HTMLElement} */ (rowsOf()[i]).focus(); } else m.hidden = true; };
        sm.appendChild(e);
      });
    };
    const open = (/** @type {boolean} */ v) => {
      if (v === !sm.hidden) return;
      if (v) {
        fill(); sm.style.position = ""; sm.hidden = false; PLACE.sub(sm, d);
        // Keep the child outside the clipping region of a scrolling menu.
        if (m.scrollHeight > m.clientHeight) {
          const r = d.getBoundingClientRect();
          sm.style.position = "fixed";
          sm.style.left = parseFloat(sm.style.left) + r.left + "px";
          sm.style.top = parseFloat(sm.style.top) + r.top + "px";
        }
      } else { sm.hidden = true; it.sub().forEach((/** @type {Bag} */ r) => r.hover && r.hover(false)); }
      d.setAttribute("aria-expanded", String(v));
    };
    d.onclick = (/** @type {MouseEvent} */ ev) => { ev.stopPropagation(); if (/** @type {HTMLElement} */ (ev.target).closest(".ctxsub")) return; open(!!ev.detail || !!sm.hidden);      // a pointer click keeps what its hover opened; the keyboard toggles
      if (!sm.hidden && ev.detail === 0) { const f = /** @type {HTMLElement | undefined} */ (rowsOf()[0]); if (f) f.focus(); } };
    // A tap synthesizes mouseenter before click. Opening there can put a child action under that same tap.
    d.onmouseenter = () => { clearTimeout(gone); if (!document.documentElement.classList.contains("ptr-touch")) open(true); };
    d.onmouseleave = () => { clearTimeout(gone); gone = setTimeout(() => { if (!sm.contains(document.activeElement)) open(false); }, 350); };
    d.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => {
      if (e.target === d && e.key === "ArrowRight") { e.preventDefault(); e.stopPropagation(); open(true); const f = /** @type {HTMLElement | undefined} */ (rowsOf()[0]); if (f) f.focus(); }
      else if (e.target !== d) {                                  // inside the submenu: arrows move between its rows, Left or Esc go back to the entry
        const rs = /** @type {HTMLElement[]} */ (rowsOf()), i = rs.indexOf(/** @type {HTMLElement} */ (document.activeElement));
        if (e.key === "Home" || e.key === "End") {
          e.preventDefault(); e.stopPropagation();
          if (rs.length) rs[e.key === "Home" ? 0 : rs.length - 1].focus();
        } else if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); e.stopPropagation(); if (rs.length) rs[(i + (e.key === "ArrowDown" ? 1 : -1) + rs.length) % rs.length].focus(); }
        else if (e.key === "ArrowLeft" || e.key === "Escape") { e.preventDefault(); e.stopPropagation(); open(false); d.focus(); }
        else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); if (i >= 0) rs[i].dispatchEvent(new MouseEvent("click", { bubbles: true, ctrlKey: e.ctrlKey, metaKey: e.metaKey, shiftKey: e.shiftKey })); }
      }
    });
  },
};
