// @ts-strict
// @ts-check
"use strict";
// Printing the Data view (Ctrl+P, or Print in the browser menu): only the panels, on paper colours (app-print.css has the layout).
// The plots are canvases drawn by asynchronous code, and a page cannot delay a print that has started. So Ctrl+P draws them with the palette of the saved images
// first and prints after; a print from the browser menu finds them as they are on screen, and from a dark theme app-print.css turns their colours over.
const PRINTPAGE = (() => {
  const R = document.documentElement, PAPER = { w: 700, h: 900 };      // CSS pixels inside the margins of an upright A4 or Letter page: a panel is never wider or taller
  /** @type {string | null} */ let theme = null;      // the theme of the page while it wears the light one
  let drawn = false, busy = false;
  // `zoom` scales a whole panel to the paper: Firefox before 126 does not have it and prints the page as it is
  const usable = () => CSS.supports("zoom", "0.5") && typeof E !== "undefined" && S.view === "data" && !document.querySelector("dialog[open]:not([data-page])") && tabPanels().some((/** @type {Pannello} */ p) => p.el?.offsetWidth);
  const lightPage = () => { if (theme === null) { theme = R.getAttribute("data-theme") || ""; R.setAttribute("data-theme", "light"); } };
  // the plots share the widest margins of the chromatograms, known once these are drawn: when they change (other text sizes on paper), every plot is drawn once more
  const margins = () => { const w = /** @type {any} */ (window); return w.MARG_L + "/" + w.MARG_R; };
  const redraw = async () => { for (let was = "", n = 0; was !== margins() && n < 3; n++) { was = margins(); await Promise.all(tabPanels().map((/** @type {Pannello} */ p) => draw(p))); } };
  async function ready() {
    lightPage(); EXPORTING = true; paintFiles(); drawn = true;
    await redraw();
  }
  function back() {
    R.classList.remove("print-panels", "print-flip");
    const turned = theme !== null;
    if (theme !== null) { if (theme) R.setAttribute("data-theme", theme); else R.removeAttribute("data-theme"); theme = null; }
    if (drawn) { drawn = false; EXPORTING = false; paintFiles(); redraw(); }
    else if (turned && isDark()) redraw();      // a plot drawn during the print (a new size, a late answer) has the light colours
  }
  addEventListener("beforeprint", () => {
    if (!usable()) return;
    const flip = !drawn && isDark();
    const k = Math.min(1, PAPER.w / tabPanels().reduce((/** @type {number} */ w, /** @type {Pannello} */ p) => Math.max(w, p.el ? p.el.offsetLeft + p.el.offsetWidth : 0), 1));      // one scale for all: panels side by side stay so
    tabPanels().forEach((/** @type {Pannello} */ p, /** @type {number} */ i) => {
      const hd = /** @type {HTMLElement | null} */ (p.el?.querySelector(".hd")); if (!hd || !p.el.offsetWidth) return;
      hd.setAttribute("data-print", [p.num ? p.num + " · " : "", plotCaption(p)].join(""));
      const st = p.el.style; st.setProperty("--print-i", String(p.num || i + 1));      // printed in the order of the screen
      st.setProperty("--print-k", String(Math.min(k, PAPER.h / p.el.offsetHeight))); st.setProperty("--print-h", hd.offsetHeight + "px"); st.setProperty("--print-pw", p.el.offsetWidth + "px"); st.setProperty("--print-ph", p.el.offsetHeight + "px");
    });
    lightPage(); R.classList.add("print-panels"); R.classList.toggle("print-flip", flip);
  });
  addEventListener("afterprint", back);
  addEventListener("keydown", e => {
    if ((e.key || "").toLowerCase() !== "p" || e.altKey || e.shiftKey || !(e.ctrlKey || e.metaKey) || e.defaultPrevented || window.MZLAB_DESKTOP || !usable()) return;
    e.preventDefault(); if (busy) return;
    busy = true;
    ready().catch(() => {}).then(() => {
      busy = false; window.print();
      // Safari returns at once and some browsers send no `afterprint`: the first action on the page puts it back too
      const again = () => { removeEventListener("pointerdown", again, true); removeEventListener("keydown", again, true); if (drawn) back(); };
      if (drawn) { addEventListener("pointerdown", again, true); addEventListener("keydown", again, true); }
    });
  });
  return { ready, back };
})();
window.PRINTPAGE = PRINTPAGE;
