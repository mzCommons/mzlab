// @ts-strict
// @ts-check
// Collapse icon-only commands using one snapshot of their actual widths.
// The existing command registry keeps ownership of visibility, dispatch and shortcuts.

/** @param {HTMLElement} bar @param {Map<string,string>} dropped */
function collapse(bar, dropped) {
  const gap = parseFloat(getComputedStyle(bar).columnGap) || 0;
  const widths = new Map();
  for (const el of bar.children) {
    if (!(el instanceof HTMLElement) || el.hidden) continue;
    const style = getComputedStyle(el);
    const id = el.dataset.cmd || (el.hasAttribute("data-hrgrp") ? "hrSep" : "endSep");
    widths.set(id, el.getBoundingClientRect().width + parseFloat(style.marginLeft) + parseFloat(style.marginRight) + gap);
  }
  // Each candidate is a set of keys. Only the final set is written to the DOM.
  const shown = new Set(widths.keys());
  shown.delete("more");
  shown.delete("chemistry");
  const available = bar.clientWidth + gap;
  const fits = () => [...shown].reduce((sum, id) => sum + widths.get(id), 0) <= available;
  const move = (/** @type {string} */ id, /** @type {string} */ group) => {
    if (!shown.delete(id)) return;
    dropped.set(id, group);
    shown.add(group);
  };
  const chemistry = ["calc", "addloss", "ptable"];
  if (!fits()) chemistry.forEach(id => move(id, "chemistry"));
  for (const id of ["qaqc", "form", "scan", "chemistry", "idn"]) {
    if (fits()) break;
    if (id === "chemistry" && !shown.has("more")) continue;
    if (id === "chemistry" && shown.delete(id)) {
      for (const cmd of chemistry) if (dropped.has(cmd)) dropped.set(cmd, "more");
      shown.add("more");
    } else move(id, "more");
    if (!["scan", "form", "idn"].some(key => shown.has(key))) shown.delete("hrSep");
  }
  return !fits(); // omit the last decorative separator at the minimum width
}

// Group chemistry before dropping scientific labels. The ordinary icon-only
// fallback still owns the narrowest widths and unusually long translations.
/** @param {HTMLElement} bar @param {Map<string,string>} dropped */
function science(bar, dropped) {
  if (!bar.querySelector('[data-cmd="form"]:not([hidden])')) return false;
  const chemistry = /** @type {HTMLElement} */ (bar.querySelector('[data-cmd="chemistry"]'));
  const group = bar.querySelectorAll(':is([data-cmd="addloss"],[data-cmd="ptable"],[data-cmd="form"]):not([hidden])');
  const first = bar.querySelector('[data-cmd="file"]'), last = bar.querySelector('[data-cmd="search"]');
  const fits = () => first && last && last.getBoundingClientRect().right - first.getBoundingClientRect().left <= bar.clientWidth;
  // A wide font can crowd the utility labels while both split controls still fit.
  bar.dataset.science = "split";
  if (fits()) return true;
  chemistry.hidden = false;
  for (const b of group) b.setAttribute("hidden", "");
  for (const level of ["full", "libraries", "tools", "text"]) {
    bar.dataset.science = level;
    if (fits()) {
      for (const b of group) dropped.set(/** @type {string} */ (b.getAttribute("data-cmd")), "chemistry");
      return true;
    }
  }
  delete bar.dataset.science;
  chemistry.hidden = true;
  for (const b of group) b.removeAttribute("hidden");
  return false;
}

BARRA.setGrouping({ collapse, science });

// Keep the real Add buttons (including their undo paths and disabled reasons).
// Their order changes with the active files. Read it again when opening the menu.
function installAddStrip() {
  const group = document.getElementById("g-add");
  if (!group || !window.BARRA) return;
  const buttons = Array.from(group.querySelectorAll("button")).filter(b => b.id !== "np-add-panel");
  // Text only: the label says it all. The name for the menu and the tooltip comes from the text.
  // SIM and MRM share one command: SIMUI changes its text when files change.
  function decorate(/** @type {HTMLElement} */ button) {
    // The «+» sits on the baseline in the font: wrap it so the CSS can centre it on the text (the text content stays the same).
    const first = button.firstChild;
    if (first?.nodeType === Node.TEXT_NODE && /^\s*\+/.test(first.textContent || "")) {
      const rest = (first.textContent || "").replace(/^\s*\+/, "");
      const plus = document.createElement("span");
      plus.className = "pl";
      plus.textContent = "+";
      first.textContent = rest;
      button.insertBefore(plus, first);
    }
    const name = button.textContent?.replace(/^\s*\+\s*/, "").trim() || BARRA.name(BARRA.byId(button.id.slice(3)));
    if (!button.title || button.title === button.dataset.addName) button.title = name;
    button.dataset.addName = name;
  }
  for (const button of buttons) {
    decorate(button);
    // The language and the SIM/MRM wording rewrite the text: wrap the «+» again.
    new MutationObserver(() => decorate(button)).observe(button, { childList: true });
  }
  // A restored session already drew the + button in the first paint: keep that node
  const add = /** @type {HTMLButtonElement} */ (document.getElementById("np-add-panel") || document.createElement("button"));
  add.id = "np-add-panel";
  add.type = "button";
  add.textContent = "+";
  add.title = I18N.t("cmd.add.tip");
  add.setAttribute("aria-label", I18N.t("cmd.add.lab"));
  add.setAttribute("aria-haspopup", "menu");
  add.setAttribute("aria-expanded", "false");
  add.hidden = true;   // the first fitAdd shows it when the buttons fold
  if (!add.parentNode) group.prepend(add);
  group.classList.add("adaptive");
  add.onclick = () => {
    if (add.getAttribute("aria-expanded") === "true") return BARRA.closeMenu(true);
    const rows = Array.from(group.querySelectorAll("button")).filter(b => b !== add).map(button => {
      const id = button.id.slice(3), command = BARRA.byId(id);
      return { id, label: button.dataset.addName, ic: command.ic(), title: button.title,
        dis: button.dataset.why || (button.disabled ? button.title : ""), fn: () => button.click() };
    });
    BARRA.openMenu(add, rows);
  };
  let full = 0;
  function fitAdd() {
    if (!group?.offsetWidth) return;
    // Fold into the + menu when the full labels do not fit (measured with the + hidden, and with the room of the labels also when folded).
    group.classList.remove("slim");
    const style = getComputedStyle(group);
    const gap = parseFloat(style.columnGap) || 0;
    const room = group.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    // Folded buttons are display:none and cannot be measured: keep the last width seen while they were shown.
    const folded = group.classList.contains("deck");
    if (!folded || !full) {
      if (folded) group.classList.remove("deck");   // restored folded: show the labels for a moment to measure them
      full = buttons.reduce((sum, b) => sum + b.getBoundingClientRect().width, 0) + gap * (buttons.length - 1);
      if (folded) group.classList.add("deck");
    }
    const deck = folded ? full + 40 > room : full > room;   // 40 px of spare room before it unfolds, so it does not flicker
    group.classList.toggle("slim", deck);
    const focus = document.activeElement;
    if (add.hidden === deck) {
      const restore = !deck && add.getAttribute("aria-expanded") === "true";
      const command = restore ? focus?.getAttribute("data-cmd") : null;
      if (restore) BARRA.closeMenu(false);
      group.classList.toggle("deck", deck);
      add.hidden = !deck;
      if (deck && buttons.some(b => b === focus)) add.focus();
      if (!deck && (focus === add || restore)) {
        const direct = buttons.find(b => !b.disabled && b.id === "np-" + command);
        (direct ?? buttons.find(b => !b.disabled))?.focus({ preventScroll: true });
      }
    }
  }
  group.classList.add("set");   // from here the script decides the fold (it must measure the labels, which the CSS fold hides): until then the container query in app.css does
  FRAME.ro(group, fitAdd);
  for (const button of buttons) FRAME.ro(button, fitAdd);
  fitAdd();
}
installAddStrip();
