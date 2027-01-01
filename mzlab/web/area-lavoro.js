// @ts-check
// Work area of the Dati view, decided from the state: the panels (a file shown or a panel open) or ONE page, the drop area with the sample table under it
// (files being read keep their progress in the side list). That page is the landing (first visit, all files removed, every panel closed) or «+» / «Sample table»
// (S.adding); «Sample table» only scrolls to the table, «Back» (shell.js) leaves the page and gives back the scroll (and Flow, if it was opened from there).
// Called by applyView, renderFiles and upload (shell.js) and by every refit of the panels (syncWorkEmpty, lista-file.js).
"use strict";

// Below 900 px the toggle of the side panel (#sb-toggle, barra.js) is the way to the file list: it says «Files (N)», N = rows of the sample table.
// paint() returns true when it wrote that label; false leaves barra.js to write the usual one. The button has no aria-label: its name is whichever of these texts shows (WCAG 2.5.3 Label in Name).
const SHEETLBL = {
  paint(/** @type {HTMLElement} */ tg, /** @type {HTMLElement} */ tl, /** @type {boolean} */ narrow) {
    tg.dataset.lbl = "1";      // from now on .tl holds the label (app.css shows .tln before)
    tg.style.minInlineSize = narrow ? "10em" : "";      // «Files (N)» (Data) and «Hide/Show panels» (Drawing) differ in width: the button, and the tabs after it, stay put between the two views
    if (!narrow || S.view === "draw") { delete tg.dataset.sheet; return false; }
    // the list is closed at this width: the button tells how far the first files have got
    const busy = !S.sess && typeof PROGRESSO !== "undefined" && PROGRESSO.busy();
    const txt = busy ? I18N.t("cmd.panel.filesBusy", { pc: PROGRESSO.state().pc }) : I18N.t("cmd.panel.files", { n: ST.files.length });
    delete tl.dataset.i18n; tl.textContent = txt; tg.dataset.sheet = "1";
    return true;
  },
  refresh() { const tg = document.getElementById("sb-toggle"), tl = tg && tg.querySelector(".tl"); if (tg && tl) this.paint(tg, /** @type {HTMLElement} */ (tl), window.innerWidth < 900); }
};
// a turn of the tablet or a resize across 900 px: the label (and the minimum width) of the toggle follow at once, not at the next view change
if (typeof matchMedia === "function") matchMedia("(max-width:899.98px)").addEventListener("change", () => SHEETLBL.refresh());
if (typeof PROGRESSO !== "undefined") PROGRESSO.subscribe(() => { if (!S.sess) SHEETLBL.refresh(); });
const workQ = (/** @type {string} */ s) => /** @type {HTMLElement & { disabled: boolean }} */ (document.querySelector(s));
// every panel was closed with the X of the toolbar: the files stay ticked but the landing shows until a panel or a file is opened again
let closedAll = false;
/** @returns {"opening" | "add" | "panels" | "landing"} */
function workState() {
  if (S.opening) return "opening";
  const fs = typeof E !== "undefined" ? E.files : [];
  // Keep the add request through Undo, but hide the empty table while every file is pending removal.
  if (S.sess && S.adding) return fs.some((/** @type {FileAperto} */ f) => !f.gone) || workRows(fs) ? "add" : "landing";
  const built = E.panels.some((/** @type {Pannello} */ p) => p.el);
  if (built) closedAll = false;
  if (built && E.panels.some((/** @type {Pannello} */ p) => p._pre)) return "panels";      // the provisional TIC of a first loading, before the session (tic-provvisorio.js)
  if (S.sess && (built || (!closedAll && fs.some((/** @type {FileAperto} */ f) => f.vis && !f.gone)))) return "panels";
  return "landing";
}
// rows of the sample table that are not removed files (a removed file keeps its row unticked until its notice closes: all removed = the landing)
function workRows(/** @type {FileAperto[]} */ fs) {
  const src = (/** @type {FileAperto} */ f) => String(f.file).split("#")[0];
  const gone = new Set(fs.filter(f => f.gone).map(src)), open = new Set(fs.filter(f => !f.gone && !f._pre).map(src));
  return ST.files.some((/** @type {FileRiga} */ r) => open.has(r.name) || !gone.has(r.name));
}

// the data buttons of the toolbar wait for an open file (the calculators of the header never do); the file arrows and menu are then renderNav's
const TOOLS_OFF = ["#np-chrom", "#np-spec", "#np-map", "#np-mrm", "#np-closeall", "#np-method"], NAV_OFF = ["#fprev", "#fsel", "#fnext"];
let _workSig = "";
/** Shows the part of the work area that the state asks for; nothing is written when nothing changed (`force` writes anyway). */
function syncLeaf(/** @type {boolean} */ show) {
  const w = /** @type {any} */ (window);
  const hint = workQ("#fl-hint");
  const visible = show && typeof uipOpeningAnimation !== "undefined" && uipOpeningAnimation;
  if (hint.hidden === visible) hint.hidden = !visible;
  if (!visible) { w.LEAFWIND?.pause(); return; }
  if (!w.qqReady || typeof loadScript !== "function") return;
  loadScript("m:leaf-wind.js").then(() => { if (!hint.hidden) w.LEAFWIND?.sync(); }).catch(() => { workQ("#fl-hint").classList.add("rest"); });
}

let openedData = NOMI.get("opening.imported") === "1";
function syncWork(/** @type {boolean} */ force = false) {
  SHEETLBL.refresh();
  const w = workState(), ws = workQ("#v-workspace"), up = UPBUSY > 0 || OPENNOW.busy() > 0;
  const none = typeof E === "undefined" || !E.files.some((/** @type {FileAperto} */ f) => !f.gone && !f._pre), tab = up || !none, sig = [w, none, up, !!S.sess, tab, workRows(typeof E !== "undefined" ? E.files : [])].join();
  // the card of the manual integrations follows the state written here (integrazioni-manuali.js); the provisional TIC of a first loading too (tic-provvisorio.js)
  const simtab = () => { /** @type {any} */ (window).MANINT?.sync(); /** @type {any} */ (window).TICPROV?.sync(); };
  if (sig === _workSig && !force) { simtab(); syncLeaf(none && !up); return; }
  const was = ws.dataset.work;
  _workSig = sig; ws.dataset.work = w;
  // the landing forgets «Sample table»; once empty it waits again for the first file to be shown
  // Reading starts in the side list. Keep the full drop surface until the first panel opens,
  // unless the sample table is already on screen or the user explicitly asks for it.
  const table = workQ("#wtable"), rows = workRows(typeof E !== "undefined" ? E.files : []);
  const land = w === "landing" && rows && (!up || !table.hidden || was !== "landing");
  workQ("#wdata").hidden = w === "panels" || w === "opening";
  // «Back to work!» waits for a file to go back to, and for the reading to end (it would push the drop area down while the files load)
  workQ("#backwork").hidden = !(S.sess && !none && !up && (w === "add" || w === "landing"));
  workQ("#start").hidden = !(w === "landing" || w === "add");
  table.hidden = !(w === "add" || land);
  // never inert, never a toggle: it shows whenever the table has rows and only brings the table into view (see below)
  const sb = workQ("#samptab"); sb.hidden = !tab; sb.removeAttribute("aria-pressed"); sb.disabled = false;
  if (!openedData && !none && !up && S.sess) {
    openedData = true;
    if (workQ("#demobtn").getAttribute("aria-expanded") === "true") workQ("#demobtn").click();
    NOMI.set("opening.imported", "1");
  }
  if (typeof placeOpeningOptions === "function") placeOpeningOptions();
  // the add buttons scroll sideways in a narrow window: with every button disabled the strip has no stop of its own, so the keyboard reaches it directly (axe scrollable-region-focusable)
  const ga = workQ("#g-add"); if (none) ga.tabIndex = 0; else ga.removeAttribute("tabindex");
  TOOLS_OFF.forEach(q => { const b = workQ(q); b.disabled = none; b.setAttribute("aria-disabled", String(none || !!b.dataset.why)); });      // data-why: the files cannot fill it (explore.js toolbar)
  NAV_OFF.forEach(q => { const b = workQ(q); if (none) b.disabled = true; b.setAttribute("aria-disabled", String(b.disabled)); });
  // the empty side list shows a plain hint (it still takes a drop: the page-wide overlay of drop-ovunque.js shows while a drag is over the window)
  syncLeaf(none && !up);
  // the content fades in once in place of the landing (opacity only, transizioni.css)
  // the class leaves when the fade ends (a long task on a slow machine must not remove it before the first frame, or the fade never starts); the timer is only the fallback
  if ((was === "landing" || was === "add") && w === "panels") {
    const v = workQ("#v-data");
    // A busy frame can deliver the first end before its siblings' start events.
    // Keep their animation styles until the browser has dispatched the entire batch.
    let finished = false;
    const done = () => {
      if (finished) return;
      finished = true;
      v.removeEventListener("animationend", end);
      endReveal(v);
    };
    const end = (/** @type {AnimationEvent} */ e) => {
      if (e.animationName === "tr-fade" && e.target instanceof Element &&
          e.target.matches("#dpanels,#tools,#sb-panels")) FRAME.next(done);
    };
    v.classList.add("opn-rev");
    v.addEventListener("animationend", end);
    FRAME.next(() => setTimeout(done, 2000));
  }
  // the side panel takes the width of the names once a file is shown (barra.js)
  if (was !== w && window.BARRA) BARRA.fitNames();
  simtab();
}

/** The X of the toolbar closed every panel (pannelli.js): the landing takes the work area; `false` gives it back to the panels. */
function workClosedAll(/** @type {boolean} */ on = true) { closedAll = on; syncWork(); }
// a click on a file row after the X: the file's panel comes back (a click on its tick box goes through setVisOf, which builds the layout)
workQ("#flst").addEventListener("click", (/** @type {MouseEvent} */ e) => {
  const t = /** @type {HTMLElement} */ (e.target), nm = closedAll && t.closest(".fl:not(.up):not(.pr)") ? t.closest(".fl")?.querySelector(".nm") : null;
  if (!nm) return;
  closedAll = false;
  if (!t.closest("input")) queueMicrotask(() => { if (!E.panels.some((/** @type {Pannello} */ p) => p.el)) soloFile(E.files[+((/** @type {HTMLElement} */ (nm)).dataset.k || 0)]); });
}, true);
// Back hides the focused heading or button. Wait for the panels and their saved scroll position before returning focus.
let tableOpener = /** @type {HTMLElement | null} */ (null);
document.addEventListener("stato:cambiato", (/** @type {any} */ e) => {
  if (!tableOpener || e.detail.aggiunta !== false) return;
  const opener = tableOpener;
  tableOpener = null;
  if (e.detail.motivo === "back-to-work") queueMicrotask(() => {
    const current = document.activeElement;
    if (S.view !== "data" || (current !== document.body && !workQ("#wdata").contains(current))) return;
    // On narrow screens the side panel closed when the table opened.
    opener.focus({ preventScroll: true });
    if (document.activeElement !== opener) workQ("#sb-toggle").focus({ preventScroll: true });
  });
});
// «Sample table» of the side panel: the drop area and the table are one page. From the panels the button opens that page (the scroll of the panels is kept for «Back to work!»);
// on the page it only scrolls the table under the header (smooth, instant with reduced motion) and puts the focus on its heading: nothing is re-rendered or switched.
// `opened`: «+» has just opened the page from the panels (its state is already "add", so it cannot be read here).
function tableToView(opened = false) {
  const t = workQ("#wtable"), h = /** @type {HTMLElement | null} */ (t.querySelector(".samphead b")) || t;
  if (window.innerWidth < 900 && window.BARRA) BARRA.close(false);
  // from the panels the page is new: it is drawn already at the table (instant), a smooth scroll there would move the whole page up just after it appears
  if (t.hidden && workState() === "landing") {
    t.hidden = false;
    if (typeof placeOpeningOptions === "function") placeOpeningOptions();
  }
  const fresh = opened || (S.sess && workState() === "panels");
  if (fresh) tableOpener = _fromFlow === null ? workQ(opened ? "#addf" : "#samptab") : null;
  if (fresh && !opened) { STATO.aggiunta(true, "sample-table"); applyView(); }
  if (fresh) window.scrollTo(0, 0);
  h.tabIndex = -1;
  t.scrollIntoView({ behavior: fresh ? "auto" : FRAME.behavior(), block: "start" });
  h.focus({ preventScroll: true });
}
// The page opened from Flow gives Flow back: the page that adds files lives in Data, so the view and scroll to return to are kept until it is left.
let _fromFlow = /** @type {number | null} */ (null);
function leaveFlow() {
  if (S.view !== "flow") return;
  const y = window.scrollY;
  setView("data");
  _fromFlow = y;
}
document.addEventListener("stato:cambiato", (/** @type {any} */ e) => {
  const d = e.detail, y = _fromFlow;
  if (y === null) return;
  if (d.motivo === "back-to-work") queueMicrotask(() => { setView("flow"); window.scrollTo(0, y); });      // after backToWork (shell.js) has put Data back
  else if (d.vista && d.vista !== "data") { _fromFlow = null; if (S.adding) STATO.aggiunta(false, "left-page"); return; }      // a tab or the browser's Back: the visit is over
  else if (d.aggiunta !== false) return;
  _fromFlow = null;
});
workQ("#samptab").onclick = () => { leaveFlow(); tableToView(); };
// «+» opens the same page the same way: one path, so both land at the same height, in the same turn as the click; the list of the methods comes after
workQ("#addf").onclick = async () => {
  leaveFlow();      // the page that adds files is in Data
  if (!S.sess) { workQ("#drop").click(); return; }
  const fresh = workState() === "panels";
  STATO.aggiunta(true, "add-files"); applyView(); tableToView(fresh);
  try { const d = await J("api/state"); if (d.methods) { ST.methods = d.methods; renderMethods(); } } catch (_) { /* the list stays as it was */ }
};
// a click on a file (side list or name in the table) leaves the one page for the panels: the file's own handler shows it, the state follows
const leavePage = (/** @type {MouseEvent} */ e) => {
  if (!S.adding || !S.sess || !/** @type {HTMLElement} */ (e.target).closest(".fl:not(.up):not(.pr), [data-open]")) return;
  STATO.aggiunta(false, "open-file"); queueMicrotask(() => applyView());
};
workQ("#flst").addEventListener("click", leavePage, true);
workQ("#flist").addEventListener("click", leavePage, true);

// the provisional TIC (tic-provvisorio.js) is loaded at the first scan table with its TIC, not at start-up; the events of the wait are handed over
{ /** @type {any[] | null} */ let q = null;
  addEventListener("mzlab-index", (/** @type {any} */ e) => { const d = e && e.detail, W = /** @type {any} */ (window); if (W.TICPROV || !(d && (q || d.early_tic))) return;
    if (q) { q.push(d); return; }
    q = [d]; loadScript("m:tic-provvisorio.js").then(() => { W.TICPROV.feed(q); q = null; }, () => { q = null; }); }); }
