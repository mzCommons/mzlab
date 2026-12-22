// @ts-strict
// Opening a panel as one undoable step (commands.js / history.js); used by the buttons and dialogs that add panels. Classic script, loaded after pannelli.js.
/** A panel the student opened (a button, a double click, the XIC window): one undo step that closes it again and a redo that opens it as it was then. @param {any} p */
function openWithUndo(p) {
  if (!HISTORY || !p) return p;
  // the id, not the panel: a closed one must not live as long as the stack
  let id = p.id, snapshot = "", rel = /** @type {any} */ ({});
  const after = () => { relayout(); fitHost(); uiSave(); if (tabFiles("ms2").length) renderFileList(); };
  HISTORY.opened({ what: ptitleP(p) || I18N.t("history.panel"), tab: p.tab, data: JSON.stringify(panelRec(p)),
    follows: (/** @type {any} */ v, /** @type {any} */ n) => { if (v.id === id) id = n.id; },
    undo: () => {
      const cur = E.panels.find(x => x.id === id); if (!cur) return;
      snapshot = JSON.stringify(panelRec(cur)); rel = { link: cur.link, src: cur.src, dda: cur.dda, dock: cur.dock, duo: cur.duo };
      closePanel(cur); after();
    },
    redo: () => {
      if (!snapshot) return;
      const q = reopenPanel(JSON.parse(snapshot));
      for (const k of /** @type {const} */ (["link", "src", "dda", "dock", "duo"])) q[k] = rel[k] != null && E.panels.some(x => x.id === rel[k]) ? rel[k] : null;
      HISTORY.follow({ id }, q); id = q.id; after(); ctl(q); redrawAll();
    } });
  return p;
}

// the title of a panel is one undoable action (commands.js)
COMMANDS.handler("panel.rename", { read: p => JSON.stringify(p.title ?? null), apply: (p, snap) => { p.title = JSON.parse(snap); ctl(p); } });
// the traces of an XIC panel (add, remove, label, window, unit) are one undoable action (commands.js); the split into panels is not (it creates panels)
COMMANDS.handler("xic.traces", {
  read: p => JSON.stringify([p.traces, p._xu ?? null, p.ints]),
  apply: (p, snap) => { const [t, u, i] = JSON.parse(snap); p.traces = t; p._xu = u; p.ints = i; p.isel = null; ctl(p); },
});
// keyboard of the double-click actions: F2 or Enter on a panel title or a legend trace renames it, Enter on a row of the map table opens its spectrum (as a double click).
// The map table is one tab stop: the arrows, Home and End move between its rows (roving tabindex).
{ const ROVE = { ArrowDown: 1, ArrowUp: -1, Home: -1e9, End: 1e9 };
document.addEventListener("keydown", e => {
  const t = /** @type {HTMLElement} */ (e.target), ren = t.matches && t.matches(".pnl .ttl, .pnl .leg [data-t]"), row = !ren && t.matches && t.matches(".mztab tbody tr[data-i]");
  if (row && e.key in ROVE) {
    const all = [.../** @type {HTMLElement} */ (t.parentElement).querySelectorAll("tr[data-i]")], to = /** @type {HTMLElement} */ (all[Math.max(0, Math.min(all.length - 1, all.indexOf(t) + ROVE[/** @type {keyof typeof ROVE} */ (e.key)]))]);
    e.preventDefault(); t.tabIndex = -1; to.tabIndex = 0; to.focus(); return;
  }
  if (!(ren && (e.key === "F2" || e.key === "Enter")) && !(row && e.key === "Enter")) return;
  e.preventDefault(); if (row) t.click(); t.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, view: window, detail: 2 }));
});
}
