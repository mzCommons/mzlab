// @ts-strict
"use strict";
// Guided tour of the Dati view: low-resolution (chapters 1-2), Disegno (3, tour-draw.js), high-resolution (4, tour-hr.js) and the story of the example files (5, tour-story.js).
// Global object TOUR, no external libraries. Pure JS, accessible dialog and spotlight.

function computePosition(rect, dialogWidth, dialogHeight, vw, vh) {
  if (vw < 700) {
    return {
      top: Math.max(8, vh - dialogHeight - 12),
      left: Math.max(8, Math.round((vw - dialogWidth) / 2)),
      side: "bottom-dock"
    };
  }
  const MARGIN = 12;
  // 1. Below
  let top = rect.bottom + MARGIN;
  let left = Math.max(8, Math.min(rect.left, vw - dialogWidth - 8));
  if (top + dialogHeight <= vh - 8) {
    return { top: Math.max(8, top), left, side: "bottom" };      // a target out of sight leaves the bubble, and its buttons, at the edge of the window
  }
  // 2. Above
  top = rect.top - MARGIN - dialogHeight;
  left = Math.max(8, Math.min(rect.left, vw - dialogWidth - 8));
  if (top >= 8) {
    return { top: Math.min(top, Math.max(8, vh - dialogHeight - 8)), left, side: "top" };
  }
  // 3. Right
  left = rect.right + MARGIN;
  top = Math.max(8, Math.min(rect.top, vh - dialogHeight - 8));
  if (left + dialogWidth <= vw - 8) {
    return { top, left, side: "right" };
  }
  // 4. Left
  left = rect.left - MARGIN - dialogWidth;
  top = Math.max(8, Math.min(rect.top, vh - dialogHeight - 8));
  if (left >= 8) {
    return { top, left, side: "left" };
  }
  // Fallback: pick the side with the most clearance
  const spaceBottom = vh - rect.bottom;
  const spaceTop = rect.top;
  if (spaceBottom >= spaceTop) {
    return { top: Math.min(vh - dialogHeight - 8, rect.bottom + MARGIN), left: Math.max(8, Math.min(rect.left, vw - dialogWidth - 8)), side: "bottom" };
  }
  return { top: Math.max(8, rect.top - MARGIN - dialogHeight), left: Math.max(8, Math.min(rect.left, vw - dialogWidth - 8)), side: "top" };
}

// Opening steps of «Your data», kept only when on screen as the tour starts (files waiting for the first click).
const PASSI_INIZIALI = [
  { id: "samples", opt: true, target: () => document.getElementById("wtable") },
  { id: "first", opt: true, target: () => document.getElementById("wtable")?.offsetParent ? document.querySelector("#flst .fl[data-k]") : null }
];
/** Drops the optional steps whose target is not visible now. @template {{ opt?: boolean, target: () => any }} T @param {T[]} lista @returns {T[]} */
const passiVisibili = lista => lista.filter(st => !st.opt || (el => !!el && el.offsetParent !== null && el.getBoundingClientRect().width > 0)(st.target()));

const TOUR = (() => {
  const STORAGE_KEY = NOMI.KEY("tour.lr");
  const STEPS_CAP1 = [
    {
      id: "file",
      prep: openFileDrawer,
      target: () => document.getElementById("sb-pane")
    },
    {
      id: "groups",
      prep: openFileDrawer,
      target: () => document.querySelector("#flst .fgh")
    },
    {
      id: "tic",
      target: () => document.querySelector(".pnl.chrom") || (typeof E !== "undefined" && E.panels && E.panels.find(p => p.type === "chrom")?.el)
    },
    {
      id: "instant",
      target: () => document.querySelector(".pnl.chrom canvas"),
      prova: true,
      initProva: () => {
        const p = (typeof E !== "undefined" && E.panels) ? E.panels.find(q => q.type === "chrom") : null;
        return { cur: p ? p.cur : null, sel: p ? p.sel : null };
      },
      attesa: state => {
        const p = (typeof E !== "undefined" && E.panels) ? E.panels.find(q => q.type === "chrom") : null;
        if (!p) return false;
        return p.cur !== state.cur || p.sel !== state.sel;
      }
    },
    {
      id: "spectrum",
      target: () => document.querySelector(".pnl.spec") || (typeof E !== "undefined" && E.panels && E.panels.find(p => p.type === "spec")?.el)
    },
    {
      id: "xic",
      target: () => document.querySelector(".pnl.spec") || (typeof E !== "undefined" && E.panels && E.panels.find(p => p.type === "spec")?.el),
      prova: true,
      initProva: () => {
        const count = (typeof E !== "undefined" && E.panels) ? E.panels.filter(p => p.type === "xic").length : 0;
        return { count };
      },
      attesa: state => {
        const count = (typeof E !== "undefined" && E.panels) ? E.panels.filter(p => p.type === "xic").length : 0;
        return count > state.count;
      }
    },
    {
      id: "xicpanel",
      target: () => document.querySelector(".pnl.xic") || document.querySelector('#pbar [data-a="xic"]')
    }
  ];

  const STEPS_CAP2 = [
    {
      id: "zoom",
      target: () => document.querySelector('#pbar [data-a="izoom"]')?.closest(".tbg") || document.getElementById("pbar") || document.querySelector(".pnl.chrom .hd")
    },
    {
      id: "keys",
      target: () => [...document.querySelectorAll(".pnl.chrom .clh")].find(el => el.offsetParent) || document.querySelector(".pnl.chrom canvas")
    },
    {
      id: "navfile",
      opt: true,
      target: () => document.getElementById("g-file")
    },
    {
      id: "add",
      target: () => document.getElementById("g-add")
    },
    {
      id: "side_by_side",
      target: () => [...document.querySelectorAll(".arrange-grip")].find(el => !el.hidden && el.offsetParent) || document.querySelector(".pnl.chrom .hd")
    },
    {
      id: "panel",
      target: () => document.getElementById("pbar") || document.querySelector(".pnl.chrom .hd")
    },
    {
      id: "bar",
      target: () => document.getElementById("stbar")
    },
    {
      id: "method",
      target: () => document.getElementById("np-method")
    },
    {
      id: "info",
      target: infoButton
    }
  ];

  let cap1 = STEPS_CAP1, cap2 = STEPS_CAP2;
  // the chapters loaded on first use: script and global (their steps in the order of the tour)
  const LAZY = { 3: ["tour-draw.js", "TOURDRAW"], 4: ["tour-hr.js", "TOURHR"], 5: ["tour-story.js", "TOURSTORY"] };
  let capHr = /** @type {any[]} */ ([]);
  const stepsOf = (/** @type {number} */ cap) => cap === 1 ? cap1 : cap === 3 ? TOURDRAW.steps : cap === 4 ? capHr : cap === 5 ? TOURSTORY.steps : cap2;

  let active = false;
  let curCap = 1;
  let curStep = 0;
  let prevFocus = null;
  /** @type {null | (() => void)} closes the open invitation (TOURINVITO.apri) and drops its timer and key listener */
  let invClose = null;
  let tryTimer = null;
  let provaState = null;
  let currentTargetEl = null, targetOf = null;      // the control of the step on screen, and how to find it again
  let followTimer = 0, placed = "", aimUntil = 0;
  // what undoes the preparation of the step on screen (e.g. closes the drawer the step opened)
  let curLeave = null;
  // the stored name of the example the tour itself loaded (never a file of the student's); set only by caricaEsempio, cleared once the choice at the end is made.
  // A name, not the file objects: a later upload rebuilds E.files
  /** @type {string | null} */ let exampleName = null;
  const exampleLive = () => exampleName ? E.files.filter(f => !f.gone && (f.file || "").split("#")[0] === exampleName) : [];
  let waiting = 0;      // the loading the step on screen waits for

  /** @returns {HTMLButtonElement | null} */
  function infoButton() { return document.querySelector("button.hq[data-help=header]"); }

  // the file list is a drawer of the toolbar: the tour opens it for the steps about the list and closes it again when the step ends
  function openFileDrawer() {
    if (window.BARRA && BARRA.isDataView() && !BARRA.isOpen("file")) {
      const wasOpen = BARRA.isOpen();
      BARRA.show("file", { noFocus: true, instant: true });
      return () => { if (!wasOpen) BARRA.close(false); };
    }
  }

  let memState = null;   // fallback when localStorage is unavailable: the invitation must not return at every step
  const readState = () => {
    try { const v = localStorage.getItem(STORAGE_KEY); if (v) return v; } catch (_) { /* storage blocked: the tour state is simply not remembered */ }
    return memState;
  };
  const saveState = status => {
    memState = status;
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify({ state: status, date: new Date().toISOString() }));
    } catch (_) { /* storage blocked: the tour state is simply not saved */ }
  };

  const ensureStyles = () => {
    if (document.getElementById("tour-styles")) return;
    const st = document.createElement("style");
    st.id = "tour-styles";
    st.textContent = `
      #tour-spotlight {
        position: fixed;
        pointer-events: none;
        border-radius: 8px;
        outline: 2px solid var(--accent, #3b4350);
        box-shadow: 0 0 0 200vmax rgba(0, 0, 0, 0.45);
        z-index: 6990;
        box-sizing: border-box;
      }
      #tour-dialog {
        position: fixed;
        z-index: 7000;
        width: 320px;
        max-width: calc(100vw - 16px);
        background: var(--panel, #fff);
        color: var(--ink, #25282c);
        border: 1px solid var(--line, #e2e5ea);
        border-radius: 8px;
        box-shadow: 0 4px 20px rgba(0, 0, 0, 0.25);
        padding: 12px 14px;
        box-sizing: border-box;
        font: 13px/1.4 system-ui, -apple-system, sans-serif;
      }
      #tour-dialog .tour-arrow {
        position: absolute;
        width: 10px;
        height: 10px;
        background: var(--panel, #fff);
        border: 1px solid var(--line, #e2e5ea);
        transform: rotate(45deg);
      }
      #tour-dialog.tour-side-bottom .tour-arrow {
        top: -6px; left: var(--ta, 24px); border-right: none; border-bottom: none;
      }
      #tour-dialog.tour-side-top .tour-arrow {
        bottom: -6px; left: var(--ta, 24px); border-left: none; border-top: none;
      }
      #tour-dialog.tour-side-right .tour-arrow {
        left: -6px; top: var(--ta, 20px); border-top: none; border-right: none;
      }
      #tour-dialog.tour-side-left .tour-arrow {
        right: -6px; top: var(--ta, 20px); border-bottom: none; border-left: none;
      }
      #tour-dialog.tour-side-bottom-dock .tour-arrow {
        display: none;
      }
      #tour-dialog .tour-hd {
        font-size: 11px;
        font-weight: 600;
        color: var(--muted, #687080);
        margin-bottom: 4px;
      }
      #tour-dialog h3 {
        margin: 0 0 6px;
        font-size: 15px;
        font-weight: 650;
        color: var(--ink, #25282c);
      }
      #tour-dialog p {
        margin: 0 0 8px;
        font-size: 13px;
        line-height: 1.45;
        color: var(--ink, #25282c);
      }
      #tour-dialog .tour-try {
        margin: 0 0 10px;
        padding: 6px 8px;
        background: var(--soft, #f0f3f6);
        border-radius: 6px;
        font-size: 12px;
        color: var(--ink, #25282c);
        border-left: 3px solid var(--accent, #3b4350);
      }
      #tour-dialog .tour-ft {
        display: flex;
        align-items: center;
        justify-content: space-between;
        margin-top: 10px;
        padding-top: 8px;
        border-top: 1px solid var(--line, #e2e5ea);
      }
      #tour-dialog .tour-btns {
        display: flex;
        gap: 6px;
        align-items: center;
      }
      #tour-btn-skip {
        background: none;
        border: none;
        padding: 0 4px;
        min-height: 24px;
        color: var(--muted, #687080);
        text-decoration: underline;
        font-size: 12px;
        cursor: pointer;
      }
      #tour-btn-next, #tour-btn-cont, #tour-btn-fine {
        background: var(--accent, #3b4350);
        color: var(--on-accent, #fff);
        border: 1px solid var(--accent, #3b4350);
        border-radius: 5px;
        padding: 4px 12px;
        font-weight: 500;
        cursor: pointer;
      }
      #tour-btn-back, #tour-btn-fine-cap1 {
        background: var(--panel, #fff);
        color: var(--ink, #25282c);
        border: 1px solid var(--line, #e2e5ea);
        border-radius: 5px;
        padding: 4px 10px;
        cursor: pointer;
      }
      #tour-btn-back:disabled {
        opacity: var(--off);
        cursor: default;
      }
      #tour-live {
        position: absolute;
        width: 1px;
        height: 1px;
        overflow: hidden;
        clip: rect(0, 0, 0, 0);
      }
    `;
    document.head.appendChild(st);
  };

  const getEl = (id, attrs = {}) => {
    let el = document.getElementById(id);
    if (!el) {
      el = document.createElement("div");
      el.id = id;
      for (const k in attrs) el.setAttribute(k, attrs[k]);
      document.body.appendChild(el);
    }
    return el;
  };
  const getSpotlightEl = () => getEl("tour-spotlight");
  const getDialogEl = () => {
    const el = getEl("tour-dialog", { "aria-modal": "false", "aria-labelledby": "tour-ttl", "aria-describedby": "tour-txt" });
    el.setAttribute("role", "dialog");
    return el;
  };
  const getLiveEl = () => getEl("tour-live", { "aria-live": "polite" });

  const onScreen = el => !!el && el.offsetParent !== null && el.getBoundingClientRect().width > 0;
  // the panels of a step can be built again, or move, after it is shown: the light stays on the control, and where it was while there is none
  const targetRect = () => {
    if (!onScreen(currentTargetEl)) { const el = targetOf?.(); if (!onScreen(el)) return null; currentTargetEl = el; }
    return currentTargetEl.getBoundingClientRect();
  };
  const placeOf = r => [r.top, r.left, r.width, r.height].join();
  const follow = () => {
    const r = active && currentTargetEl && targetRect(); if (!r) return;
    // panels that arrive just after the step is shown push its target out of the window: the page goes to it again. Later the page is the reader's.
    if (performance.now() < aimUntil && (r.bottom <= 0 || r.top >= innerHeight)) aim();
    if (placeOf(r) !== placed) updatePosition();
  };
  const aim = () => currentTargetEl.scrollIntoView({ block: "center", behavior: FRAME.behavior() });

  const updatePosition = () => {
    if (!active || !currentTargetEl) return;
    const r = targetRect();
    if (!r) return;
    placed = placeOf(r);
    const spot = getSpotlightEl();
    const dlg = getDialogEl();

    if (FRAME.calm()) {
      spot.style.transition = "none";
    } else {
      spot.style.transition = "top 150ms ease, left 150ms ease, width 150ms ease, height 150ms ease";
    }

    const pad = 6;
    spot.style.top = Math.max(0, r.top - pad) + "px";
    spot.style.left = Math.max(0, r.left - pad) + "px";
    spot.style.width = (r.width + pad * 2) + "px";
    spot.style.height = (r.height + pad * 2) + "px";

    const dlgW = dlg.offsetWidth || 320;
    const dlgH = dlg.offsetHeight || 160;
    const pos = computePosition(r, dlgW, dlgH, window.innerWidth, window.innerHeight);

    dlg.style.top = pos.top + "px";
    dlg.style.left = pos.left + "px";
    dlg.className = "tour-side-" + pos.side;
    // the arrow points at the centre of the target (kept inside the bubble)
    const horiz = pos.side === "bottom" || pos.side === "top";
    const aim = horiz ? r.left + r.width / 2 - pos.left : r.top + r.height / 2 - pos.top, len = horiz ? dlgW : dlgH;
    dlg.style.setProperty("--ta", Math.round(Math.max(10, Math.min(aim, len - 20)) - 5) + "px");
  };

  let rafScroll = null;
  const onScrollOrResize = () => {
    if (!active) return;
    if (rafScroll) FRAME.cancel(rafScroll);
    rafScroll = FRAME.next(updatePosition);
  };

  const stopTryTimer = () => {
    if (tryTimer) {
      clearInterval(tryTimer);
      tryTimer = null;
    }
    provaState = null;
  };

  // a step of the story whose files are not open yet: the bubble stays where it is, says so and keeps «Skip tour»; the step is shown when they are
  const waitFiles = step => {
    const me = ++waiting, dlg = document.getElementById("tour-dialog"), say = I18N.t("tour.story.wait");
    getLiveEl().textContent = say;
    if (dlg) {
      dlg.setAttribute("aria-busy", "true");
      dlg.querySelector("#tour-txt").textContent = say;
      dlg.querySelectorAll(".tour-try, .tour-btns").forEach(x => x.remove());
      dlg.querySelector("#tour-btn-skip")?.focus();
      updatePosition();
    }
    step.load().catch(e => { console.error(e); }).then(ok => {
      // the files did not open (no network, a file of the student's came in): the page has said why, and the tour does not ask for them again and again
      if (active && me === waiting) { if (ok) renderStep(true); else TOUR.salta(); }
    });
  };

  const renderStep = (loaded = false) => {
    stopTryTimer();
    waiting++;
    const list = stepsOf(curCap);
    if (curStep >= list.length) {
      if (curCap === 1) {
        TOUR.continua();
        return;
      }
      TOUR.fine();
      return;
    }

    let step = list[curStep];
    if (curLeave) { const f = curLeave; curLeave = null; f(); }
    if (step.load && !loaded && !step.ready()) { waitFiles(step); return; }
    if (step.prep) { const back = step.prep(); if (typeof back === "function") curLeave = back; }

    let targetEl = step.target();
    const c = curCap === 1 && typeof TOURCARICA !== "undefined" && TOURCARICA.passo(step, targetEl);      // lab: nothing loaded yet
    if (c) { step = c; targetEl = c.target(); }
    if (!onScreen(targetEl)) {
      console.debug("Tour: target missing for step", step.id);
      curStep++;
      renderStep();
      return;
    }

    currentTargetEl = targetEl;
    targetOf = step.target;
    aimUntil = performance.now() + 3000;
    aim();

    const totalSteps = list.length;
    const stepNumber = curStep + 1;
    const chapterName = I18N.t(`tour.cap${curCap}`);
    const headerText = I18N.t("tour.step", { n: stepNumber, tot: totalSteps, cap: chapterName });
    const titleText = I18N.t(`tour.${step.id}.title`);
    const bodyText = I18N.t(`tour.${step.id}.text` + (step.id === "keys" && document.documentElement.classList.contains("ptr-touch") ? ".touch" : ""));
    const provaText = step.prova ? I18N.t(`tour.${step.id}.try`) : "";

    const dlg = getDialogEl();
    dlg.removeAttribute("aria-busy");
    const isCap1End = curCap === 1 && curStep === list.length - 1;
    const isCap2End = curCap !== 1 && curStep === list.length - 1;

    let tryHtml = "";
    if (step.prova && provaText) {
      tryHtml = `<div class="tour-try"><b>${I18N.t("tour.try")}</b> ${provaText}</div>`;
    }

    let endCap1Html = "";
    if (isCap1End) {
      endCap1Html = `<p style="font-weight:600;margin-top:6px;border-top:1px solid var(--line);padding-top:6px">${I18N.t("tour.end_cap1_text")}</p>`;
    }

    let buttonsHtml = "";
    if (isCap1End) {
      buttonsHtml = `
        <button type="button" id="tour-btn-back">${I18N.t("tour.back")}</button>
        <button type="button" id="tour-btn-fine-cap1">${I18N.t("tour.end")}</button>
        <button type="button" id="tour-btn-cont">${I18N.t("tour.continue")}</button>
      `;
    } else if (isCap2End) {
      buttonsHtml = `
        <button type="button" id="tour-btn-back">${I18N.t("tour.back")}</button>
        <button type="button" id="tour-btn-fine">${I18N.t("tour.end")}</button>
      `;
    } else {
      const backDisabled = (curCap !== 2 && curStep === 0) ? "disabled" : "";
      buttonsHtml = `
        <button type="button" id="tour-btn-back" ${backDisabled}>${I18N.t("tour.back")}</button>
        <button type="button" id="tour-btn-next">${I18N.t("tour.next")}</button>
      `;
    }

    dlg.innerHTML = `
      <div class="tour-arrow"></div>
      <div class="tour-hd">${headerText}</div>
      <h3 id="tour-ttl">${titleText}</h3>
      <p id="tour-txt">${bodyText}</p>
      ${tryHtml}
      ${endCap1Html}
      <div class="tour-ft">
        <button type="button" id="tour-btn-skip">${I18N.t("tour.skip")}</button>
        <div class="tour-btns">${buttonsHtml}</div>
      </div>
    `;

    // Live announcer for screen readers
    const live = getLiveEl();
    live.textContent = I18N.t("tour.announcement", { n: stepNumber, tot: totalSteps, title: titleText });

    // Bind event handlers
    const btnSkip = dlg.querySelector("#tour-btn-skip");
    if (btnSkip) btnSkip.onclick = () => TOUR.salta();

    const btnBack = dlg.querySelector("#tour-btn-back");
    if (btnBack) btnBack.onclick = () => TOUR.indietro();

    const btnNext = dlg.querySelector("#tour-btn-next");
    if (btnNext) btnNext.onclick = () => TOUR.avanti();

    const btnCont = dlg.querySelector("#tour-btn-cont");
    if (btnCont) btnCont.onclick = () => TOUR.continua();

    const btnFineCap1 = dlg.querySelector("#tour-btn-fine-cap1");
    if (btnFineCap1) btnFineCap1.onclick = () => TOUR.fine();

    const btnFine = dlg.querySelector("#tour-btn-fine");
    if (btnFine) btnFine.onclick = () => TOUR.fine();

    updatePosition();
    setTimeout(updatePosition, 160);

    // Focus primary action button
    const priBtn = btnNext || btnCont || btnFine;
    if (priBtn) priBtn.focus();

    if (step.startTry) tryTimer = step.startTry(() => { stopTryTimer(); renderStep(); });
    // Setup "Prova tu" observation
    if (step.prova && step.attesa && step.initProva) {
      provaState = step.initProva();
      tryTimer = setInterval(() => {
        if (!active) {
          stopTryTimer();
          return;
        }
        if (step.attesa(provaState)) {
          stopTryTimer();
          TOUR.avanti();
        }
      }, 300);
    }
  };

  const onKeyDown = e => {
    if (!active) return;
    const dlg = document.getElementById("tour-dialog");
    if (!dlg || !dlg.contains(e.target)) return;

    if (e.key === "Escape") {
      e.preventDefault();
      TOUR.salta();
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      TOUR.avanti();
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      TOUR.indietro();
    } else if (e.key === "Enter") {
      if (e.target.tagName !== "BUTTON") {
        e.preventDefault();
        TOUR.avanti();
      }
    }
  };

  return {
    get active() { return active; },
    get cap() { return curCap; },
    get step() { return curStep; },

    offri: () => {
      if (active) return;
      if (window.MZLAB_PHONE) return;
      if (window.BANCO && BANCO.on()) return;
      if (typeof E === "undefined" || !E.files || !E.files.length) return;
      if (readState()) return;
      saveState("invited");   // the invitation appears once per browser, whatever the answer
      TOUR.mostraInvito();
    },

    mostraInvito: () => {
      if (document.getElementById("tour-invito")) return;
      ensureStyles();
      let off = false;
      invClose = () => { off = true; };   // closed before its script is in: nothing opens
      loadScript("tour-dopo.js").then(() => { if (!off) invClose = TOURINVITO.apri(() => TOUR.inizia(1, 0)); }).catch(console.error);
    },

    chiudiInvito: () => {
      if (invClose) invClose();
      invClose = null;
      document.getElementById("tour-invito")?.remove();
    },

    inizia: (cap = 1, step = 0) => {
      TOUR.chiudiInvito();
      if (LAZY[cap] && !window[LAZY[cap][1]]) { loadScript(LAZY[cap][0]).then(() => TOUR.inizia(cap, step)).catch(console.error); return; }
      ensureStyles();
      const act = document.activeElement;
      prevFocus = (act && act !== document.body && !act.closest("#helppop")) ? act : infoButton();
      active = true;
      curCap = cap;
      curStep = step;
      if (cap === 1) cap1 = passiVisibili([...PASSI_INIZIALI, ...STEPS_CAP1]);
      if (cap === 4) capHr = passiVisibili(TOURHR.steps);
      if (cap === 2) cap2 = passiVisibili(STEPS_CAP2);   // the file picker is not shown with one file: its step waits for the second

      window.addEventListener("scroll", onScrollOrResize, { passive: true });
      window.addEventListener("resize", onScrollOrResize, { passive: true });
      document.addEventListener("fullscreenchange", onScrollOrResize);
      document.addEventListener("keydown", onKeyDown);
      clearInterval(followTimer);
      followTimer = setInterval(follow, 250);

      renderStep();
    },

    vai: (cap, step) => {
      if (!active) {
        TOUR.inizia(cap, step);
        return;
      }
      if (cap === 2 && curCap !== 2) cap2 = passiVisibili(STEPS_CAP2);
      curCap = cap;
      curStep = step;
      renderStep();
    },

    avanti: () => {
      if (!active) return;
      const list = stepsOf(curCap);
      if (curStep < list.length - 1) {
        curStep++;
        renderStep();
      } else if (curCap === 1) {
        TOUR.continua();
      } else {
        TOUR.fine();
      }
    },

    indietro: () => {
      if (!active) return;
      if (curStep > 0) {
        curStep--;
        renderStep();
      } else if (curCap === 2) {
        curCap = 1;
        curStep = cap1.length - 1;
        renderStep();
      }
    },

    continua: () => {
      curCap = 2;
      curStep = 0;
      cap2 = passiVisibili(STEPS_CAP2);
      renderStep();
    },

    // the tour of the Disegno view: its own chapter, and it leaves the state of the Dati invitation alone
    disegno: () => TOUR.inizia(3, 0),
    // the tour of the high-resolution bench (tour-hr.js): its own chapter; like Disegno it leaves the Dati invitation alone
    hr: () => TOUR.inizia(4, 0),
    // the story of the example files (tour-story.js), from the step where it was left
    story: () => loadScript("tour-story.js").then(() => TOURSTORY.start()).catch(console.error),

    fine: () => {
      if (curCap === 5) TOURSTORY.left(0);
      if (curCap < 3) saveState("done");
      TOUR.chiudiEScegli();
    },

    // Esc, «Skip tour» and «Finish» all end the same way: a tour that loaded its own example file asks what to do with it
    salta: () => {
      if (curCap < 3) saveState("skipped");
      if (curCap === 5) TOURSTORY.left(curStep);
      TOUR.chiudiEScegli();
    },

    chiudiEScegli: () => {
      const story = curCap === 5, ask = story ? TOURSTORY.names().length > 0 : curCap !== 3 && exampleLive().length > 0;
      TOUR.chiudi();
      if (!ask) return;
      if (story) { loadScript("tour-dopo.js").then(() => TOURSCELTA.apri({ many: true, keep: () => {}, remove: TOURSTORY.remove })).catch(console.error); return; }
      loadScript("tour-dopo.js").then(() => TOURSCELTA.apri({ keep: () => { exampleName = null; }, remove: () => TOUR.togliEsempio() })).catch(console.error);
    },

    // closes the example file and what came from it (panels, XICs, integrations, selection) as «Remove all files» does, but at once and with no Undo:
    // only the file the tour loaded (by its name) is closed, so a file of the student's own is never touched
    togliEsempio: async () => {
      const mine = exampleLive();
      exampleName = null;
      if (!mine.length) return;
      const rs = mine.map(fileRemoval);
      rs.forEach((r, i) => r.take(i < rs.length - 1));
      await Promise.all(rs.map(r => r.free(true))).catch(() => { /* not in the browser store (desktop): nothing to free */ });
      if (typeof renderFiles === "function") renderFiles();
      await reindexAfterFree();
      if (typeof uiSave === "function") uiSave();
    },

    chiudi: () => {
      stopTryTimer();
      waiting++;
      if (curLeave) { const f = curLeave; curLeave = null; f(); }
      active = false;
      currentTargetEl = targetOf = null;
      clearInterval(followTimer);

      window.removeEventListener("scroll", onScrollOrResize);
      window.removeEventListener("resize", onScrollOrResize);
      document.removeEventListener("fullscreenchange", onScrollOrResize);
      document.removeEventListener("keydown", onKeyDown);

      const spot = document.getElementById("tour-spotlight");
      if (spot) spot.remove();
      const dlg = document.getElementById("tour-dialog");
      if (dlg) dlg.remove();
      document.getElementById("tour-live")?.remove();      // the screen-reader announcer of the steps: nothing of the tour stays in the page

      const targetFocus = (prevFocus && document.body.contains(prevFocus) && prevFocus !== document.body) ? prevFocus : infoButton();
      if (targetFocus) {
        try { targetFocus.focus(); } catch (_) { /* focus is only a help: the target may be hidden or removed */ }
      }
    },

    caricaEsempio: async (hr = false) => {
      if (typeof loading === "function") loading(true, I18N.t("load.demo.opening"));
      try {
        const src = hr ? "HRMS-0min.mzML" : "FullScan-15min.mzML", res = await fetch("static/esempi/" + src);
        if (!res.ok) throw new Error(src + ": " + res.status);
        const blob = await res.blob();
        const file = new File([blob], "Example-" + src);
        // the tour points at the sample table first and at the file after: the example does not open by itself
        if (typeof OPENNOW !== "undefined") OPENNOW.noAuto();
        if (typeof upload === "function") {
          await upload([file], "data");
        }
        // the example opens at once: wait for its row in the side list, then point at the sample table and at the first file
        const poll = setInterval(() => {
          const l = document.getElementById("loading");
          if ((!l || l.hidden) && document.querySelector("#flst .fl[data-k]")) {
            clearInterval(poll);
            exampleName = file.name;
            TOUR.inizia(hr ? 4 : 1, 0);
          }
        }, 200);
        setTimeout(() => clearInterval(poll), 30000);
      } catch (err) {
        if (typeof loading === "function") loading(false);
        console.error("Tour example load error:", err);
      }
    }
  };
})();

if (typeof window !== "undefined") {
  window.TOUR = TOUR;
  // «New session» / «Start from scratch»: the invitation is a user datum too, so it comes back with the clean slate
  const hard = window.qqHardReset;
  if (typeof hard === "function") {
    window.qqHardReset = () => { try { localStorage.removeItem(NOMI.KEY("tour.lr")); } catch (_) { /* storage blocked: nothing to reset */ } return hard(); };
  }
}

if (typeof module !== "undefined") {
  module.exports = { computePosition, TOUR };
}
