// @ts-strict
// @ts-noany
"use strict";
// Toolbar of the header (#stbar) and drawer ("cassetto") of the Dati view, LR and HR.
// One list of commands (CMD): the toolbar, its menus and the command palette are all built from it, so a new
// button is added in ONE place (id, i18n keys cmd.<id>.lab / .name / .tip, icon, run, visible).
// Side panel (#dfiles): hidden, or docked at full height to the left or right edge; the workspace (#v-workspace) always shrinks to the
// space left, never sits under it. Always-visible header button #sb-toggle (and Ctrl/Cmd+B) shows/hides it; a tool button shows the panel
// on that tool and a second click hides it. Below SHEET px it is a sheet that replaces the workspace. Width is draggable (splitter
// #sidebar-resize-handle, arrows, double click = default); side is left or right (drag the header to the other half of the window, or Alt+Shift+Left/Right).
// State: localStorage qqq.bar.lr / qqq.bar.hr ({tab, open, w, last}), side shared in qqq.bar.side.

const BARRA = (() => {
  const K_LR = NOMI.KEY("bar.lr");
  const K_HR = NOMI.KEY("bar.hr");
  const K_SIDE = NOMI.KEY("bar.side");
  const HR_PANELS = ["hdr", "lst", "alb", "gra", "cmp", "iso", "idn", "disp"];
  const LR_PANELS = ["hdr", "lst"];      // scan header and scan list also open low-resolution files: their scans carry the method, event and trailer text too
  const scanFiles = () => typeof E !== "undefined" && E.files.some((/** @type {FileAperto} */ f) => f && !f.gone && f.vis !== false && !!ESP.voce(f.kind)?.spettri);
  const MIN_W = 280, MAX_W = 560;
  const SHEET = 900;                // below this width the panel is a sheet that replaces the workspace
  const AUTO_W = 1100;              // below this width the panel hides by itself (the first thing to go, before the charts); a tool button brings it back
  const MAIN = new Set(["file", "libraries", "idn"]);
  const LEVELS = ["all", "main", "none"];
  const HYST = 8;                   // px of slack before labels return
  const LIBRARIES = ["libs", "lists"];      // the sections of the one Libraries window: their commands have no button of their own
  const OLD_IDS = /** @type {Record<string, string>} */ ({ labcont: "lists" });      // the laboratory list is a section of the one Contaminants window: the old command id still opens it

  let _tab = "file", _dataTab = "";
  let _prev = "";                   // the tool shown before the current one while the panel stayed open: a second click on the current one goes back to it
  let _sub = "adducts";             // the tab of the Adducts & losses page ("adducts" | "losses"): the last one used is remembered
  const SUBS = ["adducts", "losses"];
  let _open = false;
  let _lastView = "";          // the page of the last applyLayout: a change of page never animates the work area
  let _away = /** @type {{ open: boolean, top: number } | null} */ (null);       // state of the side panel when the student left Dati (Disegno, loading)
  let _restore = false;             // hidden by the narrow window, not by the user: it comes back when the window widens
  let _forced = false;              // opened explicitly on the landing or in a narrow workspace
  let _side = "left", _w = 260;
  // false = the width follows the longest file name (never wider than the default); true = set by hand
  let _wUser = false, _appliedW = 0, _namesW = 0, /** @type {{ tab: string, w: number, vw: number } | null} */ _hold = null;      // _hold: the width under the first file of a loading: its name never moves the plots already on screen; until the window changes width or «+» asks for more files
  // The empty landing can dock Files from 820 px. After import the chart workspace needs 900 px.
  let _seen = false, /** @type {boolean | undefined} */ _landOpen;
  let /** @type {Record<string, string>} */ _last = { scan: "hdr", form: "cmp" };
  let /** @type {string | null} */ _mode = null;
  let _mounted = false;
  let /** @type {HTMLElement | null} */ _opener = null;
  let /** @type {Element | null} */ _before = null;
  const _dropped = new Map();
  /** @type {Record<"collapse" | "science", (bar: HTMLElement, dropped: Map<string, string>) => boolean> | undefined} */
  let grouping;
  let _compact = false, _lvl = "none";
  let _fitRaf = 0;
  const _fitStats = { n: 0, last: 0, max: 0 };

  const Q1 = (/** @type {string} */ s) => /** @type {HTMLElement | null} */ (document.querySelector(s));
  /** @param {string} k @param {Bag} [p] */
  const t = (k, p) => (typeof I18N !== "undefined" ? I18N.t(k, p) : k);
  /** the Libraries tab of a low-resolution file: only for GC-MS (EI), whose scans are searched with no precursor (ident-ei.js) */
  const eiFiles = () => !!(/** @type {any} */ (window).EI_FILES?.any());
  const isHrMode = () => !!(window.HR && typeof BANCO !== "undefined" && BANCO.on());
  const storageKey = () => (isHrMode() ? K_HR : K_LR);
  const defaultW = () => (isHrMode() || _tab === "idn" ? 340 : MIN_W);      // the candidates and the mirror need the wide panel for a low-resolution GC-MS file too
  const inData = () => typeof S !== "undefined" && S.view === "data" && !!S.sess && !S.adding;
  // the side panel and its toolbar button have their place also while the files are being opened (skeleton, no session yet: nothing moves when the session arrives) and while «+» shows the drop area (S.adding)
  const inFlow = () => typeof S !== "undefined" && S.view === "flow", /* Flow keeps the list of the files: the other tools read a chart, and Flow has none; the tool of Data comes back with Data */ flowTab = () => { if (inFlow() && _tab !== "file") { _dataTab = _tab; _tab = "file"; } }, dock = () => inDataOrOpening() || landing() || inFlow();
  // the groups of the bar that depend on the files (Scan, Bench, Identification) stay in place while «+» shows the drop area: «Back» moves nothing in the bar
  const inSession = () => inData() || typeof S !== "undefined" && S.view === "data" && !!S.sess && !!S.adding;
  const early = () => typeof E !== "undefined" && !!E.files[0]?._pre, /* the first file of a loading is on screen before the session (tic-provvisorio.js) */ inDataOrOpening = () => inData() || early() && S.view === "data" || typeof S !== "undefined" && S.view === "data" && (!!S.opening && !S.sess || !!S.sess && !!S.adding);
  /** A text field (or an open dialog) keeps its own keys: Alt+Shift+arrows select words there, like Ctrl/Cmd+Z undoes text. @param {EventTarget | null} t */
  const inTextField = t => !!document.querySelector("dialog[open]:not([data-page])") || !!(t instanceof Element && t.closest("input,textarea,select,[contenteditable='true'],[contenteditable='']"));
  const sheetWidth = () => landing() && (typeof S === "undefined" || !S.sess) ? 820 : SHEET;
  const narrower = (/** @type {number} */ w) => matchMedia(`(max-width: ${w - 0.02}px)`).matches, sheet = () => narrower(sheetWidth());      // not innerWidth: while a tablet turns, the old layout overflows and innerWidth gives the width of that content
  const seen = () => (_seen = typeof S !== "undefined" && !S.sess ? hold(early())
    : _seen || (typeof E !== "undefined" && E.files.some((/** @type {FileAperto} */ f) => f.vis && !f.gone)));
  const hold = (/** @type {boolean} */ on) => { _hold = on ? { tab: _tab, w: Math.max(_appliedW, defaultW()), vw: innerWidth } : null; return on; }, landing = () => (typeof S === "undefined" ? !document.documentElement.classList.contains("in-draw") : S.view === "data" && !(S.sess && S.adding)) && !seen();
  const byNames = () => typeof namesWidth === "function" && seen();                 // the landing width stays unless the names need more room (the panel never narrows by itself)
  const maxW = () => Math.max(MIN_W, Math.min(MAX_W, Math.floor(window.innerWidth / 2)));
  const effW = () => { if (_hold && (_hold.vw !== innerWidth || S.adding)) _hold = null; return Math.max(MIN_W, Math.min(maxW(), _wUser ? _w : byNames() && _hold?.tab === _tab ? _hold.w : byNames() ? Math.max(defaultW(), namesWidth(defaultW())) : defaultW())); };
  const validTab = (/** @type {string} */ id) => (["file", "addloss", "stat"].includes(id) || id === "lists" && FEATURES.lists) || (id === "qaqc" && FEATURES.qaqc) || (HR_PANELS.includes(id) && (isHrMode() || LR_PANELS.includes(id) && scanFiles() || id === "idn" && eiFiles())) ;

  // ---------------------------------------------------------------- icons
  const IC = (/** @type {string} */ d) => `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">${d}</svg>`;
  const QI = (/** @type {string} */ k) => (typeof QICON !== "undefined" ? QICON.get(k, 16).replace(/ role="img" aria-label="[^"]*"/, ' aria-hidden="true" focusable="false"') : "");
  const /** @type {Record<string, string>} */ ICONS = {
    file: IC('<path d="M3 2.5h6.5l3.5 3.5v7.5H3z"/><path d="M9.5 2.5V6H13"/>'),
    libraries: IC('<rect x="1.5" y="2.5" width="3" height="11" rx=".8"/><rect x="5.5" y="2.5" width="3" height="11" rx=".8"/><path d="m9.5 3.5 2.8-.7 2.3 10-2.8.7z"/>'),
    chemistry: IC('<path d="M5 2h6M6 2v5l-3.5 5.3a1 1 0 0 0 .9 1.7h9.2a1 1 0 0 0 .9-1.7L10 7V2M5 10h6"/>'),
    hdr: IC('<rect x="2.5" y="2.5" width="11" height="11" rx="1.5"/><path d="M5 6h6M5 8.5h6M5 11h3"/>'),
    lst: IC('<path d="M3 4h10M3 8h10M3 12h10"/><circle cx="1.6" cy="4" r=".6"/><circle cx="1.6" cy="8" r=".6"/><circle cx="1.6" cy="12" r=".6"/>'),
    fil: IC('<path d="M3.5 2.5h6l3 3v8h-9z"/><path d="M9.5 2.5v3h3"/>'),
    cmp: IC('<path d="M2 12l3-8 3 8M3.2 9h3.6"/><path d="M10 5h4M10 8h4M10 11h4"/>'),
    iso: IC('<path d="M3 13V8M6 13V4M9 13V7M12 13V10"/>'),
    idn: IC('<circle cx="7" cy="7" r="5.2"/><path d="M4.6 8.5v-2M7 8.5V4.4M9.4 8.5v-1M11 11l3.2 3.2"/>'),
    stat: IC('<path d="M2.5 13.5h11"/><path d="M4 11V8M7 11V4M10 11V6.5M13 11V9" stroke-linecap="round"/>'),
    qaqc: IC('<path d="M2.5 13.5h11"/><path d="M3.5 10l2.5-3 2.5 2 3-5"/><circle cx="11.5" cy="4" r="1" fill="currentColor"/>'),
    more: IC('<circle cx="3.5" cy="8" r="1" fill="currentColor"/><circle cx="8" cy="8" r="1" fill="currentColor"/><circle cx="12.5" cy="8" r="1" fill="currentColor"/>'),
    search: IC('<circle cx="7" cy="7" r="4.2"/><path d="M10.2 10.2L14 14"/>'),
    ext: IC('<path d="M9 2.5h4.5V7M13.5 2.5L7.5 8.5M11.5 9.5v3a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1h3"/>'),
    caret: IC('<path d="M4 6l4 4 4-4"/>'),
    panel: IC('<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M6.5 2.5v11"/><path d="M3.5 5.5H5M3.5 8H5" stroke-width="1.2"/>'),
    left: IC('<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M6.5 2.5v11"/>'),
    right: IC('<rect x="2" y="2.5" width="12" height="11" rx="1.5"/><path d="M9.5 2.5v11"/>')
  }; ICONS.gra = IC('<rect x="1.5" y="6" width="4" height="4" rx=".8"/><rect x="10.5" y="2" width="4" height="4" rx=".8"/><rect x="10.5" y="10" width="4" height="4" rx=".8"/><path d="M5.5 8h2.5V4h2.5M8 8v4h2.5"/>'); ICONS.alb = IC('<path d="M8 2v4M8 6H4v3M8 6h4v3M4 9v3M12 9v3"/>');         // alb: the precursor tree of an MSn infusion

  // ---------------------------------------------------------------- the list of commands
  // id: key of cmd.<id>.* in lang/; dom: id given to the toolbar button (kept for tests and scripts); ic: icon; panel: drawer panel the
  // button opens (its state is aria-pressed); items: ids of the commands in its menu; run: what it does; visible: when it exists; onBar: when its button is in the bar; needs: what the files must have (NEEDS, azioni.js), else grey with the reason.
  const openRef = (/** @type {string} */ id) => window.QQQRef && QQQRef.open(id), refTab = (/** @type {string} */ id, /** @type {boolean} */ data, /** @type {string} */ d) => ({ bar: false, group: "tools", visible: () => (!data || inData()) && !!window.QQQRef && QQQRef.hasTab?.(id) !== false, ic: () => IC(d), run: () => openRef(id) });      // refTab: a tool that is a tab of the reference window; `data` = it reads the open files, so it shows only over Data.
  /** @type {any[]} */
  const CMD = [
    { id: "file", ic: () => ICONS.file, panel: "file", visible: () => inDataOrOpening() || landing(), run: () => (landing() && !inData() && (!_open || _tab === "file") ? toggleDrawer() : toggle("file")) },      // empty landing: File hides its own panel but always SELECTS itself when another tool is shown
    // where the side panel exists the calculator is the top of the Adducts & losses page (no button of its own); in Disegno it is the drop-down under its button (eventi.js)
    { id: "calc", dom: "np-calc2", ic: () => QI("calc"), onBar: () => !(inDataOrOpening() || landing()), run: () => window.calcToggleFloat && window.calcToggleFloat() },
    { id: "addloss", dom: "np-addloss", ic: () => QI("ad"), panel: "addloss", run: () => toggle("addloss") },
    { id: "lists", feature: "lists", bar: false, group: "tools", dom: "np-liste", ic: () => QI("liste"), panel: "lists", run: () => toggle("lists") },
    { id: "qaqc", feature: "qaqc", dom: "np-qaqc", ic: () => ICONS.qaqc, panel: "qaqc", visible: inData, run: () => toggle("qaqc") },
    { id: "ptable", dom: "np-pt", ic: () => QI("pt"), run: () => openRef("pt") },
    // HR only (after a separator): two menus and one direct button
    { id: "scan", hr: true, lr: () => scanFiles(), items: ["hdr", "lst", "alb", "gra"], ic: () => ICONS[_last.scan] },
    { id: "form", hr: true, items: ["cmp", "iso", "pep", "psea", "prot", "pdia"], ic: () => ICONS[_last.form] },
    { id: "idn", hr: true, lr: eiFiles, whyHr: "why.hrEi", ic: () => ICONS.idn, panel: "idn", run: () => toggle("idn") },
    // items of the HR menus (panels of the drawer, bodies in banco.js)
    { id: "hdr", item: "scan", lr: () => scanFiles(), ic: () => ICONS.hdr, panel: "hdr", run: () => pick("scan", "hdr") },
    { id: "lst", item: "scan", lr: () => scanFiles(), ic: () => ICONS.lst, panel: "lst", run: () => pick("scan", "lst") },
    { id: "fil", bar: false, group: "hr", hrOnly: true, visible: inData, ic: () => ICONS.fil, run: () => clickEl("#np-method") },      // palette only: the file and instrument section lives in the Method window
    { id: "alb", item: "scan", hrOnly: true, ic: () => ICONS.alb, panel: "alb", needs: "msn", run: () => pick("scan", "alb") },
    { id: "gra", item: "scan", hrOnly: true, ic: () => ICONS.gra, panel: "gra", needs: "infOne", run: () => pick("scan", "gra") },
    { id: "cmp", item: "form", ic: () => ICONS.cmp, panel: "cmp", run: () => pick("form", "cmp") },
    // lr: without high-resolution data the palette command still opens the isotope form, as a small window on a spectrum (the other Bench tools stay out)
    { id: "iso", item: "form", lr: () => !!isoSpec(), ic: () => ICONS.iso, panel: "iso", run: () => { const p = isoSpec(); if (isHrMode() || !p) pick("form", "iso"); else /** @type {any} */ (window).isoAsk(p); } },
    { id: "pep", ...refTab("pep", false, '<circle cx="3" cy="10.5" r="1.7"/><circle cx="8" cy="5.5" r="1.7"/><circle cx="13" cy="10.5" r="1.7"/><path d="m4.2 9.3 2.6-2.6M9.2 6.7l2.6 2.6"/>') },   { id: "ppan", ...refTab("ppan", false, '<path d="M2 13.5h12M3 11.5c1.6 0 1.6-7 3.2-7s1.6 7 3.2 7"/><path d="M7.6 11.5c1.6 0 1.6-4.5 3.2-4.5s1.6 4.5 3.2 4.5" stroke-dasharray="1.6 1.4"/>') }, { id: "psea", ...refTab("psea", true, '<circle cx="7" cy="7" r="4.5"/><path d="m10.4 10.4 3.1 3.1M5 8l2-2 2 2"/>') }, { id: "prot", ...refTab("prot", true, '<path d="M2 13.5h12M4 11.5v-4M8 11.5v-8M12 11.5v-5"/><circle cx="8" cy="2.6" r="1"/>') }, { id: "pdia", ...refTab("pdia", true, '<path d="M2 13.5h12M2.5 3v7.5M6.2 3v7.5M9.8 3v7.5M13.5 3v7.5"/><path d="M6.2 10.5c1 0 1-5 1.8-5s.8 5 1.8 5"/>') },
    // display options of a chart (right click on a chromatogram or a spectrum): only in the palette, the panel is in the drawer
    { id: "disp", bar: false, group: "graphs", panel: "disp", hrOnly: true, visible: inData, ic: () => IC('<path d="M2.5 4h6M11.5 4h2M2.5 8h2M7.5 8h6M2.5 12h8M13 12h.5"/><circle cx="10" cy="4" r="1.5"/><circle cx="6" cy="8" r="1.5"/><circle cx="12" cy="12" r="1.5"/>'), run: () => window.DISP && DISP.open() },
    // smoothing of the active chromatogram: also a button in its header, here for when the header has put it in the «⋯» menu
    { id: "smooth", bar: false, group: "graphs", visible: inData, ic: () => IC('<path d="M2 11c2.5 0 3-6 6-6s3.5 6 6 6"/>'),
      run: () => { const q = E.active; if (q && E.panels.includes(q) && ["chrom", "xic", "mrm"].includes(q.type)) { pushFields(q, "history.smooth"); q.smooth = !q.smooth; ctl(q); draw(q); uiSave(); } else nearMsg(I18N.t("cmd.smooth.none")); } },
    // command palette (also reachable from the 🔍 button and Ctrl/⌘ K)
    { id: "search", bar: "end", dom: "tb-search", group: "app", ic: () => ICONS.search, run: () => { loadScript("paletta.js").then(() => PALETTE.open()); } },
    // commands that live elsewhere on the page: found by the palette, never in the bar (group: where they are)
    { id: "method", bar: false, group: "graphs", ic: () => IC('<rect x="3" y="2.5" width="10" height="11.5" rx="1.6"/><path d="M6 6h4M6 9h4M6 12h2"/>'), visible: inData, run: () => clickEl("#np-method") },
    { id: "subref", bar: false, group: "graphs", ic: () => IC('<path d="M2 11c2 0 2-6 4-6s2 6 4 6 2-3 4-3"/><path d="M2 13.5h12" stroke-dasharray="2 2"/>'), visible: () => inData() && window.SUBREF && tabFiles().length > 1, run: () => window.SUBREF && SUBREF.toggle() },
    { id: "gradient", bar: false, group: "graphs", ic: () => AZIONI_ICONE.svg("ramp"), needs: "grad", visible: inData, run: () => { const p = lineHere((/** @type {Bag} */ q) => window.GRADIENTE && GRADIENTE.have(q)); if (p) { COMMANDS.run("spec.display", p, () => { p.overlay = p.overlay === "grad" ? null : "grad"; }); draw(p); uiSave(); } } },
    { id: "pressure", bar: false, group: "graphs", ic: () => AZIONI_ICONE.svg("gauge"), needs: "press", visible: inData, run: () => { const p = lineHere((/** @type {Bag} */ q) => window.GRADIENTE && GRADIENTE.pressHave(q) && !isAnalog(q.kind)); if (p) { COMMANDS.run("spec.display", p, () => { p.overlay = p.overlay === "press" ? null : "press"; }); draw(p); uiSave(); } } },
    { id: "marker", bar: false, group: "graphs", ic: () => AZIONI_ICONE.svg("flag"), visible: () => inData() && isHrMode() && !!specHere((/** @type {Bag} */ a) => a.markN != null), run: () => { const p = specHere((/** @type {Bag} */ a) => a.markN != null); if (p) { COMMANDS.run("spec.display", p, () => { p.mk = markNext(p); }); draw(p); uiSave(); } } },
    { id: "nocont", bar: false, group: "graphs", ic: () => AZIONI_ICONE.svg("filter"), visible: () => inData() && isHrMode() && !!specHere((/** @type {Bag} */ a) => a.hrp), run: () => { const p = specHere((/** @type {Bag} */ a) => a.hrp); if (p) { COMMANDS.run("spec.display", p, () => { p.noCont = !p.noCont; }); draw(p); uiSave(); } } },
    { id: "openms2", bar: false, group: "graphs", ic: () => AZIONI_ICONE.svg("ms2"), visible: () => inData() && isHrMode() && !!lastMs2(), run: () => { const q = lastMs2(); if (q) DDA.openMs2(q.p, q.j); } },
    { id: "report", azione: "app.esporta", bar: false, group: "app", ic: () => AZIONI_ICONE.svg("save"), visible: inData, run: () => window.RAPPORTO && RAPPORTO.export("html") },
    { id: "settings", bar: false, group: "app", ic: () => IC('<circle cx="8" cy="8" r="2.2"/><path d="M8 1.8v1.7M8 12.5v1.7M1.8 8h1.7M12.5 8h1.7M3.6 3.6l1.2 1.2M11.2 11.2l1.2 1.2M12.4 3.6l-1.2 1.2M4.8 11.2l-1.2 1.2"/>'), run: () => clickEl("#np-set") },
    { id: "chrom", bar: false, group: "graphs", ic: () => IC('<path d="M2 12l3-6 2.5 3 2-5 2.5 8"/>'), needs: "chrom", visible: () => inData() && addable("chrom"), run: () => clickEl(addSel("chrom")) },
    { id: "spec", bar: false, group: "graphs", ic: () => IC('<path d="M3 13V8M6 13V4M9 13V9M12 13V6"/>'), needs: "scans", visible: () => inData() && addable("spec"), run: () => clickEl(addSel("spec")) },
    { id: "map", bar: false, group: "graphs", ic: () => IC('<rect x="2.5" y="2.5" width="11" height="11" rx="1.4"/><path d="M2.5 8h11M8 2.5v11"/>'), needs: "full", visible: () => inData() && addable("map"), run: () => clickEl(addSel("map")) },
    { id: "xic", bar: false, group: "graphs", ic: () => IC('<path d="M2 13h12"/><path d="M3 12c2-7 3-7 5 0s3 3 5-3"/>'), azione: "data.xic", needs: "scans", visible: inData, run: () => AZIONI.run("data.xic", { view: "data", p: E.active }) },
    { id: "mrm", bar: false, group: "graphs", ic: () => IC('<path d="M2 13h12M4 13V9M7 13V4M10 13V7"/>'), needs: "mrm", visible: () => inData() && shown("#np-mrm"), run: () => clickEl("#np-mrm") },
    { id: "closeall", bar: false, group: "graphs", ic: () => IC('<rect x="4.5" y="4.5" width="9" height="9" rx="1.3"/><path d="M11.5 2.5h-7a2 2 0 0 0-2 2v7M7.4 7.4l3.2 3.2M10.6 7.4l-3.2 3.2"/>'), visible: inData, run: () => clickEl("#np-closeall") },
    { id: "sideL", bar: false, group: "panel", ic: () => ICONS.left, visible: inData, run: () => setSide("left") },
    { id: "sideR", bar: false, group: "panel", ic: () => ICONS.right, visible: inData, run: () => setSide("right") },
    { id: "panel", bar: false, group: "panel", ic: () => ICONS.panel, visible: inData, run: () => toggleDrawer() },
    // search: true = found only by the search (palette, Ctrl/⌘ K): never a button of the bar, never in the bar; link: true = external links, kept out of Search
    { id: "stat", search: true, group: "tools", ic: () => ICONS.stat, panel: "stat", visible: inData, run: () => toggle("stat") },
    { id: "libs", bar: false, group: "tools", ic: () => ICONS.libraries, run: () => window.LIB && LIB.open() },      // load, download and manage the spectral libraries: any file, or none
    { id: "pubchem", bar: false, link: true, ic: () => ICONS.ext, run: () => window.open("https://pubchem.ncbi.nlm.nih.gov/", "_blank", "noopener") },
    { id: "bio", bar: false, link: true, ic: () => ICONS.ext, run: () => window.openBT && window.openBT() }
  ];
  // the commands of the 2D map (the list lives in mappa.js, one for the menu, the bar on the map and here) and the arrangement ones: only in the palette; added once, by BARRA.late() when mappa.js / arrange.js load after this file (first paint)
  const lateCmds = () => {
    const addCmd = (/** @type {any} */ c) => { if (!CMD.some(x => x.id === c.id)) CMD.push(c); };
    (/** @type {any} */ (window).DRAW_CMDS || []).forEach((/** @type {any} */ c) => addCmd({ ...c, ic: () => IC(c.icon) }));      // Draw (disegno-riquadri.js): the cards of its Editor menu
    ["layoutsave", "layoutapply"].forEach(id => addCmd({ id, bar: false, group: "graphs", ic: () => IC('<rect x="2.5" y="2.5" width="11" height="11" rx="1.4"/><path d="M2.5 7h11M7 7v6.5"/>'), visible: inData, run: () => loadScript("m:view-layout.js").then(() => /** @type {any} */ (window).VIEWLAYOUT[id === "layoutsave" ? "save" : "open"]()) }));    // Save / Apply panel layout (view-layout.js)
    if (window.MAPPA) MAPPA.CMDS.filter((/** @type {Bag} */ c) => c.views.includes("map")).forEach((/** @type {Bag} */ c) => addCmd({ id: c.id, bar: false, group: "graphs", ic: () => MAPPA.SV(MAPPA.ICO[c.ic]), visible: () => inData() && MAPPA.paletteOk(c), run: () => MAPPA.paletteRun(c.id) }));
    // the arrangement of the panel in use (actions disp.* of actions/1, registered by arrange.js): only in the palette, for the active panel when the action applies to it
    const dispCtx = () => { const p = typeof E !== "undefined" ? E.active : null; return p && p.el ? { view: p.type, p } : null; };
    if (typeof AZIONI !== "undefined") AZIONI.actions.filter((/** @type {{ id: string, group: string, views: string[], iconKey?: string, [k: string]: any }} */ a) => a.group === "disp").forEach((/** @type {{ id: string, group: string, views: string[], iconKey?: string, [k: string]: any }} */ a) => addCmd({ id: a.id, bar: false, group: "graphs", ic: () => AZIONI_ICONE.svg(a.iconKey || ""), visible: () => { const c = inData() && dispCtx(); return !!c && AZIONI.shown(a, c) && AZIONI.ready(a, c); }, run: () => { const c = dispCtx(); if (c) AZIONI.run(a.id, c); } }));
  }; lateCmds();
  // the two clean slates (reset.js): a short question says what is lost; also in the gear
  CMD.forEach(c => { if (c.search) c.bar = false; });      // a command found only by the search lives in no bar
  /** @type {(id: any) => any} */ const byId = id => CMD.find(c => c.id === (OLD_IDS[id] || id));
  const clickEl = (/** @type {string} */ sel) => { const e = Q1(sel); if (e) e.click(); };
  const shown = (/** @type {string} */ sel) => { const e = Q1(sel); return !!e && !e.hidden && !!(e.offsetParent || e.closest("#g-add.deck") && Q1("#g-add")?.offsetParent); };      // addSel, addable: the bench (high resolution) has its own buttons that add a chart, one folded into its «⋯» still answers
  const addSel = (/** @type {string} */ k) => (isHrMode() ? `#hrbar [data-hb="${k}"]` : `#np-${k}`), addable = (/** @type {string} */ k) => (isHrMode() ? !!Q1(addSel(k)) : shown(addSel(k)));
  const isoSpec = () => (E.active && E.active.type === "spec" && E.panels.includes(E.active) ? E.active : E.panels.find((/** @type {Bag} */ q) => q.type === "spec"));
  const lrOk = (/** @type {Bag} */ c) => !!c.lr && !isHrMode() && inSession() && c.lr();
  /** @param {Bag} c @returns {boolean} */
  const visible = (c, any = false) => lrOk(c) || (!c.feature || !!/** @type {Record<string, boolean>} */ (FEATURES)[c.feature]) && (c.visible ? !!c.visible() : true) && (!c.hr || ((any || isHrMode()) && inSession())) && (!c.hrOnly || any || isHrMode()) && (!c.item || visible(byId(c.item), any));      // any (Search): a high-resolution command is found with low-resolution data too, grey (why); the bar keeps it out
  const why = (/** @type {Bag} */ c) => (!lrOk(c) && (c.hr || c.hrOnly || (c.item && byId(c.item).hr)) && !isHrMode() ? t(c.whyHr || "why.hr") : "") || (c.needs && typeof NEEDS !== "undefined" ? NEEDS.lacks(c.needs) : "");      // the reason the open files cannot run it (`needs`), "" when they can
  const lastOk = (/** @type {Bag} */ g) => { const l = byId(_last[g.id]); return l && visible(l) && !why(l) ? l : byId(g.items.find((/** @type {string} */ id) => visible(byId(id)) && !why(byId(id)))) || l; };
  // onBar: the button is in the bar (the palette still finds a command whose button is off the bar, e.g. the calculator in Dati)
  const onBar = (/** @type {Bag} */ c) => visible(c) && (!c.onBar || !!c.onBar());
  const lab = (/** @type {Bag} */ c) => t(`cmd.${c.id}.lab`);
  const name = (/** @type {Bag} */ c) => t(`cmd.${c.id}.name`); const spoken = (/** @type {Bag} */ c) => name(c).toLowerCase().includes(lab(c).toLowerCase()) ? name(c) : `${lab(c)}: ${name(c)}`;      // the name of a button holds the words written on it (WCAG 2.5.3)
  const tip = (/** @type {Bag} */ c) => {
    const text = t(`cmd.${c.id}.tip`);
    return c.id === "search" && typeof AZIONI !== "undefined" ? text + "  " + AZIONI.keyText({ mod: true, key: "k", where: "view" }) : text;
  };

  // ---------------------------------------------------------------- state
  function loadState() {
    let /** @type {Bag} */ s = {};
    s = lsObj(storageKey());
    const okW = typeof s.w === "number" && isFinite(s.w) && s.w >= MIN_W && s.w <= MAX_W;
    _w = okW ? Math.round(s.w) : defaultW();
    _wUser = okW && (s.u === true || (s.u === undefined && _w !== defaultW()));
    if (!_wUser) _w = defaultW();
    if (SUBS.includes(s.sub)) _sub = s.sub;
    if (SUBS.includes(s.tab)) { _sub = s.tab; s.tab = "addloss"; }         // a state saved while Adducts or Losses had their own panels
    if (s.tab === "calc") s.tab = "addloss";                              // a state saved while the calculator had its own panel
    _tab = validTab(s.tab) ? s.tab : "file"; _dataTab = ""; flowTab();
    _open = s.open === undefined ? !narrower(AUTO_W) : s.open === true;      // first visit: the panel (File list) is open, except on a narrow screen where it would replace the workspace
    _landOpen = typeof s.open === "boolean" ? s.open : undefined;
    if (landing()) _open = _landOpen !== false && !sheet();
    if (s.last && typeof s.last === "object") {
      if (["hdr", "lst", "alb", "gra"].includes(s.last.scan)) _last.scan = s.last.scan;
      if (["cmp", "iso"].includes(s.last.form)) _last.form = s.last.form;
    }
    let side = null;
    try { side = localStorage.getItem(K_SIDE); } catch (_) { /* none */ }
    _side = side === "right" || side === "left" ? side : s.side === "right" ? "right" : "left";
    _restore = _forced = false; autoNarrow();
  }

  // the narrow window hides the panel before anything else; widening gives it back (the saved state never changes)
  function autoNarrow() {
    if (narrower(landing() ? sheetWidth() : AUTO_W)) { if (_open && !_forced) { _open = false; _restore = true; } }
    else { if (!landing()) _forced = false; if (_restore) { _open = true; _restore = false; } }
  }

  function saveState() {
    try {
      localStorage.setItem(storageKey(), JSON.stringify({ tab: _dataTab || _tab, sub: _sub, open: landing() ? _landOpen : _open || _restore, w: _w, u: _wUser, last: _last }));
      localStorage.setItem(K_SIDE, _side);
    } catch (_) { /* no storage */ }
  }

  // ---------------------------------------------------------------- layout of the drawer
  function applyWidth() {
    if (!_appliedW && Q1("#v-data.riga")) return;          // the first paint of a restore keeps the width the last session had (avvio-progressivo.js)
    const root = document.documentElement, set = (/** @type {number} */ w) => root.style.setProperty("--sb-w", (_appliedW = w) + "px");
    set(_namesW = effW());
    // long names widen the panel only as far as the toolbar of Data (#tools) keeps every item at its own width: its items shrink before the row overflows, so
    // the free gap (.sp, flex 1 1 0) is the measure; the widest width that leaves it open is searched between the default and the names' width (a dragged width stays free)
    const tb = Q1("#tools"), sp = Q1("#tools>.sp"), dflt = defaultW();
    if (_wUser || _appliedW <= dflt || !tb || !sp || !tb.clientWidth || !Q1("#v-data.sb-open:not(.sb-sheet)")) return _namesW;
    const fits = () => sp.getBoundingClientRect().width >= 1 && tb.scrollWidth <= tb.clientWidth;
    if (fits()) return _namesW;
    let lo = dflt, hi = _appliedW;
    set(lo); if (!fits()) return _namesW;
    while (hi - lo > 4) { const mid = Math.round((lo + hi) / 2); set(mid); if (fits()) lo = mid; else hi = mid; }
    set(lo);
    return _namesW;
  }

  // one redraw per frame, whatever fires it: the workspace changes width when the panel shows, hides or is resized
  let _refitRaf = 0, _lastW = -1;
  function paintFit() {
    const dp = Q1("#dpanels");
    if (dp) _lastW = dp.clientWidth;
    if (dp && _lastW < 100) return;                // the workspace is hidden (sheet) or not shown yet: nothing to draw
    if (typeof fitWidth === "function" && typeof drawSized === "function") { fitWidth(); tabPanels().forEach(drawSized); }
  }
  function refit() {
    if (_refitRaf) return;
    _refitRaf = FRAME.next(() => { _refitRaf = 0; paintFit(); });
  }
  // a layout change that is animated (transizioni.js) is refitted at once, in the same frame: one redraw, then the panels slide
  function refitNow() {
    if (_refitRaf) { FRAME.cancel(_refitRaf); _refitRaf = 0; }
    if (typeof fitPlotHeightsNow === "function") fitPlotHeightsNow();
    paintFit();
  }
  // The panels' own observers read a width change that is not theirs (the page narrowed under them) as «resized by hand» and
  // unlock them from the page width: the full-width panels are noted before the layout moves and given back once it has settled.
  let /** @type {Pannello[] | null} */ _fullSnap = null, _fullTimer = 0;
  function snapFull() {
    if (typeof E === "undefined" || !E.panels) return;
    if (!_fullSnap) _fullSnap = E.panels.filter((/** @type {Pannello} */ p) => p.full);
    clearTimeout(_fullTimer);
    _fullTimer = setTimeout(() => {
      const snap = _fullSnap || [];
      _fullSnap = null;
      let back = false;
      snap.forEach((/** @type {Pannello} */ p) => { if (!p.full && E.panels.includes(p)) { p.full = true; back = true; } });
      const dp = Q1("#dpanels");
      if (back || snap.length && dp && dp.clientWidth !== _lastW) refit();
    }, 250);
  }
  function watchWorkspace() {
    const dp = Q1("#dpanels");
    if (!dp) return;
    FRAME.ro(dp, () => { if (dp.clientWidth !== _lastW) { snapFull(); refit(); } });
  }

  let wasDockedEmpty = false;
  function applyLayout() {
    const v = Q1("#v-data"), aside = Q1("#dfiles");
    if (!v || !aside) return;
    // A dock shown automatically on an empty tablet must not turn into a full-screen sheet on import.
    if (_open && sheet() && wasDockedEmpty) { _open = false; _restore = true; }
    const shown = _open && dock();
    wasDockedEmpty = shown && !_forced && !sheet() && landing();
    const was = v.classList.contains("sb-open");
    const moved = shown && was && (_side === "right") !== v.classList.contains("sb-right");
    const change = shown !== was || shown && sheet() !== v.classList.contains("sb-sheet") || moved;
    if (change) snapFull();
    const apply = () => {
      v.classList.remove("sb-first");
      v.classList.toggle("sb-right", _side === "right");
      v.classList.toggle("sb-open", shown);
      v.classList.toggle("sb-sheet", shown && sheet());
      aside.toggleAttribute("inert", !shown);
      aside.setAttribute("aria-hidden", shown ? "false" : "true");
      placeOpeningOptions();
      if (change) { applyWidth(); refitNow(); }
    };
    // coming back to Dati (or leaving it) only restores the layout of a page that was already there: no slide, the panels are at their final place at once
    const switched = typeof S !== "undefined" && _lastView !== "" && S.view !== _lastView;
    _lastView = typeof S !== "undefined" ? S.view : _lastView;
    if (change && switched && window.TRANS) TRANS.jump(apply);
    else if (change && inData() && window.TRANS) TRANS.layout({ aside, was, shown, moved }, apply); else apply();
    const tg = Q1("#sb-toggle");
    if (tg) {
      const drawing = typeof S !== "undefined" && S.view === "draw", dv = Q1("#v-draw");
      tg.hidden = !(dock() || drawing);
      const on = drawing ? !!dv && !dv.classList.contains("noside") : shown;
      tg.setAttribute("aria-pressed", on ? "true" : "false");
      tg.classList.toggle("on", on);
      const tl = tg.querySelector(".tl"); if (tl) { if (narrower(SHEET)) tg.removeAttribute("aria-label"); else tg.setAttribute("aria-label", tl.textContent || tg.title); }      // icon only on a wide window: the name is the label; as a sheet the visible text is the name (WCAG 2.5.3) if (drawing) { if (tl) { tl.dataset.i18n = on ? "cmd.panel.hide" : "cmd.panel.show"; tl.textContent = I18N.t(tl.dataset.i18n); } } else if (tl && !(typeof SHEETLBL !== "undefined" && SHEETLBL.paint(tg, tl, sheet()))) { tl.dataset.i18n = shown ? "cmd.panel.hide" : "cmd.panel.show"; tl.textContent = I18N.t(tl.dataset.i18n); }
    }
    const h = Q1("#sidebar-resize-handle"), w = change ? _namesW : applyWidth();
    if (h) { h.setAttribute("aria-valuemin", String(MIN_W)); h.setAttribute("aria-valuemax", String(maxW())); h.setAttribute("aria-valuenow", String(w || effW())); }
  }

  function setPanelVisible(/** @type {string} */ id) {
    const /** @type {Record<string, string>} */ map = { file: "#sb-panel-file", addloss: "#sb-panel-addloss", lists: "#sb-panel-lists", qaqc: "#sb-panel-qaqc", stat: "#sb-panel-stat" };
    Object.values(map).forEach(sel => { const p = Q1(sel); if (p) p.hidden = true; });
    const hr = Q1("#hrinfo");
    if (hr) hr.hidden = true;
    const p = map[id] ? Q1(map[id]) : HR_PANELS.includes(id) ? hr : null;
    if (p) p.hidden = false;
    placeOpeningOptions();
  }

  let /** @type {string | null} */ _painted = null;                 // the tool whose body was last built (a state restored as open paints it when the data arrive)
  function renderPane(/** @type {string} */ id, /** @type {Bag} */ opt = {}) {
    _painted = id;
    const c = byId(id), ttl = Q1("#sb-title");
    if (ttl && c) ttl.textContent = name(c);
    const sbHelp = Q1("#sb-help");
    if (sbHelp) {
      const /** @type {Record<string, string>} */ helpKeys = {};
      sbHelp.style.display = helpKeys[id] ? "" : "none";
      sbHelp.dataset.help = helpKeys[id] || "";
    }
    const addf = Q1("#addf");
    if (addf) addf.style.display = id === "file" ? "" : "none";
    const pane = Q1("#sb-pane");
    if (pane) pane.dataset.tab = id;                         // the «Groups» control of the header exists only for the file list (app.css)
    setPanelVisible(id);
    if (HR_PANELS.includes(id)) {
      if (typeof BANCO !== "undefined") {
        if (typeof BANCO.infoBar === "function") BANCO.infoBar();
        if (typeof BANCO.setInfoTab === "function") BANCO.setInfoTab(id);
        setPanelVisible(id);
        if (typeof BANCO.renderInfo === "function") BANCO.renderInfo();
      }
      return;
    }
    if (id === "addloss") {
      dockCalc(true);
      setSub(opt.sub || _sub, opt);
      if (typeof calcRun === "function") calcRun();                                   // now, not 30 ms later: the keypad and the result well settle before the first paint
      holdUntilWarm(Q1("#sb-panel-addloss"));
    }
    else if (id === "lists") ensureListsMounted(opt);
    else if (id === "stat") { const pnl = Q1("#sb-panel-stat"), late = pnl && window.STAT && STAT.mount(pnl); if (late) holdUntilWarm(pnl, late); }
    else if (id === "qaqc") { const pnl = Q1("#sb-panel-qaqc"); const /** @type {any} */ first = pnl && window.QAQC && QAQC.mount(pnl); if (first?.then) holdUntilWarm(pnl, first); }      // painted again at every opening: the files may have changed; the first one waits for qaqc-corpo.js
  }

  /** The panel keeps its place but stays unpainted (class al-pend) until its tables are drawn: the page then appears whole, never in pieces. @param {HTMLElement | null} pnl @param {Promise<unknown>} [drawn] */
  function holdUntilWarm(pnl, drawn) {
    if (!pnl) return;
    const p = drawn || (typeof CALCQUI !== "undefined" && CALCQUI.warm ? CALCQUI.warm() : null);
    if (!p) return;
    pnl.classList.add("al-pend");
    const done = () => pnl.classList.remove("al-pend");
    p.then(done, done);
    setTimeout(done, 600);                                                             // never stays hidden if a table is slow
  }
  /** Draws the Adducts & losses page while the panel is not shown (idle time after the start), so that opening it costs nothing. */
  function prewarmAddLoss() {
    const go = () => { if (typeof CALCQUI !== "undefined" && CALCQUI.warm) { CALCQUI.warm(); if (typeof calcRun === "function") calcRun(); } };
    setTimeout(go, 400);
  }

  /** Shows one tab of the Adducts & losses page (tabs on top, all bodies stay mounted). @param {string} sub @param {Bag} [opt] */
  function setSub(sub, opt = {}) {
    if (!SUBS.includes(sub)) sub = "adducts";
    _sub = sub;
    SUBS.forEach(k => {
      const body = Q1("#sb-panel-" + k), tab = Q1("#al-t-" + k), on = k === sub;
      if (body) body.hidden = !on;
      if (tab) { tab.setAttribute("aria-selected", String(on)); tab.tabIndex = on ? 0 : -1; tab.classList.toggle("on", on); }
    });
    if (typeof CALCQUI !== "undefined" && CALCQUI.showSub) CALCQUI.showSub(sub, opt);
    saveState();
  }
  function bindAddLoss() {
    const tabs = Q1("#al-tabs");
    if (!tabs) return;
    tabs.addEventListener("click", ev => { const b = /** @type {HTMLElement} */ (ev.target).closest("[data-sub]"); if (b instanceof HTMLElement) setSub(b.dataset.sub || "adducts"); });
    tabs.addEventListener("keydown", ev => {            // arrows move between the two tabs, as in any tablist
      if (ev.key !== "ArrowLeft" && ev.key !== "ArrowRight" && ev.key !== "Home" && ev.key !== "End") return;
      ev.preventDefault();
      const i = SUBS.indexOf(_sub), n = SUBS.length;
      const next = ev.key === "Home" ? SUBS[0] : ev.key === "End" ? SUBS[n - 1] : SUBS[(i + (ev.key === "ArrowLeft" ? n - 1 : 1)) % n];
      setSub(next); const b = Q1("#al-t-" + next); if (b) b.focus();
    });
  }

  function ensureListsMounted(/** @type {Bag} */ opt = {}) {
    const pnl = Q1("#sb-panel-lists");
    if (!pnl) return;
    // mounted again at every opening (as the old window was): a list added meanwhile shows up
    if (window.LISTE && typeof LISTE.mount === "function") {
      const m = LISTE.mount(pnl, opt);
      pnl.dataset.mounted = "1";
      if (m && m.drawn) holdUntilWarm(pnl, m.drawn);
    }
  }

  // Dock or undock #calcdlg; docked, its field #calcin is the one field of the page and leaves the foldable body (back above the result when undocked)
  function dockCalc(/** @type {boolean} */ inSidebar) {
    const dlg = Q1("#calcdlg");
    const pnl = Q1("#al-calc-body"), box = Q1("#al-find .sb-search-box"), inp = Q1("#calcin");
    if (!dlg || !pnl) return;
    if (box && inp) {
      if (inSidebar) { if (inp.parentElement !== box) box.appendChild(inp); }
      else if (inp.parentElement !== dlg) dlg.insertBefore(inp, Q1("#calcres-wrap"));
    }
    if (inSidebar) {
      if (dlg.parentElement !== pnl) pnl.appendChild(dlg);
      dlg.classList.add("sb-docked");
      dlg.hidden = false;
    } else {
      if (dlg.parentElement !== document.body) document.body.appendChild(dlg);
      dlg.classList.remove("sb-docked");
      dlg.hidden = true;                      // outside the Dati view it is a window the student opens with its button
    }
  }

  // ---------------------------------------------------------------- open / close
  function openerFor(/** @type {string} */ id) {
    const c = byId(id);
    if (!c) return null;
    const root = Q1("#stbar");
    if (!root) return null;
    const own = c.item ? byId(c.item) : c;
    const el = root.querySelector(`[data-cmd="${own.id}"]`);
    if (el && el.offsetParent !== null) return el.classList.contains("tb-split") ? el.querySelector(".tb-main") : el;
    if (LIBRARIES.includes(own.id)) return root.querySelector('[data-cmd="libraries"]');      // no button of its own: closing returns to the Libraries button
    return root.querySelector(`[data-cmd="${_dropped.get(own.id)}"]`);
  }

  function show(/** @type {string} */ id, /** @type {Bag} */ opt = {}) {
    if (SUBS.includes(id)) { opt = { ...opt, sub: id }; id = "addloss"; }          // «adducts» and «losses» are the tabs of one page
    if (id === "calc") { opt = { ...opt, calc: true }; id = "addloss"; }           // the calculator is the top of that page: unfolded and focused
    // the page lives only in the side panel: from another view (Disegno) it brings the student back to Dati, never a floating window
    if (id === "addloss" && !(inDataOrOpening() || landing()) && typeof setView === "function") setView("data");
    if (id === "ptable") { openRef("pt"); return false; }
    if (!dock() || inFlow() && id !== "file" || !validTab(id)) return false;
    const wasOpen = _open;
    if (wasOpen && _tab !== id && validTab(_tab)) _prev = _tab;
    _tab = id;
    if (landing()) _landOpen = true;
    _open = true; _restore = false; _forced = landing() || narrower(AUTO_W);
    if (!_opener || !wasOpen) _opener = opt.opener || openerFor(id);
    renderPane(id, opt);
    applyLayout();
    updateButtons();
    saveState();
    if (!opt.noFocus) {
      // the pane takes the focus only if it is still where it was: a field focused in the meantime keeps it (and its keys)
      const was = document.activeElement;
      setTimeout(() => {
        const aside = Q1("#dfiles"), now = document.activeElement;
        if (_open && aside && !aside.contains(now) && (now === was || !now || now === document.body)) {
          const pane = Q1("#sb-pane");
          if (pane) pane.focus({ preventScroll: true });
        }
      }, 90);
    }
    return true;
  }

  function toggle(/** @type {string} */ id) {
    const away = !(inData() || landing()) && /** @type {Record<string, () => void>} */ ({ calc: () => window.calcToggleFloat && window.calcToggleFloat(), adducts: () => openRef("ad"), losses: () => openRef("ls"), addloss: () => openRef(_sub === "losses" ? "ls" : "ad"), lists: () => FEATURES.lists && window.LISTE && LISTE.open() })[id];      // outside Dati (Disegno, Tabui, Flow) the drawer is hidden: the calculator and the lists open their windows; Adducts & losses lives only in the side panel, so it goes back to Dati (show())
    if (away) away(); else if (_open && _tab === id) { const back = _prev && _prev !== id && validTab(_prev) ? _prev : (id !== "file" && landing() && !inData() ? "file" : ""); _prev = ""; if (back) { show(back); _prev = ""; } else close(true); } else show(id);      // a second click goes back to the previous tool (the file list on the empty landing); with none to go back to, it hides the panel
  }

  function close(/** @type {boolean} */ restoreFocus) {
    if (!_open) return;
    _open = false; _restore = false;
    if (landing()) _landOpen = false;
    applyLayout();
    updateButtons();
    saveState();
    const o = _opener;
    _opener = null;
    if (restoreFocus && o && document.contains(o) && o.offsetParent !== null) o.focus({ preventScroll: true });
    else if (restoreFocus) {
      const rov = Q1("#stbar .tb[tabindex='0']");
      if (rov) rov.focus({ preventScroll: true });
    }
  }

  function pick(/** @type {string} */ group, /** @type {string} */ id) {
    _last[group] = id;
    const ok = show(id);
    if (ok) buildBar();
    return ok;
  }

  // the header button: show the last tool used (first start: File) or hide the panel
  function toggleDrawer() {
    if (typeof S !== "undefined" && S.view === "draw") { const sd = Q1("#side-toggle"); if (sd) sd.click(); return; }      // Drawing: the same header button shows or hides its panels column
    if (_open && dock()) { _opener = Q1("#sb-toggle"); close(true); }      // the focus stays on the button that was pressed
    else if (landing() && !inData()) { _open = _landOpen = _forced = true; _restore = false; applyLayout(); updateButtons(); saveState(); }
    else show(validTab(_tab) ? _tab : "file", { opener: Q1("#sb-toggle") });
  }

  function setWidth(/** @type {number} */ w) {
    _wUser = true;
    _w = Math.max(MIN_W, Math.min(maxW(), Math.round(w)));
    applyLayout();
    saveState();
  }

  function setSide(/** @type {string} */ side, /** @type {Bag} */ opt = {}) {
    if (side !== "left" && side !== "right") return;
    const changed = _side !== side;
    _side = side;
    applyLayout();
    saveState();
    if (changed && opt.announce !== false) announce(t(side === "left" ? "side.movedLeft" : "side.movedRight"));
  }

  function announce(/** @type {string} */ msg) {
    let a = Q1("#sb-live");
    if (!a) {
      a = document.createElement("div");
      a.id = "sb-live";
      a.setAttribute("role", "status");
      a.setAttribute("aria-live", "polite");
      a.style.cssText = "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap";
      document.body.appendChild(a);
    }
    a.textContent = "";
    setTimeout(() => { a.textContent = msg; }, 30);
  }

  // ---------------------------------------------------------------- toolbar
  function btnHtml(/** @type {Bag} */ c, /** @type {string} */ extra = "") {
    const dom = c.menu ? ' aria-haspopup="menu" aria-expanded="false"' : c.dom ? ` id="${c.dom}"` : "";
    return `<button type="button" class="tb ${extra}"${dom}${MAIN.has(c.id) ? " data-main" : ""} data-cmd="${c.id}" title="${EHs(tip(c))}" aria-label="${EHs(c.menu || c.win ? lab(c) : spoken(c))}"><span class="ti">${c.ic()}</span><span class="tl">${EHs(lab(c))}</span></button>`;
  }
  const EHs = (/** @type {unknown} */ s) => String(s).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");

  function splitHtml(/** @type {Bag} */ c) {
    const last = byId(_last[c.id]);
    const full = `${name(c)}: ${name(last)}`;
    return `<span class="tb-split" data-cmd="${c.id}" role="group" aria-label="${EHs(name(c))}">` +
      `<button type="button" class="tb tb-main"${MAIN.has(c.id) ? " data-main" : ""} data-cmd-main="${c.id}" title="${EHs(full)}" aria-label="${EHs(full)}"><span class="ti">${last.ic()}</span><span class="tl">${EHs(lab(c))}</span></button>` +
      `<button type="button" class="tb tb-car" data-cmd-car="${c.id}" aria-haspopup="menu" aria-expanded="false" title="${EHs(name(c))}" aria-label="${EHs(name(c))}"><span class="ti">${ICONS.caret}</span></button></span>`;
  }

  function buildBar() {
    const bar = Q1("#stbar");
    if (!bar) return;
    const hadFocus = bar.contains(document.activeElement) ? /** @type {Element} */ (document.activeElement).getAttribute("data-cmd") || /** @type {Element} */ (document.activeElement).getAttribute("data-cmd-main") || /** @type {Element} */ (document.activeElement).getAttribute("data-cmd-car") : null;
    const common = CMD.filter(c => !c.hr && !c.item && c.bar !== false && c.bar !== "end" && (!c.feature || /** @type {Record<string, boolean>} */ (FEATURES)[c.feature]));
    const hr = CMD.filter(c => c.hr);
    const menu = (/** @type {string} */ id) => btnHtml({ id, menu: true, ic: () => ICONS[id] });
    let h = common.map(c => btnHtml(c) + (c.id === "file" ? btnHtml({ id: "libraries", win: true, ic: () => ICONS.libraries }) : "")).join("");
    h += `<span class="tb-sep" role="separator" aria-orientation="vertical" data-hrgrp="1"></span>`;
    h += hr.map(c => (c.items ? splitHtml(c) : btnHtml(c, "hrb")) + (c.id === "scan" ? menu("chemistry") : "")).join("");
    h += menu("more") + `<span class="tb-sep" role="separator" aria-orientation="vertical" data-sep2="1"></span>`;
    h += CMD.filter(c => c.bar === "end").map(c => btnHtml(c)).join("");
    bar.innerHTML = h;
    bar.querySelectorAll("button[data-cmd]").forEach((/** @type {HTMLElement} */ b) => {
      const c = byId(b.dataset.cmd);
      b.onclick = () => { if (c) c.run(null, b); else if (b.dataset.cmd === "libraries") byId("libs").run(); else openGroupMenu(b); };      // Libraries opens its window at once: the lists are tabs of it
    });
    bar.querySelectorAll("[data-cmd-main]").forEach((/** @type {HTMLElement} */ b) => {
      b.onclick = () => { _opener = null; toggleItem(lastOk(byId(b.dataset.cmdMain))); };
    });
    bar.querySelectorAll("[data-cmd-car]").forEach((/** @type {HTMLElement} */ b) => { b.onclick = () => openGroupMenu(b); });
    bar.querySelectorAll(".tb").forEach((/** @type {HTMLElement} */ b) => { b.tabIndex = -1; });
    syncVisibility();
    updateButtons();
    fit();
    const target = hadFocus && (bar.querySelector(`[data-cmd="${hadFocus}"]`) || bar.querySelector(`[data-cmd-main="${hadFocus}"]`) || bar.querySelector(`[data-cmd-car="${hadFocus}"]`));
    if (target) { setRover(target); target.focus({ preventScroll: true }); }
    else setRover(firstItem());
  }

  function toggleItem(/** @type {Bag} */ c) {
    if (!c) return;
    if (_open && _tab === c.id) close(true);
    else c.run();
  }

  function syncVisibility() {
    const bar = Q1("#stbar");
    if (!bar) return;
    CMD.forEach(c => {
      if (c.item || c.bar === false) return;
      const el = bar.querySelector(`[data-cmd="${c.id}"]`);
      if (el) el.hidden = !onBar(c) || _dropped.has(c.id);
    });
    for (const id of ["chemistry", "more"]) {
      const b = bar.querySelector(`[data-cmd="${id}"]`);
      if (b) b.hidden = ![..._dropped.values()].includes(id);
    }
    const hrOn = CMD.some(c => c.hr && onBar(c) && !_dropped.has(c.id));
    bar.querySelector('[data-hrgrp]').hidden = !hrOn;
    bar.querySelector("[data-sep2]").hidden = _compact;
  }

  function markGroup() {
    const owner = _dropped.get(byId(_tab)?.item || _tab);
    document.querySelectorAll("#stbar [data-cmd][aria-haspopup]").forEach(b =>
      b.classList.toggle("on", _open && (inData() || landing()) && b.dataset.cmd === owner));
  }

  function updateButtons() {
    markGroup();
    const bar = Q1("#stbar");
    if (!bar) return;
    const open = _open && (inData() || landing());      // the empty landing shows the panel too: its button must read pressed
    bar.querySelectorAll("button[data-cmd]").forEach((/** @type {HTMLElement} */ b) => {
      const c = byId(b.dataset.cmd);
      if (!c || !c.panel) return;
      const on = open && _tab === c.panel;
      b.classList.toggle("on", on);
      b.setAttribute("aria-pressed", on ? "true" : "false");
    });
    bar.querySelectorAll("[data-cmd-main]").forEach((/** @type {HTMLElement} */ b) => {
      const c = byId(b.dataset.cmdMain);
      const on = open && c.items.includes(_tab);
      b.classList.toggle("on", on);
      b.setAttribute("aria-pressed", on ? "true" : "false");
      // the whole split group shows the state, the caret included
      if (b.parentElement) b.parentElement.classList.toggle("on", on);
      const last = lastOk(c);
      const full = `${name(c)}: ${name(last)}`;
      b.title = full; b.setAttribute("aria-label", full);
      const ti = b.querySelector(".ti");
      if (ti) ti.innerHTML = last.ic();
    });
  }

  // First paint chooses labels before the grouping module loads.
  function setLevel(/** @type {string} */ lv) {
    const bar = /** @type {HTMLElement} */ (Q1("#stbar"));
    bar.classList.toggle("lab-all", lv === "all");
    bar.classList.toggle("lab-main", lv === "main");
    document.documentElement.dataset.barLab = lv;
  }
  function schedFit() {
    if (_fitRaf) return;
    _fitRaf = FRAME.next(() => { _fitRaf = 0; fit(); });
  }
  function fit() {
    const bar = Q1("#stbar");
    if (!bar || !bar.offsetParent) return;
    const t0 = performance.now(), active = document.activeElement, focus = bar.contains(active);
    bar.toggleAttribute("data-bench", isHrMode());
    delete bar.dataset.science;
    _dropped.clear();
    _compact = false;
    syncVisibility();
    for (const lv of (innerWidth < 600 ? ["none"] : LEVELS)) {
      setLevel(lv);
      if (lv === "main" && grouping?.science(bar, _dropped)) syncVisibility();
      else if (lv === "none") {
        if (grouping) {
          for (const id of ["chemistry", "more"]) bar.querySelector(`[data-cmd="${id}"]`).hidden = false;
          _compact = grouping.collapse(bar, _dropped);
          syncVisibility();
        }
      } else {
        const slack = LEVELS.indexOf(lv) < LEVELS.indexOf(_lvl) ? HYST : 0;
        const kids = [...bar.children].filter(e => !e.hasAttribute("hidden"));
        const first = kids[0].getBoundingClientRect(), last = kids[kids.length - 1].getBoundingClientRect();
        if (Math.max(first.right, last.right) - Math.min(first.left, last.left) + slack > bar.clientWidth) continue;
      }
      _lvl = lv;
      break;
    }
    bar.dataset.dropped = [..._dropped.keys()].join(",");
    markGroup();
    // The trigger may move, or fold into a group while focus is in its menu.
    const menu = Q1("#stmenu"), anchor = menu && bar.querySelector(".tb[aria-expanded=true]");
    const folded = anchor?.closest("[hidden]"), restore = folded && menu?.contains(active);
    if (folded) closeMenu(false);
    else if (menu && anchor) placeMenu(menu, anchor);
    const rov = restore ? anchor : bar.querySelector(".tb[tabindex='0']");
    if (!rov || rov.closest("[hidden]")) {
      const id = rov?.closest("[data-cmd]")?.dataset.cmd;
      const next = bar.querySelector(`[data-cmd="${_dropped.get(id)}"]`) || firstItem();
      setRover(next);
      if (focus || restore) next?.focus({ preventScroll: true });
    } else if (focus && active !== document.activeElement) rov.focus({ preventScroll: true });
    _fitStats.n++; _fitStats.last = performance.now() - t0; _fitStats.max = Math.max(_fitStats.max, _fitStats.last);
  }

  // roving tabindex
  function items() { return [...document.querySelectorAll("#stbar .tb")].filter(b => !b.hidden && b.offsetParent !== null); }
  function firstItem() { return items()[0] || null; }
  function setRover(/** @type {HTMLElement} */ el) {
    document.querySelectorAll("#stbar .tb").forEach(b => { b.tabIndex = b === el ? 0 : -1; });
  }
  function focusToolbar() {
    const bar = Q1("#stbar");
    if (!bar || bar.offsetParent === null) return false;
    _before = document.activeElement && !bar.contains(document.activeElement) ? document.activeElement : _before;
    const el = bar.querySelector(".tb[tabindex='0']:not([hidden])") || firstItem();
    if (!el) return false;
    setRover(el);
    el.focus();
    return true;
  }
  // back to where the focus was before the bar (the body cannot take focus: then the bar just lets go of it)
  function leaveToolbar() {
    if (_before && _before !== document.body && document.contains(_before)) /** @type {HTMLElement} */ (_before).focus();
    else if (document.activeElement && /** @type {HTMLElement} */ (document.activeElement).blur) /** @type {HTMLElement} */ (document.activeElement).blur();
  }
  function onBarKey(/** @type {KeyboardEvent} */ e) {
    const bar = Q1("#stbar");
    if (!bar || !bar.contains(/** @type {Node} */ (e.target))) return;
    const its = items();
    const i = its.indexOf(/** @type {Element} */ (e.target).closest(".tb"));
    if (i < 0) return;
    let j = null;
    if (e.key === "ArrowRight") j = (i + 1) % its.length;
    else if (e.key === "ArrowLeft") j = (i - 1 + its.length) % its.length;
    else if (e.key === "Home") j = 0;
    else if (e.key === "End") j = its.length - 1;
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const b = its[i];
      if (b.hasAttribute("aria-haspopup")) { e.preventDefault(); b.click(); }
      else if (b.dataset.cmdMain) { e.preventDefault(); const car = bar.querySelector(`[data-cmd-car="${b.dataset.cmdMain}"]`); if (car) car.click(); }
      return;
    } else if (e.key === "Escape") {
      e.preventDefault(); leaveToolbar();
      return;
    }
    if (j == null) return;
    e.preventDefault();
    setRover(its[j]);
    its[j].focus();
  }

  // ---------------------------------------------------------------- menus (groups)
  function closeMenu(/** @type {boolean} */ restore) {
    const m = Q1("#stmenu"); if (!m) return;
    const a = /** @type {any} */ (m)._anchor; m.remove();
    if (a) a.setAttribute("aria-expanded", "false");
    if (restore && a && document.contains(a)) a.focus({ preventScroll: true });
  }
  function placeMenu(/** @type {HTMLElement} */ m, /** @type {HTMLElement} */ anchor) {
    m.style.left = "";
    const ar = anchor.getBoundingClientRect(), mw = m.offsetWidth;
    PLACE.at(m, ar.left + mw > innerWidth - 8 ? ar.right - mw : ar.left, ar.bottom + 4, ar.top - 4, 8);
  }
  function openMenu(/** @type {HTMLElement} */ anchor, /** @type {Bag[]} */ rows) {
    closeMenu(false); if (!rows.length) return;
    const m = document.createElement("div"); m.id = "stmenu";
    m.setAttribute("role", "menu");
    m.setAttribute("aria-label", anchor.getAttribute("aria-label") || "");
    /** @type {any} */ (m)._anchor = anchor;
    rows.forEach((/** @type {Bag} */ r) => {
      if (r.sep) { const hr = document.createElement("hr"); hr.setAttribute("role", "separator"); m.appendChild(hr); return; }
      if (r.head) { const h = document.createElement("div"); h.className = "mh"; h.setAttribute("role", "presentation"); h.textContent = r.head; m.appendChild(h); return; }
      const b = document.createElement("button"); b.type = "button"; b.tabIndex = -1;
      b.setAttribute("role", r.checked != null ? "menuitemradio" : "menuitem");
      if (r.checked != null) b.setAttribute("aria-checked", r.checked ? "true" : "false");
      if (r.dom) b.id = r.dom;
      if (r.id) b.dataset.cmd = r.id;
      b.innerHTML = `<span class="mi">${r.ic || ""}</span><span>${EHs(r.label)}</span>`;
      if (r.title) b.title = r.title;
      if (r.dis) { b.className = "dim"; b.setAttribute("aria-description", r.dis); b.setAttribute("aria-disabled", "true"); b.title = r.dis; } else b.onclick = () => { closeMenu(false); r.fn(); };      // what the files cannot do: grey, reachable from the keys, the reason as its tooltip
      m.appendChild(b);
    });
    document.body.appendChild(m); window.CLOSABLE?.add(m, () => closeMenu(true), anchor, { x: false });
    anchor.setAttribute("aria-expanded", "true");
    placeMenu(m, anchor);
    const btns = [...m.querySelectorAll("button")];
    (m.querySelector("[aria-checked=true]") || btns[0]).focus();
    m.addEventListener("keydown", e => {
      const k = btns.indexOf(document.activeElement);
      if (e.key === "ArrowDown") { e.preventDefault(); btns[(k + 1) % btns.length].focus(); }
      else if (e.key === "ArrowUp") { e.preventDefault(); btns[(k - 1 + btns.length) % btns.length].focus(); }
      else if (e.key === "Home") { e.preventDefault(); btns[0].focus(); }
      else if (e.key === "End") { e.preventDefault(); btns[btns.length - 1].focus(); }
      else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); closeMenu(true); }
      else if (e.key === "Tab") { closeMenu(true); }
      else if (e.key === "ArrowLeft" || e.key === "ArrowRight") { e.preventDefault(); const a = /** @type {any} */ (m)._anchor; closeMenu(true); onBarKey(/** @type {KeyboardEvent} */ (/** @type {unknown} */ ({ target: a, key: e.key, preventDefault() {} }))); }
    });
  }
  function groupRows(/** @type {Bag} */ c) {
    return c.items.filter((/** @type {string} */ id) => visible(byId(id))).map((/** @type {string} */ id) => {
      const it = byId(id);
      return { id, label: name(it), ic: it.ic(), checked: lastOk(c) === it, dis: why(it), dom: null, fn: () => it.run() };
    });
  }
  function openGroupMenu(/** @type {HTMLElement} */ anchor) {
    if (anchor.getAttribute("aria-expanded") === "true") return closeMenu(true);
    const group = anchor.dataset.cmd;
    const ids = CMD.filter(c => _dropped.get(c.id) === group).map(c => c.id);
    const rows = anchor.dataset.cmdCar ? groupRows(byId(anchor.dataset.cmdCar)) : ids.flatMap(/** @returns {Bag[]} */ id => {
      const c = byId(id);
      if (!onBar(c)) return [];
      if (c.items) return groupRows(c).map((/** @type {Bag} */ row) => ({ ...row, checked: null }));
      return [{ id, label: name(c), ic: c.ic(), dis: why(c), title: tip(c), fn: () => c.run() }];
    });
    if (rows.length) openMenu(anchor, rows);      // a group with no entry for the loaded data opens nothing (an empty menu has nothing to focus)
  }
  // ---------------------------------------------------------------- resizer (width of the drawer)
  function bindResizer() {
    const handle = Q1("#sidebar-resize-handle");
    if (!handle) return;
    let dragging = false;
    const onMove = (/** @type {PointerEvent} */ e) => {
      if (!dragging) return;
      const pane = Q1("#sb-pane");
      if (!pane) return;
      const rect = pane.getBoundingClientRect();
      _wUser = true;
      _w = Math.max(MIN_W, Math.min(maxW(), Math.round(_side === "right" ? rect.right - e.clientX : e.clientX - rect.left)));
      applyLayout();
    };
    const onUp = (/** @type {PointerEvent} */ e) => {
      if (!dragging) return;
      dragging = false;
      document.body.classList.remove("sb-resizing");
      try { handle.releasePointerCapture(e.pointerId); } catch (_) { /* gone */ }
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      saveState();
    };
    handle.onpointerdown = (/** @type {PointerEvent} */ e) => {
      if (e.button !== 0) return;
      dragging = true;
      document.body.classList.add("sb-resizing");
      try { handle.setPointerCapture(e.pointerId); } catch (_) { /* none */ }
      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onUp);
      e.preventDefault();
    };
    handle.ondblclick = () => {
      _wUser = false; _hold = null; _w = defaultW();
      applyLayout();
      saveState();
    };
    handle.onkeydown = (/** @type {KeyboardEvent} */ e) => {
      const step = e.shiftKey ? 48 : 16;
      let w = null;
      if (e.key === "ArrowLeft") w = effW() + (_side === "right" ? step : -step);
      else if (e.key === "ArrowRight") w = effW() + (_side === "right" ? -step : step);
      else if (e.key === "Home") w = MIN_W;
      else if (e.key === "End") w = maxW();
      else if (e.key === "Enter") { e.preventDefault(); _wUser = false; _hold = null; _w = defaultW(); applyLayout(); saveState(); return; }
      if (w == null) return;
      e.preventDefault();
      setWidth(w);
    };
  }

  // ---------------------------------------------------------------- side: drag the header to the other half of the window
  function bindSideDrag() {
    const head = Q1("#sb-header");
    if (!head) return;
    /** @type {any} */
    let st = null;
    // two edge strips as wide as the panel really is (barra-lato.js): the one under the pointer is the target, anywhere else cancels
    const hot = (/** @type {number} */ x, /** @type {number} */ y) => BARRA_LATO.show({
      x, y, width: effW(), sheet: sheet(), side: _side, title: (Q1("#sb-title") || {}).textContent || "",
      texts: { l: t("side.dropLeft"), r: t("side.dropRight") },
    });
    const end = () => {
      document.body.classList.remove("sb-dragging");
      if (window.BARRA_LATO) BARRA_LATO.clear();
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", key, true);
      if (st && st.timer) clearTimeout(st.timer);
      st = null;
    };
    const begin = () => {
      if (!window.BARRA_LATO) return;                 // still loading: the next move (or the long press) tries again
      st.active = true;
      document.body.classList.add("sb-dragging");
      window.addEventListener("keydown", key, true);
      try { head.setPointerCapture(st.id); } catch (_) { /* gone */ }
      hot(st.x, st.y);
    };
    const key = (/** @type {KeyboardEvent} */ e) => {
      if (e.key !== "Escape") return;
      e.preventDefault(); e.stopPropagation();
      end();
    };
    const move = (/** @type {PointerEvent} */ e) => {
      if (!st || e.pointerId !== st.id) return;
      st.x = e.clientX; st.y = e.clientY;
      if (!st.active) {
        const d = Math.hypot(e.clientX - st.x0, e.clientY - st.y0);
        if (st.touch) { if (d > 10) end(); return; }       // a finger that moves before the long press is a scroll
        if (d < 6) return;
        begin();
      }
      e.preventDefault();
      if (st.active) hot(e.clientX, e.clientY);
    };
    const up = (/** @type {PointerEvent} */ e) => {
      if (!st || e.pointerId !== st.id) return;
      const was = st.active, side = was ? hot(e.clientX, e.clientY) : null;
      end();
      if (was && side) setSide(side);
    };
    const cancel = () => end();
    head.addEventListener("pointerdown", (/** @type {PointerEvent} */ e) => {
      if (e.button !== 0 || /** @type {Element} */ (e.target).closest("button,input,a,select")) return;
      loadScript("m:barra-lato.js").catch(() => { /* the drag simply does not start */ });
      st = { id: e.pointerId, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, active: false, touch: e.pointerType === "touch" || e.pointerType === "pen" };
      window.addEventListener("pointermove", move, { passive: false });
      window.addEventListener("pointerup", up);
      window.addEventListener("pointercancel", cancel);
      if (st.touch) st.timer = setTimeout(() => { if (st) { begin(); if (navigator.vibrate) { try { navigator.vibrate(15); } catch (_) { /* none */ } } } }, 380);
    });
    head.addEventListener("contextmenu", (/** @type {Event} */ e) => { if (st && st.touch) e.preventDefault(); });
  }

  // ---------------------------------------------------------------- global events
  function bindGlobalEvents() {
    document.addEventListener("keydown", e => {
      // show/hide the side panel from the keyboard
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && (e.code === "KeyB") && (inData() || landing())) {      // the empty landing has the header button, so it has the key too
        e.preventDefault(); e.stopPropagation();
        toggleDrawer();
        return;
      }
      // toolbar from the keyboard: F6 or Alt+0 (Esc goes back where the focus was)
      if (e.key === "F6" && !e.ctrlKey && !e.metaKey && !e.altKey) {
        const bar = Q1("#stbar");
        if (bar && bar.contains(document.activeElement)) {
          const pane = Q1("#sb-pane");
          if (_open && pane && !e.shiftKey) { e.preventDefault(); pane.focus(); return; }
          e.preventDefault(); leaveToolbar(); return;
        }
        if (focusToolbar()) e.preventDefault();
        return;
      }
      if ((e.code === "Digit0" || e.key === "0") && e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey) {
        if (focusToolbar()) e.preventDefault();
        return;
      }
      // side of the drawer from the keyboard
      if (e.altKey && e.shiftKey && !e.ctrlKey && !e.metaKey && (e.key === "ArrowLeft" || e.key === "ArrowRight") && inData() && !inTextField(e.target)) {
        e.preventDefault(); e.stopPropagation();
        setSide(e.key === "ArrowLeft" ? "left" : "right");
        return;
      }
      if (e.key !== "Escape" || e.defaultPrevented || /** @type {any} */ (e)._ctxWas) return;
      if (Q1("#stmenu") || Q1("#colpop") || (window.PALETTE && PALETTE.isOpen)) return;
      const calcin = /** @type {HTMLInputElement | null} */ (Q1("#calcin"));
      if (calcin && document.activeElement === calcin && calcin.value.trim().length > 0) return;      // Esc first clears the field
      if (document.querySelector("dialog[open]:not([data-page])") || Q1("#helppop:not([hidden])") || Q1("#uipset") || (Q1("#ctx") && !/** @type {HTMLElement} */ (Q1("#ctx")).hidden)) return;
      if (_open && sheet() && inData()) { e.preventDefault(); close(true); }       // the sheet replaces the workspace: Esc gives it back
    }, true);

    document.addEventListener("keydown", onBarKey);
    Q1("#stbar")?.addEventListener("focusin", e => {
      if (e.target instanceof HTMLElement && e.target.matches(".tb")) setRover(e.target);
    });

    document.addEventListener("pointerdown", e => {
      const m = Q1("#stmenu");
      if (m && !m.contains(/** @type {Node} */ (e.target)) && !(/** @type {Bag} */ (m)._anchor && /** @type {Bag} */ (m)._anchor.contains(e.target))) closeMenu(false);
    }, true);
    window.addEventListener("resize", () => {
      const o = _open; autoNarrow();
      if (o && !_open && inData() && Q1("#dfiles")?.contains(document.activeElement)) Q1("#sb-toggle")?.focus({ preventScroll: true });
      if (_open !== o) { if (_open && validTab(_tab) && _painted !== _tab) renderPane(_tab); updateButtons(); }
      applyLayout(); schedFit();
    });
    let wasData = false, lastTop = 0;
    // the view is hidden before "tpview" fires and a hidden element reads scrollTop 0: the scroll is followed as it happens
    document.addEventListener("scroll", e => { const t = /** @type {HTMLElement | null} */ (e.target); if (t && t.id === "sb-panels") lastTop = t.scrollTop; }, true);
    document.addEventListener("tpview", () => {
      const here = inDataOrOpening() || inFlow();
      if (wasData && !here && !landing()) { _away = { open: _open, top: lastTop }; _open = false; }        // leaving Dati hides the panel, remembering how it was (open or shut, scroll)
      else if (!wasData && here && _away) {                                                          // back in Dati: the panel returns as it was left (width and tool are kept in _w / _tab)
        _open = _away.open; _forced = false; _restore = false; autoNarrow();
        const top = _away.top; _away = null;
        FRAME.next(() => { const e = Q1("#sb-panels"); if (e) e.scrollTop = top; });
      }
      wasData = here;
      if (inFlow()) { flowTab(); if (sheet()) _open = false; renderPane("file"); }      // a sheet would cover the page
      else if (_dataTab) { if (_tab === "file") _tab = _dataTab; _dataTab = ""; }
      syncMode();
      if (_open && inData() && validTab(_tab) && _painted !== _tab) renderPane(_tab);
      applyLayout(); syncVisibility(); updateButtons(); fit();
    });
  }

  // LR / HR: the tools of the HR world appear when a high-resolution file is open
  function syncMode() {
    const m = isHrMode() ? "hr" : "lr";
    if (m === _mode) { syncVisibility(); schedFit(); return; }          // a button can appear with the first file of a kind (MS² search of a GC-MS file)
    const prevOpen = _open;
    _mode = m;
    loadState();
    applyWidth();
    syncVisibility();
    if (_open && validTab(_tab)) renderPane(_tab);
    else if (prevOpen && !_open) { /* the other world remembers its own state */ }
    applyLayout();
    refit();
    updateButtons();
    fit();
  }

  function init() {
    if (_mounted) return;
    _mounted = true;
    _mode = isHrMode() ? "hr" : "lr";
    loadState();
    window.CMD = CMD;
    buildBar();
    const x = Q1("#sb-x");
    if (x) x.onclick = () => close(true);
    const tg = Q1("#sb-toggle");
    if (tg) tg.onclick = () => toggleDrawer();
    const hd = Q1("#sidebar-resize-handle");
    if (hd) { hd.setAttribute("role", "separator"); hd.setAttribute("aria-orientation", "vertical"); hd.tabIndex = 0; hd.setAttribute("aria-label", t("side.resize.aria")); }
    watchWorkspace();
    saveState();                 // writes back only the valid fields: an old state (pinned, odd side or width) is cleaned
    bindResizer();
    bindSideDrag();
    bindAddLoss();
    bindGlobalEvents();
    dockCalc(true);
    prewarmAddLoss();
    const bar = Q1("#stbar");
    if (bar) FRAME.ro(bar, () => schedFit());
    if (document.fonts && document.fonts.ready) document.fonts.ready.then(fit);
    if (_open && (inData() || inFlow()) && validTab(_tab)) renderPane(_tab);
    applyLayout();
    updateButtons();
  }

  // Draw the landing before engine startup. init() later rebuilds the same bar.
  function primo() {
    document.querySelectorAll("header [data-ic]").forEach(e => {
      e.innerHTML = QICON.get(/** @type {HTMLElement} */ (e).dataset.ic, 16);
      e.querySelectorAll("svg").forEach((/** @type {Element} */ v) => { v.removeAttribute("aria-label"); v.removeAttribute("role"); v.setAttribute("aria-hidden", "true"); });
    });
    _mode = "lr";
    loadState();
    window.CMD = CMD;
    buildBar();
    applyLayout();
  }

  return {
    init, primo, commands: CMD,
    openMenu, closeMenu,
    setGrouping(/** @type {NonNullable<typeof grouping>} */ group) { grouping = group; if (_mounted) fit(); },
    // Search also lists commands displaced into menus.
    notInBar: () => CMD.filter(c => c.run && visible(c) && _dropped.has(c.item || c.id)),
    late: lateCmds,
    setTab: show, show, toggle, close, toggleDrawer,
    setSide, setWidth, dockCalc, announce,
    syncMode, syncHR: syncMode, fit,
    get labelLevel() { return _lvl; },
    get fitStats() { return _fitStats; },
    focusToolbar,
    isDataView: () => inData() || landing(),      // the tools dock in the side panel also in the empty landing
    /** @param {string} [id] */
    isOpen: id => _open && inData() && (id == null || (SUBS.includes(id) ? _tab === "addloss" && _sub === id : id === "calc" ? _tab === "addloss" && typeof CALCQUI !== "undefined" && !!CALCQUI.calcOpen && CALCQUI.calcOpen() : _tab === id)),
    get curSub() { return _sub; },
    setSub,
    get curTab() { return _tab; },
    get side() { return _side; },
    get width() { return effW(); },
    /** The list changed: an automatic width follows the longest name. */
    fitNames() { if (!_wUser && _namesW !== effW()) applyLayout(); },
    get open() { return _open && inData(); },
    get sheet() { return _open && inData() && sheet(); },
    get dockedWidth() { return _open && inData() && !sheet() ? effW() : 0; },
    byId, name, lab, visible, why,
    kw: (/** @type {Bag} */ c) => t(`cmd.${c.id}.kw`),
  };
})();

if (typeof window !== "undefined") {
  window.BARRA = BARRA;
  // quiet empty state of the side panels: the leaf of the file list (one drawing, cloned) and one short line
  const played = new Set();                                  // lines whose leaf already fell: a re-render rests at once
  const baseLeaf = document.querySelector("#fl-hint svg.leaf")?.cloneNode(true) || null;
  /** @type {any} */ (window).EMPTYLEAF = (/** @type {string} */ key) => {
    const box = document.createElement("div"), line = document.createElement("span"), src = baseLeaf || document.querySelector("#fl-hint svg.leaf");
    box.className = played.has(key) ? "empty-leaf muted rest" : "empty-leaf muted"; played.add(key); line.textContent = I18N.t(key);
    if (src) { const copy = /** @type {SVGSVGElement} */ (src.cloneNode(true)); copy.removeAttribute("style"); box.append(copy); }
    box.append(line);
    return box.outerHTML;
  };
}

if (typeof document !== "undefined") {
  if (/** @type {any} */ (window).QQ_FIRST_PAINT) {          // read by first-paint.js: only the bar is drawn now, init() comes with the engine (shell.js)
    BARRA.primo();
  } else if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => BARRA.init());
  } else {
    BARRA.init();
  }
}

// Move existing controls so that listeners and disclosure state survive sidebar changes.
function placeOpeningOptions() {
  const workQ = (/** @type {string} */ selector) => /** @type {HTMLElement} */ (document.querySelector(selector));
  const options = workQ("#opening-options"), links = document.getElementById("dlrow");
  const side = workQ("#sb-panel-file"), start = workQ("#start");
  const dock = workQ("#v-workspace").dataset.work === "landing" && !start.hidden
    && workQ("#samptab").hidden && workQ("#wtable").hidden && !side.hidden && workQ("#v-data").classList.contains("sb-open");
  if (dock === (options.parentElement === side)) return;
  if (dock) side.append(options);
  else workQ("#avvio-drop-info").after(options);
  if (!links) return;
  if (dock) workQ("#sb-pane").append(links);
  else options.after(links);
}
