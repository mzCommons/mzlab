// @ts-check
// Mount in the existing editor palette. Invoke the original commands in the
// parent document, so undo, the current selection and saved records stay there.
/** @typedef {[string,string,string]} Choice Label key, command, SVG path */
const CHAIN = "M1 16L3 14.5M5 13L7 11.5L12 16L17 11.5M19 13L21 14.5";      // a chain with two dashed ends
/** @type {Record<string,Choice[]>} */
const tools = {
  "draw.cut.heading": [
    ["draw.cut.line", "#cut-line", "M9 6a3 3 0 1 1-6 0a3 3 0 1 1 6 0M9 18a3 3 0 1 1-6 0a3 3 0 1 1 6 0M8 8L21 20M8 16L21 4"],
    ["draw.cut.add", "#cut-add", "M3 21L16 8M14 5H22M18 1V9M10 21L20 11"],
    ["draw.palette.homolytic", "[name=cut-mode][value=homolytic]", "M2 12H8M16 12H22M9 8V9M15 8V9"],
    ["draw.palette.heterolytic", "[name=cut-mode][value=heterolytic]", "M3 12H10M6.5 8.5V15.5M15 12H22"],
    ["draw.palette.hydrogen", "[name=cut-mode][value=hydrogen]", "M5 4V20M19 4V20M5 12H19"],
    ["draw.preview.apply", "#ds-apply", "M4 12L10 18L20 5"],
    ["draw.frag.all", "#ds-all", "M3 4H21V20H3ZM3 10H21M3 15H21M12 4V20"]
  ],
  "draw.mech.heading": [
    ["draw.palette.pair", "pair", "M3 19Q3 3 20 8L16 3M20 8L14 11"],
    ["draw.palette.single", "single", "M3 19Q3 3 20 8L16 3"],
    ["draw.mech.lone", "#mech-lone", "M5 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0M15 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0"],
    ["draw.mech.ion.label", "#mech-ion", "M4 12h1M11 12H21M16 7V17"],
    ["draw.mech.key", "#mech-key", "M3 3L19 14L11 15L8 21Z"],
    ["draw.palette.arrows", "arrows", "M3 6H21M3 12H21M3 18H21"]
  ],
  "draw.palette.scheme": [
    ["draw.scheme.forward", "[data-scheme-arrow=forward]", "M2 12H22L16 6M22 12L16 18"],
    ["draw.scheme.steps", "[data-scheme-arrow=steps]", "M1 12H22L17 7M22 12L17 17M6 7L11 12L6 17"],
    ["draw.scheme.equilibrium", "[data-scheme-arrow=equilibrium]", "M2 9H22L17 4M22 15H2L7 20"],
    ["draw.scheme.resonance", "[data-scheme-arrow=resonance]", "M2 12H22L17 7M22 12L17 17M7 7L2 12L7 17"],
    ["draw.scheme.open", "[data-draw-tool=captions]", "M3 19L12 4L21 19Z"]
  ],
  "draw.palette.groups": [
    ["draw.brk.square", "[data-draw-tool=brackets-square]", "M8 3H4V21H8M16 3H20V21H16"],
    ["draw.brk.round", "[data-draw-tool=brackets-round]", "M8 3Q0 12 8 21M16 3Q24 12 16 21"],
    ["draw.brk.curly", "[data-draw-tool=brackets-curly]", "M9 3Q5 3 6 9L3 12L6 15Q5 21 9 21M15 3Q19 3 18 9L21 12L18 15Q19 21 15 21"],
    ["draw.summary.variable", "[data-draw-tool=variable]", "M3 8L12 3L21 8V16L12 21L3 16ZM12 12L22 2"],
    ["draw.chain.pe", "chain:pe", CHAIN],
    ["draw.chain.pp", "chain:pp", CHAIN],
    ["draw.chain.pvc", "chain:pvc", CHAIN],
    ["draw.chain.ps", "chain:ps", CHAIN],
    ["draw.chain.pet", "chain:pet", CHAIN]
  ]
};

/** @param {Document} doc @param {string} path */
function icon(doc, path) {
  const svg = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  const mark = doc.createElementNS(svg.namespaceURI, "path");
  for (const [key, value] of Object.entries({ d: path, fill: "none", stroke: "currentColor",
    "stroke-width": "1.7", "stroke-linecap": "round", "stroke-linejoin": "round" })) mark.setAttribute(key, value);
  svg.append(mark);
  return svg;
}

/** @param {Document} owner @param {string} key @param {()=>void} arrows */
function activate(owner, key, arrows) {
  if (key === "arrows") { arrows(); return true; }
  if (key === "single" || key === "pair") {
    const radio = owner.querySelector('[name=mech-kind][value=' + key + ']');
    const arrow = owner.getElementById("mech-arrow");
    if (!radio || !arrow) return false;
    /** @type {HTMLElement} */ (radio).click();
    if (arrow.getAttribute("aria-pressed") !== "true") arrow.click();
    return true;
  }
  if (key.startsWith("chain:")) {
    import("./disegno-chains.js").then(m => m.addChain(key.slice(6))).catch(() => toast(I18N.t("draw.quick.slow")));
    return true;
  }
  const button = /** @type {HTMLButtonElement|null} */ (owner.querySelector(key));
  // these two are wired by the cut preview, which wakes up when the panel shows the tool: one microtask later, or the first use does nothing
  if (button && (key === "#ds-all" || key === "#ds-apply")) { queueMicrotask(() => { if (!button.disabled && !button.hidden) button.click(); }); return true; }
  if (!button || button.disabled || button.hidden) return false;
  button.click();
  // a kind of cleavage is chosen to cut with it: the line starts, as the arrow does for its two heads
  const line = key.startsWith("[name=cut-mode]") && owner.getElementById("cut-line");
  if (line && line.getAttribute("aria-pressed") !== "true") line.click();
  return true;
}

/** @param {HTMLElement} bar @param {Document} owner @param {()=>void} arrows */
export function mountPalette(bar, owner, arrows) {
  const doc = bar.ownerDocument;
  const controller = new (doc.defaultView || window).AbortController(), options = { signal: controller.signal };
  let close = () => {};
  const legacy = /** @type {HTMLElement|null} */ (bar.querySelector('[data-tp="bond-cuts"]'));
  const display = legacy?.style.display;
  if (legacy) { legacy.style.display = "none"; delete legacy.dataset.tp; }
  const groups = Object.entries(tools).map(([label, choices]) => {
    const box = doc.createElement("div");
    box.className = "tpb-g";
    const button = doc.createElement("button"), menu = doc.createElement("div");
    button.type = "button";
    button.dataset.tp = label === "draw.cut.heading" ? "bond-cuts" : label;
    if (label === "draw.cut.heading") button.setAttribute("aria-pressed", "false");
    button.dataset.palette = label;
    button.setAttribute("aria-haspopup", "menu");
    button.setAttribute("aria-controls", menu.id = "tp-" + label.replaceAll(".", "-"));
    button.setAttribute("aria-expanded", "false");
    menu.setAttribute("role", "menu");
    menu.setAttribute("aria-label", I18N.t(label));
    button.setAttribute("aria-keyshortcuts", "Alt+ArrowDown");
    menu.hidden = true;
    box.append(button, menu);
    bar.insertBefore(box, legacy?.parentNode === bar ? legacy : null);
    let current = 0;
    function showVariant() {
      const [key, , path] = choices[current];
      const corner = icon(doc, "M3 21L21 3V21Z");
      corner.classList.add("tpb-caret");
      const symbol = label === "draw.palette.scheme" ? "M2 9H22L17 4M22 15H2L7 20"
        : label === "draw.palette.groups" ? "M8 3H4V21H8M16 3H20V21H16M9 12H15" : path;
      button.replaceChildren(icon(doc, symbol), corner);
      button.title = [I18N.t(label), I18N.t(key)].join(" · ");
      button.setAttribute("aria-label", button.title);
    }
    const items = choices.map(([key, action, path], i) => {
      const item = doc.createElement("button");
      item.type = "button";
      item.tabIndex = -1;
      item.setAttribute("role", "menuitem");
      item.style.cssText = "gap:6px;justify-content:flex-start;padding:4px 8px;white-space:nowrap";
      item.append(icon(doc, path), I18N.t(key));
      item.onclick = () => {
        close();
        button.focus();
        owner.dispatchEvent(new CustomEvent("mzlab-draw-tool", {detail:label}));
        // Never turn Apply cut into a repeatable primary tool.
        if (activate(owner, action, arrows) && action !== "#ds-apply") { current = i; showVariant(); }
      };
      menu.append(item);
      return item;
    });
    showVariant();
    close = installMenu(box, button, items, menu, () => current, close, options);
    return box;
  });
  return () => {
    controller.abort();
    for (const box of groups) box.remove();
    if (legacy) { legacy.dataset.tp = "bond-cuts"; legacy.style.display = display || ""; }
  };
}

/**
 * @param {HTMLElement} box @param {HTMLButtonElement} button @param {HTMLButtonElement[]} items
 * @param {HTMLElement} menu @param {()=>number} current @param {()=>void} previous
 * @param {AddEventListenerOptions} options
 */
function installMenu(box, button, items, menu, current, previous, options) {
  const doc = box.ownerDocument;
  let held = false, timer = 0;
  const cancel = () => window.clearTimeout(timer);
  const under = (/** @type {boolean} */ on) => document.documentElement.classList.toggle("tp-menu", on);   // the layer of a tool in use lies over the canvas, so over the menu too: it lets the clicks through
  const hide = () => { cancel(); window.CLOSABLE?.remove(menu); under(false); menu.hidden = true; button.setAttribute("aria-expanded", "false"); };
  const open = () => {
    previous();
    cancel();
    menu.hidden = false; under(true);
    button.setAttribute("aria-expanded", "true");
    const bounds = button.getBoundingClientRect();
    const across = doc.defaultView?.getComputedStyle(box.parentElement || box).flexDirection === "row";
    const x = across ? bounds.left : bounds.right + 4;
    const y = across ? bounds.bottom + 4 : bounds.top;
    menu.style.cssText = "position:fixed;max-height:95vh;max-width:95vw;overflow:auto;margin:0;z-index:10";
    // the toolbar is zoomed: a px of its style is not a px of the screen, so the scale and the origin are measured
    menu.style.left = menu.style.top = "0px";
    const from = menu.getBoundingClientRect();
    menu.style.left = menu.style.top = "100px";
    const scale = (menu.getBoundingClientRect().top - from.top) / 100 || 1, view = doc.documentElement;
    menu.style.left = (Math.max(0, Math.min(x, view.clientWidth - from.width)) - from.left) / scale + "px";
    menu.style.top = (Math.max(0, Math.min(y, view.clientHeight - from.height)) - from.top) / scale + "px";
    // Pointer events outside the editor frame reach the host document only.
    window.CLOSABLE?.add(menu, () => { hide(); button.focus(); }, button, { x: false });
    items[current()].focus();
  };
  button.onpointerdown = e => {
    cancel();
    held = false;
    if (e.button === 0) timer = window.setTimeout(() => { held = true; open(); }, 450);
  };
  button.onpointerup = button.onpointercancel = button.onpointerleave = cancel;
  button.oncontextmenu = e => { e.preventDefault(); open(); };
  button.onclick = e => {
    if (held && e.detail) { held = false; return; }
    const r = button.getBoundingClientRect();
    if (e.detail && e.clientX >= r.right - 12 && e.clientY >= r.bottom - 12) {
      if (menu.hidden) open(); else hide();
    } else items[current()].click();
  };
  box.onkeydown = e => {
    if (e.key === "Tab") { hide(); return; }
    const i = items.indexOf(/** @type {HTMLButtonElement} */ (doc.activeElement));
    if (e.key === "Escape" && !menu.hidden) { hide(); button.focus(); }
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (menu.hidden) open();
      else items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length].focus();
    } else if (!menu.hidden && (e.key === "Home" || e.key === "End")) {
      items[e.key === "Home" ? 0 : items.length - 1].focus();
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  doc.addEventListener("pointerdown", e => {
    if (!e.composedPath().includes(box)) hide();
  }, options);
  options.signal?.addEventListener("abort", hide, { once: true });
  return () => { previous(); hide(); };
}
