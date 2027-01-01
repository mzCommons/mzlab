// @ts-strict
// @ts-check
// Tooltips of the whole program: pointer rest, keyboard focus and touch long press (WCAG 1.4.13).
// Split from eventi.js: classic script, loaded right after it; TIP_DELAY comes from pannelli.js.
// ---- discreet tooltip on every button and control: shown after TIP_DELAY (0.85 s) of pointer rest or keyboard focus, hidden when either leaves or on Esc.
// The text is the element's title; it moves to data-tip on first hover so the browser's own tooltip does not also show; screen readers keep the name or description (moveTitle).
// The box itself is for the eye only (aria-hidden): the same text is already the name or the description of the control, and a second copy at the end of the page belongs to nothing.
(function () {
  const tip = document.createElement("div"); tip.id = "qtip"; tip.hidden = true; tip.setAttribute("aria-hidden", "true"); document.body.appendChild(tip);
  const SEL = "[title], [data-tip], [data-tiph]";
  let timer = null, cur = null;
  // title -> data-tip; screen readers keep it: as the name where it was the only one (icon-only button, unlabelled field, iframe), else as the description
  const moveTitle = (/** @type {HTMLElement} */ t) => {
    if (!t.hasAttribute("title")) return;
    const v = /** @type {string} */ (t.getAttribute("title")); t.dataset.tip = v; t.removeAttribute("title");
    if (t.hasAttribute("aria-label") || t.hasAttribute("aria-labelledby")) { if (t.getAttribute("aria-label") !== v && !t.hasAttribute("aria-description")) t.setAttribute("aria-description", v); return; }
    const field = /^(INPUT|SELECT|TEXTAREA)$/.test(t.tagName), named = field ? !!(/** @type {HTMLInputElement} */ (t).labels || []).length || !!t.getAttribute("placeholder") : !!(t.textContent || "").trim() || !!t.querySelector("img[alt]:not([alt=''])");
    // aria-label only where ARIA allows a name (not on a plain div or span: axe aria-prohibited-attr)
    if (!named && t.matches("button, a[href], input, select, textarea, iframe, [role]:not([role=none]):not([role=presentation]):not([role=generic])")) t.setAttribute("aria-label", v); else if (!t.hasAttribute("aria-description")) t.setAttribute("aria-description", v);
  };
  let byKey = false;   // the last input was the keyboard
  let focusAt = -1e9;   // when a keyboard focus last asked for a tooltip
  const hide = () => { clearTimeout(timer); timer = null; tip.hidden = true; cur = null; };
  // Native disabled buttons cannot take focus. Offer their reasons at one keyboard
  // stop without changing the panel toolbar's roving focus or pointer targets.
  const group = document.getElementById("g-tools"), bar = document.getElementById("pbar");
  if (group && bar) {
    const reasons = () => {
      const fit = bar.querySelector("button[data-a=fit]:disabled:not([hidden])");
      const text = [...group.querySelectorAll("#np-undo:disabled, #np-redo:disabled")].map(b => b.getAttribute("aria-description")).filter(Boolean);
      if (fit) text.push(I18N.t("ctl.zreset") + ": " + I18N.t("ctl.zreset.off"));
      const label = text.join(" · ");
      if (label === group.getAttribute("aria-label")) return;
      if (cur === group) hide();
      if (label) {
        group.setAttribute("role", "group");
        group.setAttribute("aria-label", label);
        group.tabIndex = 0;
      } else {
        group.removeAttribute("tabindex");
        group.removeAttribute("aria-label");
        group.removeAttribute("role");
      }
    };
    new MutationObserver(reasons).observe(group, { subtree: true, attributeFilter: ["aria-description"] });
    // The panel changes replace the toolbar. Ignore cursor readouts inside it.
    new MutationObserver(records => {
      if (records.some(r => r.target === bar || /** @type {Element} */ (r.target).matches?.("[data-a=fit]"))) reasons();
    }).observe(bar, { subtree: true, childList: true, attributeFilter: ["disabled", "hidden"] });
    reasons();
  }
  // Resolve only when shown. The action registry owns both readiness and platform formatting.
  const buttons = new Map([["drop", "app.apri"], ["sb-toggle", "app.pannelli"], ["fprev", "app.filePrec"], ["fnext", "app.fileSucc"]]);
  // panel-bar buttons (data-a): the actions whose key they stand for, the first one that applies to the panel wins (stable ids, never the translated text)
  const barKeys = new Map([["max", ["view.fullscreen"]], ["rul", ["spec.measureKey"]], ["xicb", ["spec.xic"]], ["xic", ["chrom.wl", "chrom.xic", "xic.addIon"]], ["fit", ["chart.intera"]], ["zreset", ["chart.intera"]]]);
  // buttons of the main bar (data-cmd) that run an action with a key
  const cmdKeys = new Map([["report", "app.esporta"], ["xic", "data.xic"]]);
  function hint(/** @type {HTMLElement} */ t) {
    if (typeof AZIONI === "undefined" || typeof E === "undefined" || t.matches(":disabled,[aria-disabled=true]") || document.querySelector("dialog[open]")) return;
    const bar = t.dataset.a ? barKeys.get(t.dataset.a) : undefined;
    const ids = bar ? bar : [(t.dataset.cmd && cmdKeys.get(t.dataset.cmd)) || (t.matches('#nav [data-v="data"]') ? "app.dati" : t.matches('#nav [data-v="flow"]') ? "app.flow" : t.matches('#nav [data-v="draw"]') ? "app.disegno" : buttons.get(t.id))];
    for (const id of ids) {
      const a = id && AZIONI.get(id);
      if (!a || !a.shortcut) continue;
      const p = a.shortcut.where === "chart" ? AZIONI.panelOf(document.activeElement) : E.active;
      if (a.shortcut.where === "chart" && !(p?.el.contains(t) || (p && p === E.active && t.closest("#pbar")))) continue;      // the shared bar (#pbar) is outside the panel but belongs to the active one
      // «whole view» is the key of the active panel, and while one of its integrations is selected Backspace deletes that instead
      if (id === "chart.intera" && E.active && (!(E.active.el.contains(t) || t.closest("#pbar")) || E.active.ints?.some((/** @type {any} */ i) => i.id === E.active.isel))) continue;
      if (!a.shortcut.mod && !a.shortcut.alt && AZIONI.inTextField(document.activeElement)) return;
      const c = { view: a.shortcut.where === "chart" ? p.type : S.view, p };
      if (AZIONI.shown(a, c) && AZIONI.ready(a, c)) return a.shortcut;
    }
  }
  // draws the tooltip of t: below, else above, else beside it (never over the element it describes); a tooltip made of HTML (data-tiph) wins over the plain text
  const show = (/** @type {HTMLElement} */ t) => {
    const txt = t === group ? t.getAttribute("aria-label") : t.dataset.tip || t.getAttribute("title"), html = t.dataset.tiph;
    if (html) tip.innerHTML = html; else tip.textContent = /** @type {string} */ (txt);
    const key = hint(t);
    if (key && !tip.querySelector("kbd")) {
      if (!html && (t.id === "sb-toggle" || t.id === "fprev" || t.id === "fnext") && key.label) tip.textContent = I18N.t(key.label);
      const kbd = document.createElement("kbd"); kbd.textContent = AZIONI.keyText(key);
      tip.append(" ", kbd);
    }
    tip.hidden = false;
    // a toolbar control keeps the tooltip clear of the whole outermost toolbar, so neighbouring buttons stay visible
    let zone = /** @type {HTMLElement} */ (t); for (let e = t.parentElement; e; e = e.parentElement) if (e.matches("#stbar, #tools, [role=toolbar]")) zone = e;
    const r = t.getBoundingClientRect(), z = zone.getBoundingClientRect(), w = tip.offsetWidth, h = tip.offsetHeight, m = 6, below = z.bottom + m + h + m <= innerHeight, above = z.top - m - h >= m;
    let x = Math.max(m, Math.min(innerWidth - w - m, r.left + r.width / 2 - w / 2)), y = below ? z.bottom + m : z.top - m - h;
    if (!below && !above) { y = Math.max(m, Math.min(innerHeight - h - m, r.top)); x = z.right + m + w + m <= innerWidth ? z.right + m : Math.max(m, z.left - m - w); }
    if (t.id === "drop" && !byKey) y = Math.max(m, Math.min(innerHeight - h - m, r.bottom - h - 14));   // the big drop zone: inside it, not over the buttons below
    tip.style.left = x + "px"; tip.style.top = y + "px";
  };
  // a page that changes under a pointer nobody moves sends mouseover and mouseout too: they must not take the tooltip from the focused control
  let px = NaN, py = NaN;
  document.addEventListener("mousemove", e => { px = e.clientX; py = e.clientY; }, { capture: true, passive: true });
  const still = (/** @type {MouseEvent} */ e) => byKey && cur && e.clientX === px && e.clientY === py;
  document.addEventListener("mouseover", e => {
    if (still(e)) return;
    const el = /** @type {HTMLElement} */ (e.target), t = /** @type {HTMLElement | null} */ (el.closest && el.closest(SEL));
    if (t === cur) return;
    hide();
    if (!t || t.closest("dialog[open]")) return;
    moveTitle(t);
    const txt = t.dataset.tip, html = t.dataset.tiph; if (!txt && !html) return;
    cur = t;
    const delay = t.closest(".fl, #fl-hint") ? 700 : TIP_DELAY;
    timer = setTimeout(() => show(t), delay);
  });
  document.addEventListener("qtip:arm", e => {   // the specimen under a resting pointer got its name (leaf-names.js): the same wait as for a pointer that arrives
    const t = /** @type {HTMLElement} */ (/** @type {CustomEvent} */ (e).detail);
    if (cur || !t.dataset.tip) return;
    cur = t; timer = setTimeout(() => show(t), 700);
  });
  document.addEventListener("qtip:hide", hide);   // the landing specimen leaves its place: a pending or visible name must go (leaf-names.js)
  document.addEventListener("mouseout", e => { if (cur && !still(e) && !(e.relatedTarget && cur.contains(e.relatedTarget))) hide(); });
  // Esc with a tooltip up puts away only the tooltip (WCAG 1.4.13: dismissible without moving focus), never the panel under it
  addEventListener("keydown", e => { if (e.key === "Escape" && !tip.hidden) { hide(); e.stopImmediatePropagation(); e.preventDefault(); } }, true);
  ["mousedown", "keydown", "wheel"].forEach(ev => document.addEventListener(ev, hide, true));
  // keyboard focus shows the same tooltip as the pointer, after the same rest; a focus that follows a click or a touch does not (the pointer has its own path)
  document.addEventListener("keydown", () => { byKey = true; }, true);
  document.addEventListener("pointerdown", () => { byKey = false; }, true);
  document.addEventListener("focusin", e => {
    const el = /** @type {HTMLElement} */ (e.target), t = el === group ? group : /** @type {HTMLElement | null} */ (el.closest && el.closest(SEL));
    // A background tooltip must not consume Escape after focus enters a modal.
    if (el.closest?.("dialog:modal")) return hide();
    if (!byKey || !t || t === cur || t.closest("dialog[open]")) return;
    hide();
    // the title stays: it is the accessible name of icon-only buttons, and the browser's own tooltip shows only on hover
    if (t !== group && !t.dataset.tip && !t.dataset.tiph && !t.getAttribute("title")) return;
    cur = t; focusAt = performance.now(); timer = setTimeout(() => show(t), TIP_DELAY);
  });
  document.addEventListener("focusout", e => { if (cur && cur.contains(/** @type {Node} */ (e.target)) && !(e.relatedTarget && cur.contains(/** @type {Node} */ (e.relatedTarget)))) hide(); });
  // touch has no hover: a 0.6 s long press shows the tooltip; the click after release is swallowed. Graphs and file rows keep long press = right click (touch.js)
  let lpT = null, lpX = 0, lpY = 0, lpDone = 0, lpUp = false;      // lpDone: the lift that ends a press whose tooltip came up; the click a finger sends on lifting (iOS and Chromium, however long the press) is swallowed for 700 ms after it
  const lpStop = () => clearTimeout(lpT);
  document.addEventListener("pointerdown", e => {
    lpStop(); lpUp = false; if (e.pointerType !== "touch") return; if (!tip.hidden) hide();      // the next touch puts the tooltip of a long press away
    const el = /** @type {HTMLElement} */ (e.target), t = /** @type {HTMLElement | null} */ (el.closest && el.closest(SEL));
    if (!t || t.closest("dialog[open], canvas, .fl, .pnl .cv")) return;
    lpX = e.clientX; lpY = e.clientY;
    lpT = setTimeout(() => {
      moveTitle(t);
      if (!t.dataset.tip && !t.dataset.tiph) return;
      show(t); lpUp = true; cur = t; clearTimeout(timer); timer = setTimeout(hide, 2800);
    }, 600);
  }, true);
  document.addEventListener("pointermove", e => { if (lpT && Math.hypot(e.clientX - lpX, e.clientY - lpY) > 10) lpStop(); }, true);
  ["pointerup", "pointercancel"].forEach(ev => document.addEventListener(ev, () => { lpStop(); if (lpUp) { lpDone = Date.now(); lpUp = false; } }, true));
  document.addEventListener("click", e => { if (Date.now() - lpDone < 700) { e.stopPropagation(); e.preventDefault(); lpDone = 0; } }, true);
  // the scroll that focusing a control brings into view must not cancel the tooltip that focus just asked for
  addEventListener("scroll", () => { if (!(byKey && performance.now() - focusAt < 200)) hide(); }, true);
})();
