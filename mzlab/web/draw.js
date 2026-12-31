// @ts-strict
// @ts-noany
// Draw uses bundled Ketcher for structures, arrows and labels offline. The user supplies the chemistry.
// OpenChemLib loads on first use for SMILES and logS. The engine provides logP, TPSA and counts.
// Classic scripts expose helpers through window.
import { mountMolecule } from "./disegno-scheda.js"; import { ask as askRust } from "./disegno-verifica.js";
import { shownPiece, mountSummary } from "./disegno-riepilogo.js";
import { applyFont, mountFont, redrawHidden } from "./disegno-font.js";
import { sideAutoHide, sideSlide } from "./disegno-pannelli.js"; import { mountBar } from "./disegno-barra.js"; import { mountRadical } from "./disegno-radicale.js"; import { mountVariable, variablesOf } from "./disegno-variabile.js";
import { mountTablet } from "./disegno-tablet.js"; import { mountNew } from "./disegno-nuovo.js"; import * as Pulito from "./disegno-pulito.js"; import { guardStorage } from "./disegno-storage.js"; import { rareParts } from "./disegno-rari.js"; import { watchLoad } from "./disegno-avvio.js";
import { initCerca, nameToSmiles, laidOut, beside, addUndoable, guardPaste, isNameLine, columnText } from "./disegno-cerca.js"; import { mountTint } from "./disegno-tinta.js";
import { fragmentItems } from "./disegno-frammenti.js"; import { cutBonds as cutWith, mountCutLine, fragmentPreview } from "./disegno-taglio.js"; import { mountMech, ketWithoutMech, addExportMech } from "./disegno-meccanismo.js";
import { labelMenu, copyRows } from "./disegno-copia.js"; import { logSImpossible } from "./solubility-check.js";
import { drawPrecision, formatDrawMass, mountPrecision, savePrecision } from "./disegno-precisione.js";
import { addFiles, mountImport } from "./disegno-file.js"; import { indigo, oneAtATime } from "./disegno-indigo.js"; import { wholeArrows } from "./disegno-steps-arrow.js"; import { ctxRow, ctxShow, copyText, menuAdd, menuFill, menuIds } from "./disegno-menu.js"; import { molfileOf } from "./disegno-molfile.js"; import { isElement, atomsOf, pieceOf, unitLabel, dots, labelsOf, labelsNow, formulaParts } from "./disegno-etichette.js"; import { partials, partialItems, bracketTools, pickBracket, deletePicked, drawPartials, plainSmiles, partialExport, ketWithoutPartials, addExportPartials, offsetByMark, setGhost } from "./disegno-parziali.js"; import { stamp, freshName, exportName } from "./disegno-nomi.js"; import { initAppunti } from "./disegno-appunti.js";
/** @type {any} */ let OCL = null;                         // OpenChemLib module (vendor bundle, untyped)
const loadOCL = async () => OCL || (OCL = await import("./vendor/openchemlib.js")); const NO_XY = { noCoordinates: true }; const descriptorsOf = async (/** @type {any} */ m) => JSON.parse(await askRust(JSON.stringify({ molfile: m.toMolfile() }), "descriptors"));   // logP, TPSA and donors/acceptors of a piece come from the engine (`descriptors/1`), the same numbers as the molecule panel; the property estimates read no 2D coordinates: inventing them takes seconds for a large molecule

const Q = (/** @type {string} */ s) => document.querySelector(s);
let AP = /** @type {any} */ (null);                       // clipboard and molecule selection for a finger (disegno-appunti.js), set when the editor is mounted
let K = /** @type {DrawKet} */ (null), starting = /** @type {Promise<DrawKet> | null} */ (null), restored = false, timer = /** @type {number | undefined} */ (undefined), startTimeout = /** @type {number | undefined} */ (undefined), reload = false, attempt = 0;
let onReady = () => {}; const everReady = /** @type {Promise<void>} */ (new Promise(r => { onReady = r; }));   // the first good start, whatever attempt it was

let fitOnShow = false;                                     // Ketcher started while Draw was hidden: its zoom is fitted once more when the page is shown
new MutationObserver(() => { const v = Q("#v-draw"); if (v.hidden) return; const zoom = fitOnShow; fitOnShow = false; if (K) setTimeout(() => { try { kFit(); if (zoom) fitZoom(K, Q("#kframe")); if (redrawHidden(K, Q("#kframe").contentDocument)) drawLabels(); } catch (_) { /* cosmetic */ } }, 100); }).observe(Q("#v-draw"), { attributes: true, attributeFilter: ["hidden"] });
let kldTimer = /** @type {number | undefined} */ (undefined), kldN = 0, retried = false;
function start() {
  if (starting) return starting;
  const fr = Q("#kframe");
  const me = ++attempt;                                    // an older attempt never touches the timer or `starting` of a newer one
  const p = starting = new Promise((resolve, reject) => {
    let done = false, unwatch = () => {};
    const end = () => { done = true; removeEventListener("message", on); fr.removeEventListener("load", loaded); unwatch(); if (me === attempt) clearTimeout(startTimeout); };
    const ready = () => { end(); K = oneAtATime(fr.contentWindow.ketcher); resolve(K); };
    const on = (/** @type {MessageEvent} */ e) => { if (!done && e.source === fr.contentWindow && e.data && e.data.type === "ketcher-ready") ready(); };
    addEventListener("message", on);
    const fail = () => { if (done) return; end(); reject(new Error(I18N.t(navigator.onLine === false ? "draw.error.ketcherOffline" : "draw.error.ketcherNotStarted"))); };
    const watch = (/** @type {boolean} */ renew = false) => { unwatch(); unwatch = watchLoad(fr, fail, renew); };
    const early = () => { try { mountTablet(/** @type {Document} */ (fr.contentDocument)); } catch (_) { /* not ready */ } }, loaded = () => { watch(); early(); };
    if (Q("#v-draw").hidden) fitOnShow = true;
    Q("#v-draw").classList.add("kpre");                    // while the page is hidden it is laid out off screen at full size (app.css): Ketcher fits its bars to a real size
    Q("#kload").hidden = false; Q("#kfail").hidden = true; dnote(""); const km = Q("#kfail span"); if (km) km.textContent = I18N.t("draw.error.ketcherNotStarted");
    const dots = Q("#kld-dots");
    if (dots) {
      kldN = 0; [...dots.children].forEach(d => { d.style.visibility = "hidden"; });
      clearInterval(kldTimer);
      kldTimer = setInterval(() => {
        kldN = (kldN + 1) % 4;
        [...dots.children].forEach((d, i) => { d.style.visibility = i < kldN ? "visible" : "hidden"; });
      }, 400);
    }
    // first-paint.js already started the frame on a direct #/draw address (and may have seen the ready message before this listener existed)
    if (reload) { reload = false; restored = false; /** @type {any} */ (window).MZLAB_KETCHER_READY = false; guardStorage(); fr.removeAttribute("loading"); fr.src = "static/vendor/ketcher/index.html"; watch(true); }   // «Try again»: the frame is loaded anew
    else if (!fr.getAttribute("src")) { fr.removeAttribute("loading"); fr.src = "static/vendor/ketcher/index.html"; watch(true); }
    else queueMicrotask(watch); if (navigator.onLine === false && !(/** @type {any} */ (window).MZLAB_KETCHER_READY)) fetch("static/vendor/ketcher/index.html").then(r => { if (!r.ok) fail(); }, fail); // started by first-paint.js; probe when offline since watchLoad skips about:blank
    early(); fr.addEventListener("load", loaded, { once: true });   // before Ketcher focuses its clipboard textarea
    // a slow first download must not break the editor for good: after the wait the attempt is dropped and the next call (Quick draw, export, the tab) starts it again
    clearTimeout(startTimeout);
    startTimeout = setTimeout(fail, 60000);
    if (/** @type {any} */ (window).MZLAB_KETCHER_READY && fr.contentWindow.ketcher) ready();
  });
  // the editor stays invisible (.kwait) until hideMacro and the first fit are done: Ketcher's native bars would otherwise show and then jump
  fr.classList.add("kwait");
  p.finally(() => { clearInterval(kldTimer); }).catch(() => {});
  const whole = starting = p.then(async k => { mountTablet(/** @type {Document} */ (fr.contentDocument)); await window.nbEnsure(); Pulito.mount({ K: () => K, save: doExport }); await restore(); await Pulito.markSaved(); k.editor.subscribe("change", () => { summary.invalidate(); clearTimeout(timer); timer = setTimeout(() => { if (kVar) kVar.fit(); changed(); }, 500); FRAME.next(drawLabels); exwarn(""); });      // a change makes «Nothing to export» stale
    k.editor.subscribe("selectionChange", () => FRAME.next(showInfo));
    hideMacro(fr); applyFont(k); fitZoom(k, fr); changed(); drawLabels(); frameExtras(fr); mountCut(fr); mountNew(/** @type {Document} */ (fr.contentDocument), k); dnote("");
    [150, 700].forEach(ms => setTimeout(drawLabels, ms));                 // Ketcher redraws its canvas after the first fit: the labels (formula, mass) of the saved options are put back on
    const doc = fr.contentDocument;
    if (doc && doc.body) mountImport(doc, k, { t: (key, p) => I18N.t(key, p), note: dnote, told: window.sayLoading, isName: isNameLine, column: columnText, done: () => { fitZoom(k, fr); if (window.toast) toast(I18N.t("draw.import.done")); dnote(""); } });
    onReady(); return k; });
  // a failure before or after Ketcher is ready: the next start() is a new attempt on a frame loaded anew, so «Try again» always does something
  whole.catch(e => { console.error(e); if (me !== attempt) return; K = null; starting = null; reload = true; const km = Q("#kfail span"); if (km) km.textContent = I18N.t(navigator.onLine === false ? "draw.error.ketcherOffline" : "draw.error.ketcherNotStarted"); Q("#kload").hidden = true; Q("#kfail").hidden = false; if (retried) { const rb = Q("#kfail-retry"); rb.focus(); FRAME.next(() => FRAME.next(() => { if (!Q("#kfail").hidden && document.activeElement === document.body) rb.focus(); })); } retried = false; });   // never Ketcher's raw English: the cause stays in the console; the frame stays hidden under the notice
  whole.then(() => FRAME.next(() => FRAME.next(() => fr.classList.remove("kwait"))), () => {});
  whole.finally(() => FRAME.next(() => FRAME.next(() => { if (me === attempt) { Q("#kload").hidden = true; Q("#v-draw").classList.remove("kpre"); } }))).catch(() => {});
  return whole;
}
// Ketcher's macromolecule mode (peptides, RNA, DNA) is not needed here and confuses: its switch is hidden
/** @type {ReturnType<typeof mountVariable> | null} */ let kVar = null;
/** @type {ReturnType<typeof mountBar> | null} */ let kBar = null;                                                           // drop-down toolbar (disegno-barra.js), null = Ketcher's own bars
// zoom in / zoom out / reset (100 % and centred) next to the centre button: buttons, no plain-key shortcuts (Ketcher uses «+» and «-» for the charge)
function addZoomButtons(/** @type {Document} */ d, /** @type {HTMLIFrameElement} */ fr, /** @type {HTMLElement} */ fullBtn, /** @type {HTMLElement} */ btn) {
  const ZB = /** @type {[string, string, string, () => void][]} */ ([["zoom-in-tp", "draw.zoom.in", '<circle cx="11" cy="11" r="7"/><path d="M21 21l-5-5M8 11h6M11 8v6"/>', () => stepZoom(1.25)],
              ["zoom-out-tp", "draw.zoom.out", '<circle cx="11" cy="11" r="7"/><path d="M21 21l-5-5M8 11h6"/>', () => stepZoom(0.8)],
              ["zoom-reset-tp", "draw.zoom.reset", '<circle cx="11" cy="11" r="7"/><path d="M21 21l-5-5"/><text x="11" y="13.6" font-size="7" text-anchor="middle" fill="currentColor" stroke="none" font-family="sans-serif">1:1</text>', () => { fitZoom(K, fr); drawLabels(); }]]);
  let after = btn;
  ZB.forEach(([id, key, ico, fn]) => {
    if (d.querySelector('[data-testid="' + id + '"]')) return;
    const b = d.createElement("button");
    b.setAttribute("data-testid", id); b.setAttribute("type", "button");
    b.setAttribute("title", I18N.t(key)); b.setAttribute("aria-label", I18N.t(key));
    b.className = fullBtn.className;
    b.innerHTML = '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false">' + ico + '</svg>';
    b.onclick = fn;
    after.after(b); after = b;
  });
}
// the «Show panels» pill (outside the iframe, top right) is centred on the top bar; the bar keeps a free strip under it so no button is covered (icon only on a narrow editor)
function placePill(/** @type {Document} */ d) {
  const pill = document.querySelector("#side-toggle"), corner = document.querySelector("#side-corner"), top = d.querySelector('[class*="App-module_top"]');
  if (!pill || !corner || !top) return false;
  const inCorner = pill.parentNode === corner && pill.offsetWidth > 0, w = /** @type {Window} */ (d.defaultView), root = d.documentElement;
  const set = (/** @type {boolean} */ ico) => { pill.classList.toggle("ico", ico); root.style.setProperty("--tpill", inCorner ? pill.offsetWidth + 14 + "px" : "0px"); };
  // the bar's controls do not shrink: measured in one row, they must end before the pill. If not, the pill keeps its icon only; if still not, the bar wraps
  const over = () => Math.max(0, ...[...top.querySelectorAll("button,[data-testid=zoom-selector]")].map(b => b.getBoundingClientRect()).filter(r => r.width > 0).map(r => r.right)) > w.innerWidth - (inCorner ? pill.offsetWidth + 14 : 0);
  const was = root.hasAttribute("data-tp-wrap");
  root.removeAttribute("data-tp-wrap"); set(false);
  if (over()) { set(inCorner); if (over()) root.setAttribute("data-tp-wrap", ""); }
  const tb = top.getBoundingClientRect();
  corner.style.top = Math.max(0, Math.round(tb.top + (tb.height - pill.offsetHeight) / 2)) + "px";
  return was !== root.hasAttribute("data-tp-wrap");                       // the bar changed height: the side toolbars are fitted again
}
let kFit = () => {}, sideGap = 330;                                        // re-fits the side toolbars of Ketcher (set by hideMacro); page minus frame width with the side cards shown
function hideMacro(/** @type {HTMLIFrameElement} */ fr) {
  try {
    const d = /** @type {Document} */ (fr.contentDocument), st = d.createElement("style"); guardPaste(d, () => dnote(I18N.t("draw.quick.notFound")));
    // the buttons of Ketcher are small (32 px): the four toolbars are enlarged (CSS zoom, so the menus that open from them grow too). The size follows the room:
    // the side toolbars need ~655 px of height at normal size, the top one ~910 px of width (its help / about buttons are hidden: the program has its own help)
    st.textContent = '[data-testid="help-button"],[data-testid="about-button"]{display:none!important}' +
      '[class*="App-module_top"]{zoom:var(--ktz,1.1);flex-wrap:nowrap!important;padding-right:var(--tpill,0px)!important}' +
      '[class*="App-module_top"] kbd{display:none!important}' + '[class*="App-module_top"]{height:40px!important;gap:0!important}[class*="App-module_top"] button{width:32px;height:32px;padding:4px}' +   // Ketcher grows its top bar (64 px, 40 px buttons) from a 1920 px frame: it keeps the 1024-1919 px size, whatever the side cards do
      '[data-testid="fullscreen-mode-button"],[data-testid="center-struct-button"],[data-testid="zoom-in-tp"],[data-testid="zoom-out-tp"],[data-testid="zoom-reset-tp"]{display:inline-flex!important;align-items:center;justify-content:center}' +
      '[data-testid="fullscreen-mode-button"] svg,[data-testid="center-struct-button"] svg,[data-testid="zoom-in-tp"] svg,[data-testid="zoom-out-tp"] svg,[data-testid="zoom-reset-tp"] svg{margin:0!important;display:block}' +
      '[class*="LeftToolbar-module_root"],[class*="RightToolbar-module_root"],[class*="BottomToolbar-module_root"]{zoom:var(--ksz,1.3)}' +
      // the quick rings (Ketcher's bottom bar) become a column on the far left: the bottom row disappears and the canvas gets the whole height
      '[class*="App-module_app"]{grid-template-columns:auto auto minmax(0,1fr) auto!important;grid-template-rows:auto minmax(0,1fr)!important;' +
      'grid-template-areas:"toolbar-top toolbar-top toolbar-top toolbar-top" "toolbar-bottom toolbar-left canvas toolbar-right"!important}' +
      '[class*="App-module_app"] [class*="BottomToolbar-module_root"]{flex-direction:column!important;flex-wrap:nowrap!important;align-self:start;height:auto!important;width:auto!important;padding:8px 0 8px 8px!important;margin:0!important}' +
      '[class*="App-module_app"] [class*="BottomToolbar-module_group"]{flex-direction:column!important;height:auto!important;width:auto!important}' +
      '[class*="App-module_top"] [data-testid="select-drop-down-button"] { width: 28px !important; min-width: 28px !important; max-width: 28px !important; height: 28px !important; min-height: 28px !important; max-height: 28px !important; overflow: hidden !important; border-radius: 4px; align-self: center; padding: 0 !important; margin: 0 !important; display: block !important; box-sizing: border-box !important; flex-shrink: 0 !important; } ' +
      '[class*="App-module_top"] [data-testid="select-drop-down-button"] > button { width: 28px !important; min-width: 28px !important; max-width: 28px !important; height: 28px !important; min-height: 28px !important; max-height: 28px !important; padding: 0 !important; margin: 0 !important; border-radius: 4px; display: flex !important; align-items: center !important; justify-content: center !important; box-sizing: border-box !important; border: none !important; flex-shrink: 0 !important; } ' +
      '[class*="App-module_top"] [data-testid="select-drop-down-button"] > button svg { width: 16px !important; min-width: 16px !important; height: 16px !important; min-height: 16px !important; margin: 0 !important; padding: 0 !important; flex-shrink: 0 !important; display: block !important; position: static !important; } ' +
      '[class*="App-module_top"] [data-testid="select-drop-down-button"] > svg { display: none !important; width: 0 !important; height: 0 !important; opacity: 0 !important; } ' +
      '[class*="App-module_top"] [data-testid="hand"], [class*="App-module_top"] [data-testid="erase"], [class*="App-module_top"] [data-testid="text"] { width: 28px !important; min-width: 28px !important; max-width: 28px !important; height: 28px !important; min-height: 28px !important; max-height: 28px !important; display: flex !important; align-items: center !important; justify-content: center !important; align-self: center !important; border-radius: 4px !important; padding: 0 !important; margin: 0 !important; box-sizing: border-box !important; flex-shrink: 0 !important; } [class*="App-module_top"] :is([data-testid="hand"],[data-testid="erase"],[data-testid="text"])>svg{position:static!important} ' +
      '@media (pointer:coarse){[class*="App-module_top"] :is([data-testid="undo"],[data-testid="redo"],[data-testid="hand"],[data-testid="erase"],[data-testid="text"],[data-testid="select-drop-down-button"],[data-testid="select-drop-down-button"]>button){width:max(28px,calc(34px / var(--ktz,1)))!important;min-width:max(28px,calc(34px / var(--ktz,1)))!important;max-width:none!important;height:max(28px,calc(34px / var(--ktz,1)))!important;min-height:max(28px,calc(34px / var(--ktz,1)))!important;max-height:none!important}} ';   // 34 px for a finger: --ktz stays 1 when the side panel narrows the frame

    // Move Hand, Select, Erase, Text to top toolbar right after Cut
    const cutBtn = d.querySelector('[class*="App-module_top"] [data-testid="cut-button"]');
    const hrCut = cutBtn ? cutBtn.nextElementSibling : null;
    const hand = d.querySelector('[data-testid="left-toolbar-buttons"] [data-testid="hand"]');
    const selectDrop = d.querySelector('[data-testid="left-toolbar-buttons"] [data-testid="select-drop-down-button"]');
    const erase = d.querySelector('[data-testid="left-toolbar-buttons"] [data-testid="erase"]');
    const text = d.querySelector('[data-testid="left-toolbar-buttons"] [data-testid="text"]');

    if (hrCut && hand && selectDrop && erase && text) {
      const hrNew = d.createElement("hr"); hrNew.className = hrCut.className;
      hrCut.after(hand, selectDrop, erase, text, hrNew);
    }
    const left = d.querySelector('[class*="LeftToolbar-module_buttons"]');
    if (left) {
      [...left.children].forEach(g => { if (!g.querySelector("[data-testid]")) g.remove(); });
    }

    // Add Center Structure button next to fullscreen button in top bar
    const fullBtn = d.querySelector('[class*="App-module_top"] [data-testid="fullscreen-mode-button"]');
    if (fullBtn && !d.querySelector('[data-testid="center-struct-button"]')) {
      const btn = d.createElement("button");
      btn.setAttribute("data-testid", "center-struct-button");
      btn.setAttribute("title", I18N.t("draw.center.title"));
      btn.className = fullBtn.className;
      btn.innerHTML = '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="7"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/><circle cx="12" cy="12" r="1.5" fill="currentColor"/></svg>';
      btn.onclick = () => {
        const st = K && K.editor && K.editor.struct();
        if (st && !st.isBlank() && typeof K.editor.centerStruct === "function") {
          K.editor.centerStruct();
          drawLabels();
        }
      };
      fullBtn.after(btn);
      addZoomButtons(d, fr, fullBtn, btn);
    }

    // Context menu on canvas / molecule (right click, ContextMenu key or Shift+F10; closes on a click or Esc inside the Ketcher document too)
    let ctxGen = 0;
    /** @type {HTMLElement | null} */ let moreBack = null;                // the «more actions» button when it was used from the keyboard: the menu takes the focus, Esc gives it back
    AP = initAppunti(d, K, fr, { molfile: ids => /** @type {any} */ (pieceMolfile(ids)) });
    const openCtx = async (/** @type {any} */ ev, /** @type {boolean} */ kbd) => {
      const back = moreBack; moreBack = null; if (back) kbd = true;
      const st = K && K.editor && K.editor.struct();
      const blank = !st || st.isBlank();
      if (!st || (blank && !AP.has())) return;                           // an empty canvas has a menu only to paste what was copied
      const hl = blank ? null : labelHit(ev); if (hl) { ev.preventDefault(); ev.stopPropagation(); labelMenu(ev, hl, massOf(hl), fr, kbd); return; }      // right click on the label under a molecule
      ev.preventDefault();
      ev.stopPropagation();
      const gen = ++ctxGen;                                              // the newest right click wins: an older one still waiting for Indigo neither fills nor shows the menu
      // a long press with a finger on a molecule that is not selected selects the whole molecule first (the menu then acts on it)
      const fromTouch = Date.now() - ((/** @type {any} */ (d.defaultView)).__tpLong || 0) < 400;
      if (fromTouch && !blank && !(K.editor.selection() || {}).atoms) { const mol = AP.moleculeAt(ev); if (mol) AP.selectMolecule(mol); }
      const sel = K.editor.selection() || {};
      const set = new Set(sel.atoms || []);
      (sel.bonds || []).forEach((/** @type {number} */ id) => { const b = st.bonds.get(id); if (b) { set.add(b.begin); set.add(b.end); } });
      /** @type {any} */ let smi = "";
      if (set.size) { try { smi = await pieceSmiles([...set]); } catch (_) {} }
      if (!set.size && !smi && !blank) { try { smi = plainSmiles(await indigo(() => K.getSmiles())); } catch (_) {} }
      const frRect = fr.getBoundingClientRect();
      const mx = frRect.left + ev.clientX, my = frRect.top + ev.clientY;
      const m = Q("#ctx"); if (!m || gen !== ctxGen) return;
      if (await menuFill(m, { K, ev, sel, atoms: set, bonds: [...(sel.bonds || [])], whole: !set.size, blank, touch: fromTouch, smiles: smi, x: mx, y: my, kbd }) && gen === ctxGen) { ctxShow(m, mx, my, 240, kbd); if (back) m._ret = back; }
    };
    let kbdCtxAt = 0;                                                    // the ContextMenu key also raises a native contextmenu event: only the first one opens
    d.addEventListener("contextmenu", (/** @type {MouseEvent} */ ev) => { if (/** @type {Element} */ (ev.target).closest?.("#tp-bar")) return; /* a palette button opens its own menu */ if (Date.now() - kbdCtxAt < 300) { ev.preventDefault(); ev.stopPropagation(); return; } openCtx(ev, false); }, true);
    d.addEventListener("mousedown", (/** @type {MouseEvent} */ ev) => { const m = Q("#ctx"); if (m) m.hidden = true; if (ev.button === 0 && pickBracket(K, ev)) FRAME.next(drawLabels); }, true);   // a click on a bracket line picks it
    d.addEventListener("keydown", (/** @type {KeyboardEvent} */ ev) => {
      const m = Q("#ctx");
      if (ev.key === "Escape") { if (m) m.hidden = true; return; }
      if ((ev.key === "Delete" || ev.key === "Backspace") && deletePicked(K)) { ev.preventDefault(); ev.stopPropagation(); return; }   // the picked bracket, not Ketcher's selection
      if (ev.key === "ContextMenu" || (ev.key === "F10" && ev.shiftKey)) {
        ev.preventDefault(); kbdCtxAt = Date.now();
        const w = /** @type {Window} */ (d.defaultView);
        openCtx({ clientX: w.innerWidth / 2, clientY: w.innerHeight / 2, preventDefault() {}, stopPropagation() {} }, true);
      }
    }, true);
    const fit = () => {
      const w = /** @type {Window} */ (d.defaultView).innerWidth, h = /** @type {Window} */ (d.defaultView).innerHeight, coarse = /** @type {Window} */ (d.defaultView).matchMedia("(pointer:coarse)").matches, root = d.documentElement;
      if (!Q("#v-draw").classList.contains("noside")) sideGap = Math.max(0, innerWidth - w);      // button size follows the page, not the frame: hiding the side cards must not enlarge the icons
      root.style.setProperty("--ktz", String(Math.max(1, Math.min(coarse ? 1.3 : 1.05, (Math.min(w, innerWidth - sideGap) - 24) / 1020)).toFixed(3)));
      // the side columns (rings, tools, atoms) grow as much as the height allows: measured at zoom 1, because the visible buttons depend on the choice of tools
      root.style.setProperty("--ksz", "1");
      const need = Math.max(300, ...['[class*="LeftToolbar-module_buttons"]', '[class*="RightToolbar-module_buttons"]', '[class*="BottomToolbar-module_group"]']
        .map(q => { const e = d.querySelector(q); return e ? e.scrollHeight + 16 + (q.includes("Left") ? (d.getElementById("tp-bar")?.offsetHeight || 0) : 0) : 0; }));
      const top = d.querySelector('[class*="App-module_top"]'), th = top ? top.getBoundingClientRect().height : 46;
      root.style.setProperty("--ksz", String(Math.max(1, Math.min(coarse ? 1.55 : 1.2, (h - th - 24) / need)).toFixed(3)));
    };
    const fit0 = fit; kFit = () => { fit0(); if (placePill(d)) fit0(); };
    kFit(); /** @type {Window} */ (d.defaultView).addEventListener("resize", () => kFit());
    // Ketcher can change the button set after the frame resize has already been measured.
    const bar = d.querySelector('[class*="App-module_top"]');
    if (bar) new MutationObserver(() => {
      if (bar.scrollWidth > bar.clientWidth) kFit();
    }).observe(bar, { childList: true, subtree: true });
    d.head.appendChild(st);
    const changed = () => { if (kBar) kBar.sync(); FRAME.next(drawLabels); };
    const rad = mountRadical({ d, K: () => K, changed });
    const vb = mountVariable({ d, K: () => K, changed, note: k => (window.toast ? toast(I18N.t(k)) : dnote(I18N.t(k))), others: () => rad.off() }); setGhost(vb.ghost); kVar = vb;   // variable bond on a ring (disegno-variabile.js)
    kBar = mountBar(d, k => I18N.t(k), { radical: { run: () => { vb.off(); rad.run(); }, on: rad.on }, variable: { run: vb.run, on: vb.on }, ...bracketTools(() => K, fragHelpers, () => { vb.off(); rad.off(); }, changed) },
      (at, back) => { moreBack = back || null; d.body.dispatchEvent(new (/** @type {any} */ (d.defaultView)).MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: at.right + 6, clientY: at.top })); });
    applyTools(); mountTint(d);
  } catch (_) { /* not critical */ }
}
// ------------------------------------------------------------------ which tools of Ketcher are shown (choice of the student, kept in this browser)
// Each group lists data-testid of Ketcher's buttons. Default: what is needed to draw structures and transformation pathways;
// the rest (stereochemistry, S/R groups, biology, mapping ...) is one click away in the «Strumenti dell'editor» card.
// Note: Hand, Selection, Eraser, Text are in the top toolbar (always on). Shapes and images are always on.
/** @type {any[]} */
const TOOLS = [
  ["rings", true, ["bottom-toolbar"]],
  ["react", true, ["reaction-plus", "arrows-drop-down-button"]],
  ["chain", true, ["chain"]],
  ["tidy", true, ["Layout button", "Clean Up button"]],
  ["file", true, ["open-file-button", "save-file-button"]],
  ["arom", false, ["Aromatize button", "Dearomatize button", "Add/Remove explicit hydrogens button"]],
  ["stereo", false, ["enhanced-stereo", "Calculate CIP button"]],
  ["groups", false, ["sgroup", "rgroup-drop-down-button"]],
  ["calc", false, ["Check Structure button", "Calculated Values button", "3D Viewer button"]],
  ["map", false, ["reaction-mapping-tools-drop-down-button"]],
  ["atoms", false, ["any-atom", "extended-table"]],
  ["bio", false, ["create-monomer", "polymer-toggler"]],
];
const TKEY = typeof NOMI !== "undefined" ? NOMI.KEY("draw.tools") : "qqq.draw.tools"; // kept from the old name: renaming it would lose the users' data
function toolChoice() {
  const saved = lsObj(TKEY);
  return Object.fromEntries(TOOLS.map(([k, on]) => [k, k in saved ? !!saved[k] : on]));
}
function applyTools() {
  const ch = toolChoice();
  const off = TOOLS.filter(([k]) => !ch[k]).flatMap(t => t[2]).map(id => `[data-testid="${id}"]`);
  try {
    const d = Q("#kframe").contentDocument; if (!d || !d.head) return;
    let st = d.getElementById("tp-tools"); if (!st) { st = d.createElement("style"); st.id = "tp-tools"; d.head.appendChild(st); }
    st.textContent = off.length ? off.join(",") + "{display:none!important}" : "";
    // a group of the side toolbars whose buttons are all hidden would stay as an empty white box: it is hidden too
    const w = /** @type {Window} */ (d.defaultView); rareParts(w, ch);
    d.querySelectorAll('[class*="LeftToolbar-module_buttons"] > *, [class*="RightToolbar-module_buttons"] > *').forEach((/** @type {HTMLElement} */ g) => {
      g.style.display = "";
      const bs = g.matches("[data-testid]") ? [g] : [...g.querySelectorAll("[data-testid]")];          // a bare button (periodic table) is its own group
      if (bs.length === 0 || bs.every(b => b.getClientRects().length === 0)) g.style.display = "none";   // no box = hidden by the sheet or by a parent
    });
    if (kBar) kBar.update(ch);
    kFit();
  } catch (_) { /* editor not loaded yet: applied when it starts */ }
}
function toolCard() {
  const box = Q("#tools-body"); if (!box) return;
  const ch = toolChoice();
  box.innerHTML = TOOLS.map(([k]) => `<div style="margin:2px 0"><label><input type="checkbox" data-t="${k}" ${ch[k] ? "checked" : ""}> ${I18N.t(`draw.tools.${k}`)}</label></div>`).join("") +
    '<div class="bar" style="margin-top:6px"><button type="button" id="tools-all">' + I18N.t("draw.tools.showAll") + '</button><button type="button" id="tools-def">' + I18N.t("draw.tools.essentialOnly") + '</button></div>';
  const save = (/** @type {Record<string, boolean>} */ o) => { try { localStorage.setItem(TKEY, JSON.stringify(o)); } catch (_) { /* this tab only */ } applyTools(); toolCard(); };
  box.querySelectorAll("input[data-t]").forEach((/** @type {HTMLInputElement} */ i) => i.onchange = () => save({ ...toolChoice(), [/** @type {string} */ (i.dataset.t)]: i.checked }));
  Q("#tools-all").onclick = () => save(Object.fromEntries(TOOLS.map(([k]) => [k, true])));
  Q("#tools-def").onclick = () => { try { localStorage.removeItem(TKEY); } catch (_) { /* nothing saved */ } applyTools(); toolCard(); };
}
toolCard(); mountFont(Q("#font-body"), () => K, k => I18N.t(k));
// Zoom preset: 100%. Re-centres if there is content.
function fitZoom(/** @type {DrawKet} */ k, /** @type {HTMLIFrameElement} */ fr) {
  try {
    if (typeof k.editor.zoom !== "function") return;
    k.editor.zoom(1);
    try { k.editor.event.zoomChanged.dispatch(); } catch (_) { /* the «100 %» label of Ketcher is only updated by this event */ }
    const st = k.editor.struct();
    if (st && !st.isBlank() && typeof k.editor.zoomAccordingContent === "function") { k.editor.zoomAccordingContent(st); k.editor.centerStruct(); }
  } catch (_) { /* default zoom */ }
}
function stepZoom(/** @type {number} */ f) {
  try {
    const e = K && K.editor; if (!e || typeof e.zoom !== "function") return;
    e.zoom(Math.min(4, Math.max(0.2, e.zoom() * f)));
    try { e.event.zoomChanged.dispatch(); } catch (_) { /* the zoom label of Ketcher is only updated by this event */ }
    drawLabels();
  } catch (_) { /* default zoom */ }
}
async function restore() {
  if (restored || !K) return;
  restored = true;
  if (typeof NB !== "undefined" && NB.ket) { try { await K.setMolecule(NB.ket); } catch (_) { /* old or empty drawing */ } }
  drawLabels();
}
async function changed() {
  if (!K) return;
  let ket = "";
  try { ket = await K.getKet(); } catch (_) { return; }
  { const f = document.activeElement; if (f && f.closest && f.closest("#v-draw aside")) Q("#kframe").scrollIntoView({ block: "start" }); }       // a change made from the cards (Quick draw) on a stacked tablet layout: bring the canvas into view
  drawLabels();                                                          // the labels drawn right at a change can miss the structure Ketcher is still adding (Quick draw, paste): this one runs when it has settled
  try { if (!NB.ket && K.editor.struct().isBlank()) return; } catch (_) { /* no isBlank: save as before */ }       // nothing drawn and nothing saved: no empty notebook entry
  NB.ket = ket; nbSave();
  Pulito.check(ket);
  showInfo();
}
// small warning line under the SMILES field (invalid SMILES, Ketcher not started); empty = hidden
const dnote = (/** @type {string} */ msg) => { const w = Q("#smi-warn"); w.textContent = msg || ""; w.hidden = !msg; };

// ------------------------------------------------------------------ SMILES of the selection and property estimates
// Indigo converts each connected piece to SMILES for OpenChemLib. Implicit H closes cut valences.
/** @param {Set<number> | null} [only] */ function pieces(only) {
  const st = K.editor.struct(), ids = [...st.atoms.keys()].filter(i => !only || only.has(i)), up = new Map(ids.map(i => [i, i]));
  const root = (/** @type {number} */ i) => { while (up.get(i) !== i) { up.set(i, up.get(up.get(i))); i = up.get(i); } return i; };
  st.bonds.forEach((/** @type {DrawKet} */ b) => { if (up.has(b.begin) && up.has(b.end)) { const a = root(b.begin), c = root(b.end); if (a !== c) up.set(a, c); } });
  const groups = new Map();
  ids.forEach(i => { const r = root(i); if (!groups.has(r)) groups.set(r, []); groups.get(r).push(i); });
  const out = [...groups.values()].map(g => ({ ids: g, x: Math.min(...g.map((/** @type {number} */ i) => st.atoms.get(i).pp.x)), y: Math.min(...g.map((/** @type {number} */ i) => st.atoms.get(i).pp.y)) }));
  return out.sort((a, b) => a.x - b.x || a.y - b.y);
}
/** @param {number[]} ids @param {Set<number>} [noCharge] */ const pieceMolfile = (ids, noCharge) => molfileOf(K.editor.struct(), ids, noCharge, isElement);
// a piece whose conversion does not answer within SMILES_MS gives no SMILES
const SMILES_MS = 20000;
/** @param {number[]} ids @param {Set<number>} [noCharge] */ async function pieceSmiles(ids, noCharge) {
  const mf = molfileOf(K.editor.struct(), ids, noCharge, l => l === "*" || isElement(l)); if (!mf) return null;
  try {
    const r = await Promise.race([indigo(() => K.structService.convert({ struct: mf, output_format: "chemical/x-daylight-smiles" }, {})), new Promise((_, ko) => setTimeout(() => ko(new Error("timeout")), SMILES_MS))]);
    return String(r.struct || "").trim().split(/\s+/)[0] || null;
  } catch (_) { return null; }
}
// Neutral form of a charged piece: drop |net charge| charges of the same sign from atoms that can take the H back (COO- -> COOH, NH3+ -> NH2,
// pyridinium NH+ -> pyridine). A charge that cannot be dropped (quaternary ammonium, O+ ...) is permanent: null. Nitro and N-oxide groups (+ and -
// together, net 0) are never touched.
const VMAX = /** @type {Record<string, number>} */ ({ N: 3, O: 2, S: 2, P: 3 });
function neutralPlan(/** @type {number[]} */ ids, /** @type {number} */ q) {
  const st = K.editor.struct(), set = new Set(ids), bs = new Map(ids.map(i => [i, 0]));
  st.bonds.forEach((/** @type {DrawKet} */ b) => { if (set.has(b.begin) && set.has(b.end)) { const o = b.type === 1 ? 1 : b.type === 2 ? 2 : b.type === 3 ? 3 : 1.5; bs.set(b.begin, /** @type {number} */ (bs.get(b.begin)) + o); bs.set(b.end, /** @type {number} */ (bs.get(b.end)) + o); } });
  const ok = ids.filter(i => { const a = st.atoms.get(i); return a.charge && Math.sign(a.charge) === Math.sign(q) && Math.abs(a.charge) === 1 && VMAX[a.label] && /** @type {number} */ (bs.get(i)) <= VMAX[a.label] + 0.01; });
  return ok.length >= Math.abs(q) ? new Set(ok.slice(0, Math.abs(q))) : null;
}
// the cut tool (disegno-taglio.js): the mode of the «Bond cuts» card, the cut line over the frame, the status line with the pieces
const cutMode = () => { const r = /** @type {HTMLInputElement | null} */ (document.querySelector("input[name=cut-mode]:checked")); return r ? r.value : "homolytic"; };
async function doCut(/** @type {number[]} */ bids, /** @type {{ x: number, y: number }} */ at) {
  const pick = (/** @type {{ text: string, run: () => void }[]} */ rows) => { const m = Q("#ctx"); m.innerHTML = ""; rows.forEach(r => ctxRow(m, r.text, () => { m.hidden = true; r.run(); })); ctxShow(m, at.x, at.y, 360, false); };
  Q("#cut-note").textContent = await cutWith(K, bids, cutMode(), fragHelpers, pick).catch(() => I18N.t("draw.frag.off"));
  FRAME.next(drawLabels);
}
let cutLine = /** @type {{ off: () => void } | null} */ (null);
let mech = /** @type {{ off: () => void, draw: (svg: SVGSVGElement, sc: number) => void } | null} */ (null);   // mechanism arrows (disegno-meccanismo.js)
function mountCut(/** @type {HTMLIFrameElement} */ fr) { if (!cutLine) cutLine = mountCutLine({ frame: fr, button: Q("#cut-line"), K: () => K, cut: doCut, preview: (n, g) => { Q("#cut-note").textContent = n ? I18N.t(g ? "draw.cut.preview" : "draw.cut.preview.ring", { n }) : ""; } }); if (!mech) { mech = mountMech({ frame: fr, K: () => K, h: fragHelpers, root: Q("#mech-card") }); FRAME.next(drawLabels); } }
const fragHelpers = { pieces: () => pieces(), pieceMolfile: (/** @type {number[]} */ ids) => pieceMolfile(ids), t: /** @type {(k: string, p?: Record<string, unknown>) => string} */ ((k, p) => I18N.t(k, p)), copy: (/** @type {string} */ s) => { copyText(s); },
  label: async (/** @type {number[]} */ ids, /** @type {string} */ delta) => { const st = K.editor.struct(), r = await labelsNow({ structures: [atomsOf(st, ids)], arrows: [], deltas: [delta] }), d = r && r.structures[0]; return d && !d.error ? { formula: d.text, mass: massOf({ ...d, q: d.charge }) } : null; },   // what the label under the structure says
  num: (/** @type {number} */ v) => { const dec = precision().decimals; return rh(v, dec).toFixed(dec); }, table: (/** @type {Record<string, unknown>} */ o) => window.TDATI.table(o), ask: /** @type {(q: string, d?: string, o?: any) => Promise<string | null>} */ ((q, d, o) => ask(EH(q), d, o)), note: (/** @type {string} */ s) => (window.toast ? toast(s) : dnote(s)) };
// rows for a finger: select the molecule, copy, cut, paste, delete (disegno-appunti.js; they come first, the chemistry rows follow)
menuAdd({ id: "select-molecule", order: 1, label: "draw.ctx.selectMolecule", title: "draw.ctx.selectMolecule.title", show: (/** @type {any} */ c) => { const m = AP.moleculeAt(c.ev); return !!m && !AP.covers(m); }, run: (/** @type {any} */ c) => AP.selectMolecule(AP.moleculeAt(c.ev)) });
menuAdd({ id: "copy", when: "selection", order: 2, label: "draw.ctx.copy", title: "draw.ctx.copy.title", run: (/** @type {any} */ c) => { AP.copy().then((/** @type {boolean} */ ok) => { if (ok && c.touch) AP.arm(); else if (!ok) toast(I18N.t("draw.copy.fail")); }); } });
menuAdd({ id: "cut", when: "selection", order: 3, label: "draw.ctx.cut", run: (/** @type {any} */ c) => { AP.cut().then((/** @type {boolean} */ ok) => { if (ok && c.touch) AP.arm(); else if (!ok) toast(I18N.t("draw.copy.fail")); }); } });
menuAdd({ id: "paste", order: 4, blank: true, label: (/** @type {any} */ c) => I18N.t(c.whole ? "draw.ctx.pasteHere" : "draw.ctx.paste"), show: () => AP.has(),
  run: (/** @type {any} */ c) => { if (c.whole) AP.pasteHere(c.ev.clientX, c.ev.clientY); else if (c.touch) AP.arm(); else AP.pasteAttached(c.ev.clientX, c.ev.clientY); } });
menuAdd({ id: "delete", when: "selection", order: 5, label: "draw.ctx.delete", run: () => AP.del() });
// built-in rows of the canvas menu (disegno-menu.js registry; other modules add theirs with TPDraw.menu.add, between these orders)
// SMILES, InChI and the database links name ONE isomer: with a variable bond in what the menu acts on they stay, grey, with the reason
const varWhy = (/** @type {any} */ c) => variablesOf(K, c.whole ? null : c.atoms).length ? I18N.t("draw.var.why") : "";
const ctxMolfile = (/** @type {any} */ c) => pieceMolfile(c.whole ? [...K.editor.struct().atoms.keys()] : [...c.atoms]), convertOf = (/** @type {string} */ mf, /** @type {string} */ f) => indigo(() => K.structService.convert({ struct: mf, output_format: f }, {})).then((/** @type {any} */ r) => String(r.struct || "").trim());
const ctxInchi = (/** @type {any} */ c, /** @type {string} */ mf) => c._inchi ??= convertOf(mf, "chemical/x-inchi");
menuAdd({ id: "copy-values", order: 10, why: varWhy, rows: (/** @type {any} */ c) => {
  if (varWhy(c)) return [{ id: "copy-smiles", text: I18N.t("draw.ctx.copySmiles") }];
  const mf = ctxMolfile(c) || "";
  return copyRows({ molfile: mf, part: !c.whole, smiles: c.smiles || "",
    mass: l => formatDrawMass({ ...l, q: l.charge, mz: l.mz ?? null }, precision(), rh),
    convert: f => f === "chemical/x-inchi" ? ctxInchi(c, mf) : convertOf(mf, f),
    image: typeof K.generateImage !== "function" ? undefined : () => indigo(() => K.generateImage(mf, { outputFormat: "png", backgroundColor: "255,255,255" })) });
} });
menuAdd({ id: "info", order: 15, why: varWhy, label: "draw.ctx.info", title: "draw.ctx.info.title", run: (/** @type {any} */ c) => {   // formula, masses, rings, InChI (disegno-selezione.js)
  const mf = ctxMolfile(c);
  if (!mf) { if (window.toast) toast(I18N.t("draw.info.none")); return; }
  import("./disegno-selezione.js").then(m => m.infoOpen({ molfile: mf, part: !c.whole, smiles: c.smiles || "", esc: EH, big: window.big, convert: (/** @type {string} */ f) => convertOf(mf, f) })); } });
menuAdd({ id: "links", order: 17, why: varWhy, rows: (/** @type {any} */ c) => !c.smiles ? [] : import("./disegno-link.js").then(m => m.linkRows(c.smiles, !c.whole, () => { const mf = ctxMolfile(c); return mf ? ctxInchi(c, mf) : Promise.resolve(""); })) });   // PubChem, ChEBI, BioTransformer: a new tab only on a click (disegno-link.js)
menuAdd({ id: "center", order: 20, label: "draw.ctx.center", run: () => { if (typeof K.editor.centerStruct === "function") { K.editor.centerStruct(); drawLabels(); } } });
menuAdd({ id: "partials", order: 50, rows: (/** @type {any} */ c) => partialItems(K, c.ev, c.atoms, fragHelpers).catch(() => []) });     // brackets with a delta (disegno-parziali.js)
menuAdd({ id: "fragments", order: 60, why: varWhy, rows: (/** @type {any} */ c) => fragmentItems(K, c.ev, fragHelpers).catch(() => []) });          // the two pieces of the bond, all cuts
// selects the bonds between the given pairs of atoms (ids as in the SMILES just loaded) so Ketcher highlights them; returns how many were found
function markBonds(/** @type {[number, number][]} */ pairs) {
  const ids = /** @type {number[]} */ ([]); K.editor.struct().bonds.forEach((/** @type {DrawKet} */ b, /** @type {number} */ id) => { if (pairs.some(([a, c]) => (b.begin === a && b.end === c) || (b.begin === c && b.end === a))) ids.push(id); });
  K.editor.selection(ids.length ? { bonds: ids } : null);
  return ids.length;
}

// cut bonds of a piece selection: bonds between a selected and an unselected atom
let infoRun = 0;
// One run at a time: Ketcher's structure service (Indigo) can hang when several conversions overlap, so a change that arrives while a run is going
// only marks "again" and the run repeats once with the final selection.
let infoBusy = false, infoAgain = false;
async function showInfo() {
  summary.refresh(); analysis(); preview();
  if (infoBusy) { infoAgain = true; return; }
  infoBusy = true;
  try { do { infoAgain = false; await showInfo1(); } while (infoAgain); }
  catch (e_) { const e = /** @type {Lanciato} */ (e_);                                                                  // never leave an empty or stale box: say what went wrong
    console.error("QqQ Draw: properties not computed", e);
    const pc = Q("#prop-card"); if (pc) { pc.hidden = false; Q("#prop-body").innerHTML = '<div class="muted sm">' + EH(I18N.t("draw.props.failed", { message: e && e.message ? e.message : e })) + '</div>'; }
  } finally { infoBusy = false; }
}
async function showInfo1() {
  const pc = Q("#prop-card"); if (!K || !pc) return;
  if (shownPiece()) { pc.hidden = true; return; }
  await loadOCL(); if (!K.editor) return;
  const run = ++infoRun, sel = K.editor.selection() || {}, st = K.editor.struct(), set = new Set((sel.atoms || []).filter((/** @type {number} */ i) => st.atoms.has(i)));
  (sel.bonds || []).forEach((/** @type {number} */ id) => { const b = st.bonds.get(id); if (b) { set.add(b.begin); set.add(b.end); } });
  if (!set.size) { pc.hidden = false; Q("#prop-body").innerHTML = '<div class="muted sm">' + EH(I18N.t("draw.props.select")) + '</div>'; return; }   // the table is filled only for a selected molecule
  const ps = pieces(set.size ? set : null), lr = await labelsNow({ structures: ps.map(p => atomsOf(st, p.ids)), arrows: [] });
  // the user can erase or replace the drawing while the engine answers: then the run starts again on what is there now
  const same = () => { if (run === infoRun && !infoAgain && (!K || !K.editor || K.editor.struct() !== st || ps.some(p => p.ids.some((/** @type {number} */ i) => !st.atoms.has(i))))) infoAgain = true; return run === infoRun && !infoAgain; };
  if (!same()) return; const vsub = new Set(variablesOf(K).map(m => m.sub));                      // a piece with a variable bond: the position is unknown, so are these properties
  const all = /** @type {any[]} */ (ps.map((p, i) => { const e = lr && lr.structures[i]; return { ...p, c: e && !e.error ? { q: e.charge, formula: e.formula } : null, vb: p.ids.some((/** @type {number} */ x) => vsub.has(x)) }; }));
  for (const p of all) {                                                       // SMILES (Ketcher) and molecule (OpenChemLib) of each piece
    p.mol = null; if (p.vb) continue;
    p.smi = await pieceSmiles(p.ids); if (!same()) return;
    if (p.smi) { try { p.mol = OCL.Molecule.fromSmiles(p.smi, NO_XY); } catch (_) { /* no properties */ } }
    p.counter = !!p.c && p.c.q !== 0 && p.ids.length === 1;                     // Cl-, Na+ ... counter-ion: not a molecule of its own
    p.nmol = null; if (neutOn && p.c && p.c.q !== 0 && !p.counter) {                          // neutral form (charge excluded)
      const plan = neutralPlan(p.ids, p.c.q), nsmi = plan ? await pieceSmiles(p.ids, plan) : null; if (!same()) return;
      if (nsmi) { try { p.nmol = OCL.Molecule.fromSmiles(nsmi, NO_XY); } catch (_) { /* permanent */ } }
    }
  }
  // property estimates: the selected pieces, or every structure of the drawing
  const charged = all.some(p => p.c && p.c.q !== 0);
  const rows = []; let usedNeutral = false, perm = false, vbOff = false;
  for (const p of all) {
    if (p.vb && p.c) { vbOff = true; const why = EH(I18N.t("draw.var.why")), na = `<td class="num muted" title="${why}">&ndash;</td>`; rows.push(`<tr title="${why}"><td>${fmtF(p.c.formula)}</td>${na.repeat(4)}</tr>`); continue; }
    if (!p.mol || !p.c) continue;
    if (neutOn && p.counter) continue;                                          // counter-ions are dropped
    const ion = p.c.q !== 0, m = ion ? (neutOn ? p.nmol : null) : p.mol;       // an ion: its neutral form, or nothing when the charge is kept
    if (ion && neutOn && !m) perm = true;
    const dsc = m ? await descriptorsOf(m) : null, sol = m ? new OCL.MoleculeProperties(m).logS : 0; if (run !== infoRun || infoAgain) return;   // logS is still OpenChemLib (the engine has no estimate of it); the selection can change while the engine answers
    const v = (/** @type {number} */ x, /** @type {number} */ d) => m ? x.toFixed(d) : "&ndash;"; if (m && ion) usedNeutral = true;
    const fo = m ? m.getMolecularFormula().formula : p.c.formula;       // a cut piece is closed with H: the formula is that of the SMILES shown
    const sign = ion && !m ? (p.c.q > 0 ? "<sup>+</sup>" : "<sup>&minus;</sup>") : "";
    rows.push(`<tr><td>${fmtF(fo)}${sign}</td><td class="num"><b>${v(dsc && dsc.logp, 2)}</b></td>${m && logSImpossible(sol, dsc && dsc.logp) ? `<td class="num muted" title="${EH(I18N.t("common.logs.impossible"))}">&ndash;</td>` : `<td class="num">${v(sol, 2)}</td>`}<td class="num">${v(dsc && dsc.tpsa, 0)}</td><td class="num">${dsc ? dsc.hbd + "/" + dsc.hba : "&ndash;"}</td></tr>`);
  }
  pc.hidden = !rows.length && !charged;
  if (!pc.hidden) Q("#prop-body").innerHTML = (rows.length ? `<table class="sm"><tr><th>${EH(I18N.t(set.size ? "draw.props.selection" : "draw.props.structure"))}</th><th class="num">logP</th><th class="num">logS</th><th class="num">TPSA</th><th class="num" title="${EH(I18N.t("draw.props.da.title"))}">D/A</th></tr>${rows.join("")}</table>` : "")
    + (charged ? `<label class="sm" style="display:block;margin-top:4px" title="${EH(I18N.t("draw.props.neutral.title"))}"><input type="checkbox" id="prop-neut"${neutOn ? " checked" : ""}> ${EH(I18N.t("draw.props.neutral.label"))}</label>` : "")
    + (usedNeutral ? '<div class="muted sm">' + EH(I18N.t("draw.props.usedNeutral")) + '</div>' : "")
    + (perm ? '<div class="muted sm">' + EH(I18N.t("draw.props.permanent")) + '</div>' : "")
    + (vbOff ? '<div class="muted sm">' + EH(I18N.t("draw.var.props")) + '</div>' : "");
}
// «Formula analysis» card (disegno-analisi.js, loaded when first opened): the selected atoms, or the only structure of the canvas
let analCard = /** @type {Promise<{ refresh: () => void }> | null} */ (null);
const analHelpers = { t: fragHelpers.t, copy: (/** @type {string} */ s) => { copyText(s); }, table: fragHelpers.table, atoms: () => {
  if (!K || !K.editor) return null;
  const st = K.editor.struct(), sel = K.editor.selection() || {}, set = new Set(sel.atoms || []);
  (sel.bonds || []).forEach((/** @type {number} */ id) => { const b = st.bonds.get(id); if (b) { set.add(b.begin); set.add(b.end); } });
  const ps = pieces(set.size ? set : null);
  return set.size || ps.length === 1 ? atomsOf(st, ps.flatMap(p => p.ids)) : null;
} };
function analysis() {
  const c = /** @type {HTMLDetailsElement | null} */ (Q("#anal-card")); if (!c || !c.open) return;
  (analCard = analCard || import("./disegno-analisi.js").then(m => m.mount(analHelpers))).then(a => a.refresh()).catch(() => { analCard = null; });
}
document.addEventListener("toggle", e => { if (/** @type {any} */ (e.target).id === "anal-card") analysis(); }, true);   // toggle does not bubble: caught on the way down
// the menu row opens the card on what the menu acts on (the selection, or the only structure); the toggle above computes it
menuAdd({ id: "analysis", order: 70, label: "draw.ctx.analysis", title: "draw.ctx.analysis.title", run: () => {
  const c = /** @type {HTMLDetailsElement | null} */ (Q("#anal-card")); if (!c) return;
  if (c.open) analysis(); else c.open = true;
  c.scrollIntoView({ block: "nearest" }); const sm = c.querySelector("summary"); if (sm) sm.focus();
} });
let neutOn = true;                                                             // "Exclude charge": on by default
document.addEventListener("change", e => { const tg = /** @type {any} */ (e.target); if (tg && tg.id === "prop-neut") { neutOn = tg.checked; showInfo(); } });
const fmtF = (/** @type {string} */ f) => EH(f).replace(/(\d+)/g, "<sub>$1</sub>");
document.addEventListener("click", e => { const tg = /** @type {any} */ (e.target), b = tg.closest && tg.closest("[data-cp]"); if (b) copyText(b.dataset.cp, "draw.copy.smilesToast").then(ok => { b.textContent = I18N.t(ok ? "draw.copy.done" : "draw.copy.fail"); setTimeout(() => { b.textContent = I18N.t("draw.copy.button"); }, ok ? 1200 : 2500); }); });

// ------------------------------------------------------------------ formula and mass written under each structure
// Optional (checkboxes "#lb-f" formula, "#lb-m" mass + "#lb-dec" decimals). Drawn in an overlay group of Ketcher's own SVG, so the label follows zoom and scroll
// but is NOT part of the structure (undo, .ket and SMILES are untouched). Added as text to the exported images.
// one entry per connected structure: formula (Hill order, isotopes as [13C] and D), charge, masses from the engine (`label/1`), bounding box (Ketcher coordinates, y down)
function drawing() {
  if (!K) return { structs: [], arrows: [] };
  const st = K.editor.struct(), ids = [...st.atoms.keys()], up = new Map(ids.map(i => [i, i]));
  const root = (/** @type {number} */ i) => { while (up.get(i) !== i) { up.set(i, up.get(up.get(i))); i = up.get(i); } return i; };
  st.bonds.forEach((/** @type {DrawKet} */ b) => { const a = root(b.begin), c = root(b.end); if (a !== c) up.set(a, c); });
  const groups = new Map();
  ids.forEach(i => { const r = root(i); if (!groups.has(r)) groups.set(r, []); groups.get(r).push(i); });
  const gs = /** @type {number[][]} */ ([...groups.values()]), box = gs.map(g => { const atoms = g.map(i => st.atoms.get(i));
    const xs = atoms.map(a => a.pp.x), ys = atoms.map(a => a.pp.y), x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
    return { cx: (x0 + x1) / 2, y: y1, x0, x1, y0, y1 };
  });
  const arrows = /** @type {{ x: number, y: number, pair: number[] }[]} */ ([]);   // each arrow joins the nearest structure before it and after it, on its line
  wholeArrows([...st.rxnArrows.values()]).forEach(({ pos: [p0, p1] }) => {
    const left = Math.min(p0.x, p1.x), right = Math.max(p0.x, p1.x), ym = (p0.y + p1.y) / 2, ix = box.map((_, i) => i);
    const near = (/** @type {number} */ i) => ym >= box[i].y0 - 1.5 && ym <= box[i].y1 + 1.5;
    const before = ix.filter(i => near(i) && box[i].cx < left).sort((a, b) => box[b].x1 - box[a].x1)[0], after = ix.filter(i => near(i) && box[i].cx > right).sort((a, b) => box[a].x0 - box[b].x0)[0];
    if (before !== undefined && after !== undefined) arrows.push({ x: (p0.x + p1.x) / 2, y: ym, pair: [before, after] });
  });
  const roots = [...groups.keys()], ps = partials(K), deltas = roots.map(r => ps.filter(p => p.atoms.some(i => st.atoms.has(i) && root(i) === r)).map(p => p.delta).join(" "));   // a bracket's delta counts in its structure
  const ms = gs.map(g => pieceOf(st, g)), r = labelsOf({ structures: ms.map(m => m.atoms), arrows: arrows.map(a => a.pair), ...(deltas.some(Boolean) ? { deltas } : {}) }, () => FRAME.next(drawLabels));
  if (!r) return { structs: [], arrows: [] };
  return { structs: /** @type {DrawStruct[]} */ (box.map((b, i) => ({ ...unitLabel(r.structures[i], ms[i].repeat), q: r.structures[i].charge, ...b })).filter(d => !d.error)), arrows: arrows.map((a, i) => ({ ...a, r: r.arrows[i] })).filter(a => a.r && ms[a.pair[0]].repeat === ms[a.pair[1]].repeat) };
}
const structures = () => drawing().structs;
// reaction arrows: what changes from the structure before the arrow to the one after it (e.g. "+O", "-CH2"; «isotopologue» when only isotopes move)
function arrowDeltas() {
  if (!K || !Q("#lb-a").checked) return [];            // optional, off by default: the students do this calculation themselves
  const { decimals, nominal } = precision();
  return drawing().arrows.map(a => {
    const { gain, loss, isotopologue, dm, dnominal } = a.r, parts = /** @type {DrawLine} */ ([]);
    const push = (/** @type {string} */ sign, /** @type {string} */ f) => { parts.push([sign, ""], ...formulaParts(f), [" ", ""]); };
    if (gain) push("+", gain); if (loss) push("\u2212", loss);
    if (isotopologue) parts.push([I18N.t("draw.labels.isotopologue") + " ", ""]); else if (!gain && !loss) parts.push([I18N.t("draw.labels.sameFormula") + " ", ""]);
    const delta = nominal ? dnominal : rh(dm, decimals);
    parts.push([`\u0394m ${delta >= 0 ? "+" : "\u2212"}${Math.abs(delta).toFixed(decimals)}`, ""]);
    return { x: a.x, y: a.y, parts };
  });
}
const precision = () => drawPrecision(E, Q("#lb-dec").value);
const massOf = (/** @type {DrawStruct} */ d, p = precision()) => formatDrawMass(d, p, rh);
// text of a label as LINES of pieces: [[text, "sub" | "sup" | "it" | ""], ...] (formula on the first line, "m/z 241" in italics on the next)
function labelParts(/** @type {DrawStruct} */ d) {
  const parts = /** @type {DrawLine} */ ([]), f = Q("#lb-f").checked, m = Q("#lb-m").checked, p = precision(), lines = [parts];
  if (f) {
    parts.push(...(d.repeat ? /** @type {DrawLine} */ ([["(", ""], ...formulaParts(d.formula), [")", ""], ["n", "sub"]]) : formulaParts(d.formula)));
    if (d.q) parts.push([(Math.abs(d.q) > 1 ? Math.abs(d.q) : "") + (d.q > 0 ? "+" : "−"), "sup"]);
    if (dots(d)) parts.push([dots(d), "sup"]);                             // a radical: a mark on an atom or an odd electron count (M+• for a radical cation)
  }
  if (m) {
    const line = f ? (lines.push([]), lines[1]) : parts;
    line.push([d.q ? "m/z" : I18N.t(d.repeat ? "draw.labels.repeatUnit" : p.nominal ? "draw.labels.nominalMass" : p.decimals ? "draw.labels.exactMass" : "draw.labels.roundedMass"), "it"], [` ${massOf(d, p)}`, ""]);
  }
  return lines;
}
const labelsOn = () => Q("#lb-f").checked || Q("#lb-m").checked || Q("#lb-a").checked;
function drawLabels() {
  if (!K || !K.editor || !K.editor.render) return;       // Ketcher not ready yet (slow runner) or already torn down
  const svg = K.editor.render.paper.canvas, doc = svg.ownerDocument, ns = "http://www.w3.org/2000/svg", sc = K.editor.render.options.microModeScale || 40;
  let g = svg.querySelector("#" + (typeof NOMI !== "undefined" ? NOMI.KEY("labels") : "qqq-labels")); // kept from the old name: renaming it would break DOM lookups/styles
  if (!g) { g = doc.createElementNS(ns, "g"); g.id = typeof NOMI !== "undefined" ? NOMI.KEY("labels") : "qqq-labels"; g.setAttribute("pointer-events", "none"); }
  svg.appendChild(g);                                     // always last: drawn above the structure
  g.textContent = "";
  drawPartials(K, svg, sc);                               // brackets of the partial structures, always drawn
  if (mech) mech.draw(svg, sc);                           // mechanism arrows and lone pairs, always drawn
  if (!labelsOn()) return;
  // the Ketcher canvas stays white in every app theme, so the labels (and the exports) always use the dark-on-white colours
  const text = (/** @type {number} */ x, /** @type {number} */ y, /** @type {DrawLine[]} */ lines, /** @type {string} */ color, /** @type {number} */ size) => lines.forEach((/** @type {DrawLine} */ parts, i) => g.appendChild(svgLabel(doc, parts, x, y + i * size * 1.3, size, color)));
  for (const d of structures()) text(d.cx * sc, d.y * sc + 30, labelParts(d), "#3b3b3b", 13);
  for (const a of arrowDeltas()) text(a.x * sc, a.y * sc - 12, [a.parts], "#2b5c8a", 12);
}
// the same labels as Ketcher text objects, only in the copy of the drawing that is exported
const SUBC = "\u2080\u2081\u2082\u2083\u2084\u2085\u2086\u2087\u2088\u2089", SUPC = "\u2070\u00b9\u00b2\u00b3\u2074\u2075\u2076\u2077\u2078\u2079";
// pieces -> plain text with Unicode subscripts/superscripts (only for the fallback: Ketcher text objects)
const plain = (/** @type {DrawLine} */ parts) => parts.map(([t, k]) => k === "sub" ? String(t).replace(/\d/g, c => SUBC[+c])
  : k === "sup" ? String(t).replace(/\+/g, "\u207a").replace(/\u2212/g, "\u207b").replace(/\d/g, c => SUPC[+c]) : t).join("");
function ketWithLabels(/** @type {string} */ ket) {
  if (!labelsOn()) return ket;
  const j = JSON.parse(ket);
  const add = (/** @type {DrawLine[]} */ lines, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ px) => {                       // one Ketcher text object, one block per line, italic pieces marked
    const blocks = lines.map((/** @type {DrawLine} */ parts, n) => {
      const text = plain(parts), ranges = [{ offset: 0, length: text.length, style: `CUSTOM_FONT_SIZE_${px}px` }]; let off = 0;
      for (const [t, k] of parts) { const len = plain([[t, k]]).length; if (k === "it") ranges.push({ offset: off, length: len, style: "ITALIC" }); off += len; }
      return { key: "qqq" + j.root.nodes.length + "_" + n, text, type: "unstyled", depth: 0, inlineStyleRanges: ranges, entityRanges: [], data: {} };
    });
    j.root.nodes.push({ type: "text", data: { content: JSON.stringify({ blocks, entityMap: {} }), position: { x, y, z: 0 } } });
  };
  for (const d of structures()) { const L = labelParts(d), n = Math.max(...L.map(p => plain(p).length)); add(L, d.cx - n * 0.105, -(d.y + 0.6), 16); }
  for (const a of arrowDeltas()) { const t = plain(a.parts); add([a.parts], a.x - t.length * 0.09, -(a.y - 0.75), 14); }
  return JSON.stringify(j);
}
mountPrecision(Q("#lb-dec"), E, drawLabels, () => NB.labDec);
const preview = fragmentPreview(() => K, fragHelpers, doCut);
const summary = mountSummary(() => K, pieces, pieceMolfile, precision, convertOf);
mountMolecule(convertOf, loadOCL);
["#lb-f", "#lb-m", "#lb-dec", "#lb-a"].forEach(id => Q(id).addEventListener("change", () => {
  drawLabels(); NB.labA = Q("#lb-a").checked; NB.labF = Q("#lb-f").checked; NB.labM = Q("#lb-m").checked; NB.labDec = savePrecision(Q("#lb-dec").value); nbSave();
}));
document.addEventListener("nbloaded", () => {      // older notebooks only have NB.labels (both on)
  Q("#lb-f").checked = NB.labF !== undefined ? NB.labF : NB.labels !== false; Q("#lb-m").checked = NB.labM !== undefined ? NB.labM : NB.labels !== false;
  Q("#lb-a").checked = NB.labA === true;
  Q("#ex-name").value = NB.drawName || stamp();
  Q("#ex-ion").value = NB.drawIon || "none"; if (!Q("#ex-ion").value) Q("#ex-ion").value = "none";   // an unknown saved ion falls back to none
  drawLabels();
});

// Labels of the exported image as real SVG text (subscripts and superscripts shifted with dy, like the old caption did).
// Ketcher turns text objects into glyph outlines and spaces Unicode subscripts badly, so the export is made WITHOUT text objects:
// the position of the structures in the exported SVG is found by matching the bond end points with the atom positions of the
// .ket (the export scale is 40 px per unit), then the labels are added as <text>. If the match fails, the old way is used.
const EXPORT_SCALE = 40;
function exportOffset(/** @type {string} */ svgText, /** @type {Record<string, any>} */ ket) {
  const doc = new DOMParser().parseFromString(svgText, "image/svg+xml");
  doc.querySelectorAll("defs").forEach(d => d.remove());
  const atoms = /** @type {[number, number][]} */ ([]);
  Object.keys(ket).filter(k => /^mol\d+$/.test(k)).forEach(k => (ket[k].atoms || []).forEach((/** @type {DrawKet} */ a) => a.location && atoms.push([a.location[0] * EXPORT_SCALE, -a.location[1] * EXPORT_SCALE])));
  const ends = /** @type {[number, number][]} */ ([]);
  doc.querySelectorAll("path").forEach(pa => {
    const n = (pa.getAttribute("d") || "").match(/-?\d+(?:\.\d+)?/g);
    const tr = (pa.getAttribute("transform") || "").match(/matrix\(([^)]*)\)/);                 // Ketcher draws in ket units with matrix(40,0,0,40,tx,ty)
    const [a, b, c, d, e, f] = tr ? tr[1].split(/[\s,]+/).map(Number) : [1, 0, 0, 1, 0, 0];
    if (n && (pa.getAttribute("d") || "").trim()[0] === "M") for (let i = 0; i + 1 < n.length; i += 2) ends.push([a * +n[i] + c * +n[i + 1] + e, b * +n[i] + d * +n[i + 1] + f]);
  });
  const OFS = 1048576, SPAN = 2097152, votes = new Map(), shift = (/** @type {number} */ k) => /** @type {[number, number]} */ ([Math.floor(k / SPAN) - OFS, k % SPAN - OFS]);   // a shift (dx, dy) is one number: both inside +-2^20 px, which every drawing is
  for (const [ax, ay] of atoms) for (const [ex, ey] of ends) {
    const dx = Math.round(ex - ax) + OFS, dy = Math.round(ey - ay) + OFS, k = dx * SPAN + dy;
    if (dx >= 0 && dy >= 0 && dx < SPAN && dy < SPAN) votes.set(k, (votes.get(k) || 0) + 1);
  }
  // symmetric molecules (rings) match well at several shifts: keep only shifts that leave every atom inside the picture
  const vb = (doc.documentElement.getAttribute("viewBox") || "0 0 0 0").split(/[\s,]+/).map(Number);
  const inside = (/** @type {number} */ ox, /** @type {number} */ oy) => atoms.every(([ax, ay]) => ax + ox >= vb[0] - 3 && ax + ox <= vb[0] + vb[2] + 3 && ay + oy >= vb[1] - 3 && ay + oy <= vb[1] + vb[3] + 3);
  const ranked = [...votes].sort((p, q) => q[1] - p[1]).slice(0, 40), need = Math.max(2, Math.min(atoms.length, 3));
  const pick = ranked.find(([k, c]) => c >= need && inside(...shift(k)));
  if (!pick) return null;
  const [bx, by] = shift(pick[0]);
  let sx = 0, sy = 0, m = 0;
  for (const [ax, ay] of atoms) for (const [ex, ey] of ends) if (Math.abs(ex - ax - bx) <= 1.5 && Math.abs(ey - ay - by) <= 1.5) { sx += ex - ax; sy += ey - ay; m++; }
  return { ox: sx / m, oy: sy / m };
}
const svgNS = "http://www.w3.org/2000/svg";
/** @type {CanvasRenderingContext2D | null} */ let _meas = null;
const textWidth = (/** @type {DrawLine} */ parts, /** @type {number} */ size) => {
  const meas = _meas = _meas || /** @type {CanvasRenderingContext2D} */ (document.createElement("canvas").getContext("2d"));
  return parts.reduce((w, [s, k]) => { meas.font = `${k === "it" ? "italic " : ""}${k && k !== "it" ? size * 0.72 : size}px Arial, Helvetica, sans-serif`; return w + meas.measureText(String(s)).width; }, 0);
};
function svgLabel(/** @type {Document} */ doc, /** @type {DrawLine} */ parts, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ size, /** @type {string} */ color) {
  const t = doc.createElementNS(svgNS, "text");
  t.setAttribute("x", String(x)); t.setAttribute("y", String(y)); t.setAttribute("text-anchor", "middle");
  t.setAttribute("font-family", "Arial, Helvetica, sans-serif"); t.setAttribute("font-size", String(size)); t.setAttribute("fill", color);
  let shift = 0;                                   // current vertical shift in em: tspans carry dy relative to the previous one
  for (const [txt, k] of parts) {
    const want = k === "sub" ? 0.28 : k === "sup" ? -0.45 : 0, sp = doc.createElementNS(svgNS, "tspan");
    sp.textContent = String(txt);
    if (want !== shift) { sp.setAttribute("dy", ((want - shift) * size).toFixed(2)); shift = want; }
    if (k === "it") sp.setAttribute("font-style", "italic"); else if (k) sp.setAttribute("font-size", (size * 0.72).toFixed(2));
    t.appendChild(sp);
  }
  return t;
}
function addExportLabels(/** @type {string} */ svgText, /** @type {Record<string, any>} */ ket) {
  const off = exportOffset(svgText, ket), mols = structures(), nodes = ket.root?.nodes;
  const doc = new DOMParser().parseFromString(svgText, "image/svg+xml"), root = doc.documentElement;
  const vb = (root.getAttribute("viewBox") || "").split(/[\s,]+/).map(Number);
  if (vb.length !== 4 || vb.some(isNaN)) return null;
  const g = doc.createElementNS(svgNS, "g"); g.setAttribute("id", typeof NOMI !== "undefined" ? NOMI.KEY("labels") : "qqq-labels"); // kept from the old name: renaming it would break DOM lookups/styles
  let [x0, y0, x1, y1] = [vb[0], vb[1], vb[0] + vb[2], vb[1] + vb[3]];
  const put = (/** @type {DrawLine[]} */ lines, /** @type {number} */ x, /** @type {number} */ y, /** @type {number} */ size, /** @type {string} */ color) => lines.forEach((/** @type {DrawLine} */ parts, /** @type {number} */ i) => {
    const yy = y + i * size * 1.3;
    g.appendChild(svgLabel(doc, parts, x, yy, size, color));
    const w = textWidth(parts, size);
    x0 = Math.min(x0, x - w / 2 - 8); x1 = Math.max(x1, x + w / 2 + 8); y0 = Math.min(y0, yy - size - 4); y1 = Math.max(y1, yy + size * 0.6 + 4);
  });
  // Labelled atoms can shorten bonds. Only a lone molecule can use the tight crop as its centre.
  if (!off && (mols.length !== 1 || nodes?.length !== 1 || !/^mol\d+$/.test(nodes[0].$ref) || !(vb[2] > 0 && vb[3] > 0))) return null;
  for (const d of mols) put(labelParts(d), off ? off.ox + d.cx * EXPORT_SCALE : vb[0] + vb[2] / 2,
    off ? off.oy + (d.y + 0.6) * EXPORT_SCALE + 14 : vb[1] + vb[3] + 24, 16, "#3b3b3b");
  if (off) for (const a of arrowDeltas()) put([a.parts], off.ox + a.x * EXPORT_SCALE, off.oy + (a.y - 0.75) * EXPORT_SCALE + 12, 14, "#2b5c8a");
  const bg = [...doc.querySelectorAll("rect")].find(r => !r.closest("defs"));
  root.setAttribute("viewBox", `${x0} ${y0} ${x1 - x0} ${y1 - y0}`);
  const sx = (x1 - x0) / vb[2], sy = (y1 - y0) / vb[3];
  const pw = parseFloat(/** @type {string} */ (root.getAttribute("width"))), ph = parseFloat(/** @type {string} */ (root.getAttribute("height")));
  if (pw) root.setAttribute("width", String(pw * sx)); if (ph) root.setAttribute("height", String(ph * sy));
  if (bg) { bg.setAttribute("x", x0); bg.setAttribute("y", y0); bg.setAttribute("width", x1 - x0); bg.setAttribute("height", y1 - y0); }
  root.appendChild(g);
  return new XMLSerializer().serializeToString(doc);
}

// ------------------------------------------------------------------ export
// Ketcher crops the picture tightly around the structures and can cut a text object written near the edge: add a margin on every side
function padSvg(/** @type {string} */ svgText, /** @type {number} */ px) {
  const doc = new DOMParser().parseFromString(svgText, "image/svg+xml"), root = doc.documentElement;
  const vb = (root.getAttribute("viewBox") || "").split(/[\s,]+/).map(Number);
  if (vb.length !== 4 || vb.some(isNaN)) return svgText;
  const [x, y, w, h] = vb, bg = [...doc.querySelectorAll("rect")].find(r => !r.closest("defs"));
  root.setAttribute("viewBox", `${x - px} ${y - px} ${w + 2 * px} ${h + 2 * px}`);
  const pw = parseFloat(/** @type {string} */ (root.getAttribute("width"))), ph = parseFloat(/** @type {string} */ (root.getAttribute("height")));
  if (pw) root.setAttribute("width", String(pw * (w + 2 * px) / w)); if (ph) root.setAttribute("height", String(ph * (h + 2 * px) / h));
  if (bg) { bg.setAttribute("x", x - px); bg.setAttribute("y", y - px); bg.setAttribute("width", w + 2 * px); bg.setAttribute("height", h + 2 * px); }
  return new XMLSerializer().serializeToString(doc);
}
// transparent export: drop the white background rectangle that Ketcher draws behind the structures
function noBackground(/** @type {string} */ svgText) {
  const doc = new DOMParser().parseFromString(svgText, "image/svg+xml");
  doc.querySelectorAll(".mz-halo").forEach(q => q.remove()); doc.querySelectorAll("rect").forEach(q => {  if (!q.closest("defs") && /^(rgb\(100%,\s*100%,\s*100%\)|#fff(fff)?|white)$/i.test(q.getAttribute("fill") || "")) q.remove(); });   // the margin of a variable bond (.mz-halo) is the background colour: not on a clear image
  return new XMLSerializer().serializeToString(doc);
}
async function image(/** @type {string} */ format) {
  await start();
  const whole = await K.getKet(), raw = ketWithoutMech(ketWithoutPartials(whole, K)), gen = (/** @type {DrawKet} */ k) => indigo(() => K.generateImage(k, { outputFormat: "svg", backgroundColor: "255,255,255" }));
  let svgText = null, used = raw;
  if (labelsOn()) { try { svgText = addExportLabels(await (await gen(raw)).text(), JSON.parse(raw)); } catch (_) { svgText = null; } }   // real SVG text
  if (!svgText) svgText = await (await import("./disegno-testo.js")).pictureText(used = ketWithLabels(raw), gen);                                                              // fallback: Ketcher text objects
  const po = /"MZLAB/.test(whole) && await offsetByMark(gen, used); if (po) svgText = addExportMech(K, addExportPartials(K, svgText, po, po.sc), po, po.sc);       // brackets and Δ of the partial structures (disegno-parziali.js)
  svgText = padSvg(svgText, 16);
  const clear = Q("#ex-nobg").checked && (format === "png" || format === "svg");       // transparent background: PNG and SVG only (JPEG has no transparency)
  if (clear) svgText = noBackground(svgText);
  const { softwareFields, svgMetadata } = await import("./png-meta.js"), fields = [["Title", I18N.t("draw.export.metaTitle")], ...softwareFields()];
  svgText = svgText.replace(/<svg\b([^>]*)>/, (/** @type {string} */ m, /** @type {string} */ at) => `<svg${at}><title>${EH(I18N.t(clear ? "draw.export.svgTitle.clear" : "draw.export.svgTitle.white", { app: APP_NAME, stamp: stamp().slice(-15, -5) }))}</title>${svgMetadata(fields)}`);
  const svg = new Blob([svgText], { type: "image/svg+xml" });
  if (format === "svg") return svg;
  // PNG / JPEG: rasterise the vector at high resolution (Ketcher's own PNG is small): at least 3x, about 3600 px wide, never more than 12000 px on a side nor 16.7 Mpx
  const img = new Image(), url = URL.createObjectURL(svg);
  await new Promise((ok, ko) => { img.onload = ok; img.onerror = ko; img.src = url; });
  const sc = canvasScale(img.width, img.height, Math.min(8, Math.max(3, 3600 / Math.max(img.width, 1)), 12000 / Math.max(img.width, img.height, 1)));     // under Safari's canvas area cap
  const c = document.createElement("canvas"); c.width = Math.round(img.width * sc); c.height = Math.round(img.height * sc);
  const g = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d")); if (!clear) { g.fillStyle = "#fff"; g.fillRect(0, 0, c.width, c.height); }
  g.drawImage(img, 0, 0, c.width, c.height);
  URL.revokeObjectURL(url);
  const out = await new Promise(r => c.toBlob(r, format === "jpg" ? "image/jpeg" : "image/png", 0.95));
  if (format === "png") {                    // tEXt chunks, like the plots of the Dati tab (no personal data)
    try { return await (await import("./png-meta.js")).pngWithMeta(out, [["Title", I18N.t("draw.export.metaTitle")], ["Description", I18N.t(clear ? "draw.export.metaDesc.clear" : "draw.export.metaDesc.white", { scale: sc.toFixed(1) })], ...softwareFields()]); } catch (_) { /* saved without metadata */ }
  }
  return out;
}
const exwarn = (/** @type {string} */ msg) => { const w = Q("#ex-warn"); w.textContent = msg || ""; w.hidden = !msg; };
// every export goes through here: a failure is written in the page instead of being silent; true = the download was triggered (also what the «not saved» question calls)
async function doExport(/** @type {string} */ kind) {
  exwarn("");
  try {
    await start();
    if (K.editor.struct().isBlank()) { exwarn(I18N.t("draw.export.empty")); return false; }
    if (kind === "ket") { saveBlob(new Blob([await K.getKet()], { type: "application/json" }), exportName("ket")); if (window.toast) toast(I18N.t("draw.export.saved")); await Pulito.markSaved(); return true; }
    if (kind === "mol" || kind === "sdf") { await (await import("./disegno-esporta.js")).save(K, kind, Q("#ex-ion").value, exportName(kind), saveBlob); await Pulito.markSaved(); return true; }   // written by the Rust engine
    const clear = Q("#ex-nobg").checked && (kind === "png" || kind === "svg"), blob = await image(kind);
    if (!blob || !blob.size) throw new Error(I18N.t("draw.export.emptyImage"));
    saveBlob(blob, exportName(kind, clear));
    if (window.toast) toast(I18N.t("draw.export.saved"));
    await Pulito.markSaved(); return true;
  } catch (e_) { const e = /** @type {Lanciato} */ (e_); exwarn(I18N.t("draw.export.failed", { message: e && e.message ? e.message : e })); return false; }
}
// ONE «Export…» button opens a dialog: format (default .ket), then only the options that format has, the file name and Save
const HINT = /** @type {Record<string, string>} */ ({ ket: "draw.export.ket.title", mol: "draw.export.mol.title", sdf: "draw.export.sdf.title" });
function syncFmt() {
  const f = Q("#ex-fmt").value; Q("#ex-bgrow").hidden = !(f === "png" || f === "svg"); Q("#ex-ionrow").hidden = f !== "sdf";   // Transparent: PNG and SVG only; the adduct of the SDF m/z
  Q("#ex-hint").textContent = HINT[f] ? I18N.t(HINT[f]) : ""; Q("#ex-hint").hidden = !HINT[f];
}
Q("#ex-fmt").addEventListener("change", syncFmt); syncFmt(); Q("#ex-cancel").onclick = () => Q("#ex-dlg").close();
Q("#ex-open").onclick = () => { freshName(); syncFmt(); Q("#ex-dlg").showModal(); Q("#ex-save").focus(); };
Q("#ex-form").addEventListener("submit", (/** @type {Event} */ e) => { e.preventDefault(); Q("#ex-dlg").close(); const job = doExport(Q("#ex-fmt").value); if (K) window.sayLoading(job); });      // before the editor is in, its own notice shows
Q("#ex-ion").addEventListener("change", () => { NB.drawIon = Q("#ex-ion").value === "none" ? "" : Q("#ex-ion").value; nbSave(); });
Q("#kfail-retry").onclick = () => { retried = true; start().then(() => { retried = false; Q("#kframe").focus(); }, () => {}); };   // the button goes away with the notice: the focus moves to the editor, or back to the button of a new failure
let quickBusy = false, quickAgain = false;          // one «Draw» at a time: a double click would add the structure twice; a suggestion picked meanwhile is drawn next
Q("#ex-load").onclick = async () => { if (quickBusy) { quickAgain = true; return; } quickBusy = true; try { for (let drawn = "", first = true; first || (quickAgain && Q("#ex-smi").value.trim() && Q("#ex-smi").value !== drawn); first = false) { quickAgain = false; drawn = await quickDraw(); } } finally { quickBusy = false; } };
/** Draws the typed text and answers it as typed; the field is emptied only if it still holds that text. */
async function quickDraw() { let record = Q("#ex-load").dataset.record || ""; const typed = Q("#ex-smi").value; let v = typed.trim(); if (!v) return typed; try { await start(); } catch (_) { return typed; } /* a failed start has its own notice */ dnote(""); const named = await nameToSmiles(v, dnote, I18N.t.bind(I18N), name => { record = name; }); if (named === null) return typed; v = named;   // a name draws its first suggestion; never sent to Ketcher as text (query atoms)
  let late = false, timer = 0;   // after the 20 s limit nothing more is added and the field is left alone; an addFragment already sent to Ketcher cannot be called back
  try {   // ADDS next to what is drawn (never setMolecule: it would erase the student's work); Ketcher ignores some invalid SMILES without an error; an Indigo that never answers must not leave «Draw» dead
    const empty = !pieces().length;
    const changed = await Promise.race([(async () => { const before = await K.getKet(); if (late) return null; const text = (await laidOut(v)) || v; if (late) return null; await addUndoable(K, text, beside(K.editor.struct())); return await K.getKet() !== before; })(), new Promise(ok => { timer = setTimeout(() => { late = true; ok(null); }, 20000); })]);
    if (changed === null) dnote(I18N.t("draw.quick.slow")); else if (!changed) dnote(I18N.t("draw.quick.invalidNone"));
    else { if (empty && record) summary.remember(record); if (Q("#ex-smi").value === typed) { Q("#ex-smi").value = ""; Q("#ex-smi").dispatchEvent(new Event("input")); } fitZoom(K, Q("#kframe")); /* Ketcher brings the zoom back to 100 % after a paste */ drawLabels(); } }
  catch (e_) { const e = /** @type {Lanciato} */ (e_); dnote(I18N.t("draw.quick.invalid", { message: e.message })); }
  finally { clearTimeout(timer); }
  return typed; }

// Tabui's «Draw»: `when()` resolves when the editor is ready; `load(smiles)` shows a structure in it (undo restores the previous drawing)
window.TPDraw = { files: async (/** @type {File[]} */ list) => { await start(); await addFiles(list); }, menu: { add: menuAdd, ids: menuIds }, when: async () => { start().catch(() => {}); await everReady; return true; } /* never rejects: it stays pending while the failure notice shows, until a start succeeds */, load: async (/** @type {string} */ smi) => { await start(); if (!(await Pulito.confirmDiscard("load"))) return false; await K.setMolecule(smi); await Pulito.markSaved(); try { fitZoom(K, Q("#kframe")); } catch (_) { /* zoom is cosmetic */ } return true; }, mark: async (/** @type {[number, number][]} */ pairs) => { await start(); return markBonds(pairs); }, highlight: async (/** @type {any[]} */ layers) => { await start(); return (await import("./disegno-evidenza.js")).highlight(layers); }, image, fit: () => fitZoom(K, Q("#kframe")), info: showInfo, smiles: async () => { await start(); return plainSmiles(await indigo(() => K.getSmiles())); }, partial: async () => { await start(); return indigo(() => partialExport(K, undefined, ids => pieceMolfile(ids))); }, ready: () => !!K, undo: (/** @type {boolean} */ redo) => { const ed = K && K.editor; if (!ed || typeof ed.undo !== "function" || typeof ed.redo !== "function") return; try { redo ? ed.redo() : ed.undo(); } catch (_) { /* nothing left to undo or redo */ } } };
let direct = false; document.addEventListener("tpview", e => { const again = !direct; direct = false; if (/** @type {any} */ (e).detail.view === "draw") { if (again) start(); initCerca((k, p) => I18N.t(k, p), dnote); } });   // `direct`: the first tpview of a direct address does not start again an editor that already failed
try { if (S.view === "draw") { direct = true; start(); initCerca((k, p) => I18N.t(k, p), dnote); } } catch (_) { /* S not there yet: the first tpview starts it */ }   // a direct address (#/draw, Cmd+Shift+R): the editor starts without waiting for the engine
document.addEventListener("nbloaded", () => { if (K) { restored = false; restore(); } });

// ------------------------------------------------------------------ label under a molecule: right click = copy the formula or the mass
// geometry of the labels (same numbers as drawLabels): a box per structure, in the user units of Ketcher's svg
function labelBoxes() {
  if (!K || !K.editor || !K.editor.render || !(Q("#lb-f").checked || Q("#lb-m").checked)) return [];
  const sc = K.editor.render.options.microModeScale || 40, size = 13;
  return structures().map(d => {
    const lines = labelParts(d), w = Math.max(...lines.map(l => textWidth(l, size))), x = d.cx * sc, y = d.y * sc + 30;
    return { d, x0: x - w / 2 - 6, x1: x + w / 2 + 6, y0: y - size - 4, y1: y + (lines.length - 1) * size * 1.3 + 8 };
  });
}
function labelHit(/** @type {MouseEvent} */ ev) {
  try {
    const svg = K.editor.render.paper.canvas, m = svg.getScreenCTM(); if (!m) return null;
    const pt = svg.createSVGPoint(); pt.x = ev.clientX; pt.y = ev.clientY; const u = pt.matrixTransform(m.inverse());
    const b = labelBoxes().find(b => u.x >= b.x0 && u.x <= b.x1 && u.y >= b.y0 && u.y <= b.y1);
    return b ? b.d : null;
  } catch (_) { return null; }
}
const SKEY = typeof NOMI !== "undefined" ? NOMI.KEY("draw.boxes") : "qqq.draw.boxes";
function sideApply(/** @type {boolean} */ hidden, /** @type {boolean} */ auto = false) {
  const returnFocus = auto && hidden && document.activeElement?.closest("#v-draw aside");
  if (!auto) sideAuto.byPerson(hidden);
  sideSlide(Q("#v-draw"), hidden, auto, K, () => { if (kFit) kFit(); }, () => fitZoom(/** @type {DrawKet} */ (K), Q("#kframe")));
  const b = Q("#side-toggle"), tl = Q("#side-toggle .tl"), word = hidden ? "draw.side.show" : "draw.side.hide"; tl.setAttribute("data-i18n", word); tl.textContent = I18N.t(word); b.setAttribute("aria-label", tl.textContent);      // the key follows the state: the page translated again keeps the word
  Q(hidden ? "#side-corner" : "#side-row").appendChild(b);   // the button sits above the cards, or in the canvas corner when they are hidden
  const hb = document.getElementById("sb-toggle"); if (hb && !hb.hidden && !Q("#v-draw").hidden) { hb.setAttribute("aria-pressed", hidden ? "false" : "true"); hb.classList.toggle("on", !hidden); const key = hidden ? "cmd.panel.show" : "cmd.panel.hide", tx = I18N.t(key), tl = hb.querySelector(".tl"); if (tl) { tl.setAttribute("data-i18n", key); tl.textContent = tx; } if (innerWidth >= 900) hb.setAttribute("aria-label", tx); }
  if (returnFocus) hb?.focus({ preventScroll: true });
  if (!auto) try { localStorage.setItem(SKEY, hidden ? "0" : "1"); } catch (_) { /* storage not available */ }
}
Q("#side-toggle").onclick = () => sideApply(!Q("#v-draw").classList.contains("noside"));
const sideAuto = sideAutoHide(() => Q("#v-draw").classList.contains("noside"), sideApply);
try { if (localStorage.getItem(SKEY) === "0") { Q("#v-draw").classList.add("noside"); Q("#side-toggle .tl").setAttribute("data-i18n", "draw.side.show"); Q("#side-toggle .tl").textContent = I18N.t("draw.side.show"); Q("#side-toggle").setAttribute("aria-label", I18N.t("draw.side.show")); Q("#side-corner").appendChild(Q("#side-toggle")); } } catch (_) { /* default: visible */ }
everReady.then(() => sideAuto.start());       // after the first good start: the catalog is complete, the button texts are real
// ------------------------------------------------------------------ trackpad: a two-finger swipe sideways moves the drawing; it must not go back in the page history
function frameExtras(/** @type {HTMLIFrameElement} */ fr) {
  const d = fr.contentDocument; if (!d) return;
  d.documentElement.style.overscrollBehaviorX = "none"; d.body.style.overscrollBehaviorX = "none";
  d.addEventListener("wheel", (/** @type {WheelEvent} */ e) => { if (!e.ctrlKey && Math.abs(e.deltaX) > Math.abs(e.deltaY)) e.preventDefault(); }, { passive: false });
}
// ------------------------------------------------------------------ shortcuts card: depends on the device (macOS / Windows and Linux / tablet)
(() => {
  const mac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent), coarse = matchMedia("(pointer:coarse)").matches, mod = mac ? "\u2318" : "Ctrl";
  const t = I18N.t;
  const rows = [[`${mod} C / V / X`, t("draw.keys.copyPasteCut")], [`${mod} Z`, t("draw.keys.undo")], [mac ? "\u21e7 \u2318 Z" : "Ctrl Y", t("draw.keys.redo")], [`${mod} A`, t("draw.keys.selectAll")],
    [mac ? "\u232b" : t("draw.keys.delete.key"), t("draw.keys.delete")], [t("draw.keys.shiftClick.key"), t("draw.keys.shiftClick")], [t("draw.keys.drag.key"), t("draw.keys.drag")], ["Esc", t("draw.keys.escape")],
    [t("draw.keys.rightClick.key"), t("draw.keys.rightClick")]];
  if (coarse) rows.push([t("draw.keys.twoFingers.key"), t("draw.keys.twoFingers")], [t("draw.keys.pen.key"), t("draw.keys.pen")], [t("draw.keys.longPress.key"), t("draw.keys.longPress")]);
  else rows.push([t("draw.keys.trackpad.key"), t("draw.keys.trackpad")]);
  Q("#keys-body").innerHTML = `<table>${rows.map(r => h`<tr><td>${r[0]}</td><td>${r[1]}</td></tr>`).join("")}</table>`;
})();
import("./disegno-verifica.js").then(m => m.mountCheck()).catch((/** @type {unknown} */ e) => console.error("QqQ Draw: check card", e))   // structure check card, its own module
  .then(() => import("./disegno-cip.js")).then(m => m.mountCip()).catch((/** @type {unknown} */ e) => console.error("QqQ Draw: CIP card", e));   // R/S and E/Z card after it
import("./disegno-sottostruttura.js").then(m => m.mountSub()).catch((/** @type {unknown} */ e) => console.error("QqQ Draw: substructure search", e)); import("./disegno-riquadri.js").then(m => m.mountCards(), e => console.info(e));   // substructure menu rows; cards that fold
