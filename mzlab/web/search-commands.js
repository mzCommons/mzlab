// @ts-strict
"use strict";
// Commands that only the search box lists (lazy, loaded by paletta.js at the first opening): the words a new user types, «help», «save», «compare».
// Each one opens what the page already has: the About and help box, the list of shortcuts, the Download menu of the active panel, the file chooser of a chart.
// Texts: cmd.<id>.* in lang/en/commands.js. They are put first in BARRA.commands, so that with the same score they come before «Save panel layout».
(() => {
  const W = /** @type {any} */ (window);
  const svg = (/** @type {string} */ d) => `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${d}</svg>`;
  const inData = () => BARRA.isDataView() && E.panels.length > 0;
  /** The active panel, else the first one with a drawn chart. */
  const panel = () => { const a = E.active; return a && a._a && E.panels.includes(a) ? a : E.panels.find((/** @type {any} */ p) => p._a && p.el) || null; };
  /** The Download menu of the panel (picture, figure, Excel, CSV), at the top right corner of the panel. */
  function saveMenu() {
    const p = panel(); if (!p) return;
    const r = p.el.getBoundingClientRect();
    p.el.scrollIntoView({ block: "nearest" });
    dlMenu(p, /** @type {any} */ ({ preventDefault() {}, stopPropagation() {}, clientX: r.right - 8, clientY: Math.max(8, p.el.getBoundingClientRect().top + 32), kbd: true }));
  }
  /** Two files: both are shown in the charts. More files: the chooser of the chart opens, to tick the ones to compare. */
  function compare() {
    const fs = tabFiles();
    if (fs.length === 2) { setVisOf(fs, true); return; }
    const b = panel()?.el.querySelector('[data-o="fpop"]');
    if (b) fileMenu(b); else BARRA.show("file");
  }
  // a command that the open files cannot run stays in the list, grey, with this reason
  NEEDS.T.two = ["why.two", () => tabFiles().length > 1];
  NEEDS.T.chart = ["why.chart", () => !!panel()];
  const about = () => /** @type {HTMLElement | null} */ (document.querySelector("button.hq[data-help=header]"));
  BARRA.commands.unshift(
    { id: "help", bar: false, group: "app", ic: () => svg('<circle cx="8" cy="8" r="6"/><path d="M6.2 6.3a1.9 1.9 0 1 1 2.6 1.8c-.6.2-.8.6-.8 1.2M8 11.6v.1"/>'), visible: () => !!about(), run: () => about()?.click() },
    { id: "keys", bar: false, group: "app", ic: () => svg('<rect x="1.8" y="4" width="12.4" height="8" rx="1.4"/><path d="M4.5 6.7h.1M8 6.7h.1M11.5 6.7h.1M5.5 9.5h5"/>'), run: () => W.SCORCIATOIE?.apri() },
    { id: "savechart", bar: false, group: "graphs", needs: "chart", ic: () => AZIONI_ICONE.svg("save"), visible: inData, run: saveMenu },
    { id: "compare", bar: false, group: "graphs", needs: "two", ic: () => svg('<path d="M2 12c2-8 3-8 5 0"/><path d="M6 12c2-6 4-6 7 0" stroke-dasharray="2 1.6"/>'), visible: inData, run: compare }
  );
})();
