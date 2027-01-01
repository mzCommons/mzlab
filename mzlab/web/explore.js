// @ts-strict
// @ts-noany
// @ts-check
// Data view base: notices (toast), theme and colours, notebook save and sync, session boot and UI restore, file list (order, groups, colours, drag and drop).
// Data exploration starts from the total chromatogram; the student decides what to extract.
// Classic script: its functions are page globals used by the other Dati scripts (pannelli.js, grafici.js, ...).

window.toast = function(/** @type {string} */ msg, ms = 3000) {
  let t = document.getElementById("toast-container");
  if (!t) {
    t = document.createElement("div");
    t.id = "toast-container";
    t.className = "toast-container";
    t.setAttribute("role", "status");
    t.setAttribute("aria-live", "polite");
    document.body.appendChild(t);
  }
  const el = document.createElement("div");
  el.className = "toast-msg";
  el.textContent = msg;
  t.appendChild(el);
  setTimeout(() => el.classList.add("show"), 10);
  setTimeout(() => {
    el.classList.remove("show");
    setTimeout(() => el.remove(), 400);
  }, ms);
};

/**
 * An informational notice that stays on the page until it is closed (the reset note, the release notice, the engine notices) goes away by itself after `ms` (20 s):
 * the timer stands still while the pointer is over it or the focus is inside it, and an X closes it at once (added unless `x` is false: the notice has its own).
 * Notices that ask for an action are not given this. Returns the function that closes it.
 * @param {HTMLElement} el the notice, already in the page
 * @param {{ ms?: number, x?: boolean, onClose?: (by: string) => void }} [o]
 */
window.avvisoAuto = function(el, o = {}) {
  let left = o.ms || 20000, t0 = 0, tm = 0, done = false, over = false, inside = false;
  /** @param {string} by */
  const close = by => { if (done) return; done = true; clearTimeout(tm); el.remove(); if (o.onClose) o.onClose(by); };
  const go = () => { if (done || tm || over || inside) return; t0 = Date.now(); tm = window.setTimeout(() => close("time"), left); };
  const stop = () => { if (!tm) return; clearTimeout(tm); tm = 0; left = Math.max(1000, left - (Date.now() - t0)); };
  el.addEventListener("mouseenter", () => { over = true; stop(); });
  el.addEventListener("mouseleave", () => { over = false; go(); });
  let previous = /** @type {HTMLElement | null} */ (null); el.addEventListener("focusin", e => { if (!inside) previous = e.relatedTarget instanceof HTMLElement ? e.relatedTarget : null; inside = true; stop(); });
  el.addEventListener("focusout", e => { if (!el.contains(/** @type {Node | null} */ (e.relatedTarget))) { inside = false; go(); } });
  if (o.x !== false && !el.querySelector("button.x")) {
    // the shared close X (index.html)
    const b = document.createElement("button"); b.type = "button"; b.className = "x"; b.textContent = "×";
    b.setAttribute("aria-label", I18N.t("avviso.close")); b.onclick = () => {
      const back = el.contains(document.activeElement) ? previous : null;
      close("x");
      if (back?.isConnected && document.activeElement === document.body) back.focus({ preventScroll: true });
    }; el.appendChild(b);
  }
  go();
  return () => close("api");
};

"use strict";
// user preferences (settings gear): text size, theme, chart colours, high resolution (hr: automatic | off, tolerance in ppm, decimals; see hr.js). Filled from localStorage by uipLoad() (settings.js).
const UIP = { theme: "light", tone: "slate", pal: "file", palAuto: true, hrPpm: 5, hrDec: 4, xicLens: true, uvLens: true, xicFull: false };      // tone: "slate" (default), "day" (Daylight), "paper", "sage", "lavender", "graphite" (light theme only)
const UIP_DEFAULT = Object.freeze({ ...UIP });          // for the bug report: which settings the user changed (names only)
// peak labels, background levels and axis ticks: at least 3 decimals (2.243e+6); area and height columns use I18N.sciE
const fmtA = (/** @type {number} */ v) => !Number.isFinite(v) || v === 0 ? "0" : Math.abs(v) >= 1e4 || Math.abs(v) < 0.01 ? v.toExponential(3) : (+v.toPrecision(4)).toString();
let EXPORTING = false;          // true while a plot is drawn for a saved image
// ---- chart colours (settings: "Colori grafici"). PAL = categorical colours of the current palette (filled in place by setPal, so every user of PAL follows it);
// files of the Full Scan tab that have a time get a SEQUENTIAL scale ordered by time (seqColor), see paintFiles.
function isDark() {
  if (EXPORTING) return false;
  if (typeof UIP !== "undefined") {
    if (UIP.theme === "dark") return true;
    if (UIP.theme === "light") return false;
  }
  return !!(typeof window !== "undefined" && window.matchMedia && window.matchMedia("(prefers-color-scheme: dark)").matches);
}
window.isDark = isDark;

const CIVIDIS = ["#00204d", "#00336f", "#39486b", "#575c6d", "#707173", "#8a8779", "#a69d75", "#c4b56c", "#e4cf5b", "#ffea46"];
const CIVIDIS_DARK = ["#7dd3fc", "#93c5fd", "#c7d2fe", "#e0e7ff", "#fef08a", "#fde047"];
const OKABE = ["#0072B2", "#E69F00", "#009E73", "#D55E00", "#CC79A7", "#56B4E9", "#F0E442", "#000000", "#7a3b9b", "#8a8a8a"];
const OKABE_DARK = ["#56B4E9", "#F0E442", "#34d399", "#fb923c", "#f472b6", "#38bdf8", "#fde047", "#f8fafc", "#c084fc", "#cbd5e1"];
const PALS = /** @type {Record<string, Palette>} */ ({
  // by time: one blue hue, light (first) to dark (last); the dark theme keeps every step visible on the dark ground
  time: {
    seq: ["#a9cbf2", "#6fa3e0", "#3a74bf", "#1d4a8f", "#0b2a5c"], seqDark: ["#e6f0ff", "#a9cbf2", "#6fa3e0", "#4a7fc4", "#3a68a8"], a: 0, b: 1, aDark: 0, bDark: 1,
    cat: ["#1f77b4", "#e6550d", "#2ca02c", "#9467bd", "#d62728", "#17becf", "#bcbd22", "#e377c2", "#8c564b", "#0b6e4f", "#f2a900", "#5b5fc7"],
    catDark: ["#60a5fa", "#fb923c", "#4ade80", "#c084fc", "#f87171", "#38bdf8", "#facc15", "#f472b6", "#2dd4bf", "#a3e635", "#fbbf24", "#818cf8"],
    blank: "#8a8a8a", blankDark: "#9ca3af", std: "#4d4d4d", stdDark: "#cbd5e1"
  },
  // CVD-safe: cividis + Okabe-Ito (bright in dark mode)
  cb: {
    seq: CIVIDIS, seqDark: CIVIDIS_DARK, a: 0, b: 0.75, aDark: 0, bDark: 1.0,
    cat: OKABE, catDark: OKABE_DARK,
    dash: true, blank: "#8a8a8a", blankDark: "#9ca3af", std: "#4d4d4d", stdDark: "#cbd5e1"
  },
  // Monochrome black & white with line widths for distinct traces
  bw: {
    seq: ["#000000", "#333333", "#666666", "#999999"],
    seqDark: ["#ffffff", "#cccccc", "#999999", "#666666"],
    a: 0, b: 1.0, aDark: 0, bDark: 1.0,
    cat: ["#000000", "#222222", "#444444", "#666666", "#111111", "#333333", "#555555", "#777777"],
    catDark: ["#ffffff", "#e0e0e0", "#b8b8b8", "#909090", "#f0f0f0", "#d0d0d0", "#a8a8a8", "#808080"],
    dash: true, blank: "#777777", blankDark: "#aaaaaa", std: "#333333", stdDark: "#dddddd"
  },
});
// default: one colour per file, no time scale, continuous lines; colours checked by tests/test_palette_file.py
PALS.file = { ...PALS.time, plain: true, cat: ["#387bda", "#c28917", "#2ea481", "#1e6f00", "#5438a0", "#901853", "#4f3419", "#7f6961"],
  catDark: ["#89a9f1", "#c3972a", "#348dcf", "#349d62", "#9477fc", "#c276a2", "#f1bafe", "#f69a9a"] };
const PAL = /** @type {string[]} */ ([]);
function setPal(/** @type {string} */ mode) {
  UIP.pal = PALS[mode] ? mode : "file";
  const P = PALS[UIP.pal], dark = isDark();
  PAL.length = 0; PAL.push(...(dark && P.catDark ? P.catDark : P.cat));
  document.documentElement.dataset.pal = UIP.pal;
}
setPal(UIP.pal);
// u in 0..1 -> colour of the current palette's sequential scale
function seqColor(/** @type {number} */ u) {
  const P = PALS[UIP.pal], dark = isDark();
  const seq = /** @type {string[]} */ (dark && P.seqDark ? P.seqDark : P.seq);
  const a = /** @type {number} */ (dark && P.aDark != null ? P.aDark : P.a);
  const b = /** @type {number} */ (dark && P.bDark != null ? P.bDark : P.b);
  const x = (a + (b - a) * u) * (seq.length - 1), i = Math.min(Math.floor(x), seq.length - 2), f = x - i;
  const c = (/** @type {string} */ h) => [1, 3, 5].map(k => parseInt(h.slice(k, k + 2), 16)), A = c(seq[i]), B = c(seq[i + 1]);
  return "#" + A.map((v, k) => Math.round(v + (B[k] - v) * f).toString(16).padStart(2, "0")).join("");
}
/** The one back / forward arrow of the program (the same drawing as the file arrows of the header): a chevron. @param {number} d -1 = back, 1 = forward @param {number} [n] size in px */
const chevron = (d, n = 16) => `<svg width="${n}" height="${n}" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="${d < 0 ? "M10.5 3l-5 5 5 5" : "M5.5 3l5 5-5 5"}"/></svg>`;
/** @type {(s: string) => any} */
const Q = s => document.querySelector(s);
const EH = (/** @type {unknown} */ t) => String(t).replace(/[&<>"]/g, c => (/** @type {Record<string, string>} */ ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }))[c]);
const fmtFormula = (/** @type {string | undefined} */ f) => !f ? "" : EH(f).replace(/([A-Z][a-z]?|\))(\d+)/g, "$1<sub>$2</sub>");
const fmtAdduct = (/** @type {string|undefined} */ a) => !a ? "" : fmtFormula(a).replace(/(\d*[+\-−]+)$/, "<sup>$1</sup>");
// formula in plain text for the canvas (subscript digits)
const subText = (/** @type {unknown} */ f) => String(f || "").replace(/\d/g, d => "₀₁₂₃₄₅₆₇₈₉"[+d]);
window.fmtFormula = fmtFormula; window.fmtAdduct = fmtAdduct;
const KIND = /** @type {Record<string, string>} */ ({ full: "Full Scan", ms2: "MS2 (Product Ion)", mrm: "MRM" });
const kindOf = (/** @type {FileAperto} */ f) => window.SIMUI && SIMUI.n(f) > 0 ? I18N.t("canali.sim.kind") : f.kind === "empty" ? I18N.t("kind.empty") : f.kind === "trace" ? I18N.t(`files.mode.${modeOf(f)}`) : KIND[f.kind] || f.kind;
// the experiment kinds (Full Scan, MS2, MRM) never share a graph: each has its block of panels; panels and files belong to one ("pre": the file still being indexed, tic-provvisorio.js)
// f.gone = removed from the session (the file on disk is untouched)
const tabFiles = (t = E.tab) => E.files.filter((/** @type {FileAperto} */ f) => (f._pre ? t === "pre" && f.kind !== "ms2" : f.kind === t) && !f.gone);
// every experiment type is on one page (blocks in low resolution, bench cells in high): tabPanels() = all the panels; a panel holds ONE type; E.tab = type of the current file
const lrTog = () => !(window.BANCO && BANCO.on());
/** @param {string} [t] */ const tabPanels = t => (t === undefined ? E.panels : E.panels.filter((/** @type {Bag} */ p) => p.tab === (t ?? E.tab)));
// group of a file in the list: its user group (lista-file.js), else its acquisition mode (`modeOf`, ordine.js): "m.<mode>" in low resolution, "hr.<mode>" in the bench; the SIM channels of a file make it a SIM one
const grpOf = (/** @type {FileAperto} */ f) => f.ugrp ? "u:" + f.ugrp : (window.BANCO && BANCO.on()) ? (f.kind === "mrm" ? (["standard", "sample", "blank"].includes(f.type) ? f.type : "sample") : "hr." + hrGroup(f)) : "m." + (window.SIMUI && SIMUI.n(f) > 0 ? "sim" : modeOf(f)); const mkOf = (/** @type {any} */ f) => f.manual ? [] : (f.scan_names || []), mkNames = (/** @type {any[]} */ fs) => [...new Set(fs.flatMap(mkOf))]; const mkHead = (/** @type {{ g: string, fs: any[] }} */ G) => { const n = mkNames(G.fs); return n.length ? `<small class="mk">\u00b7 ${EH(n.slice(0, 2).join(", ") + (n.length > 2 ? "\u2026" : ""))}</small>` : ""; };   // the maker's names of the experiment (EMS, Q1 MS, Full ms2: `scan_names` of the engine) of the files of a group; none for a kind the student set by hand; in the group header, after the generic kind, in the maker's own case (the header is upper case): «FULL SCAN · EMS»
// the entries of a physical file that is open together (the Full Scan and the MS2 part of a DDA file)
const sibsOf = (/** @type {FileAperto} */ f) => E.files.filter((/** @type {FileAperto} */ x) => (x === f || !x.gone) && fileBase(x.file) === fileBase(f.file));
const TOL0 = 1.0;                                   // dated instrument: XIC window of +-1 Da

// ------------------------------------------------------------------ loading screen
// Small inline icons follow the button's colour.
const IC_DL = '<svg aria-hidden="true" width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" style="vertical-align:-1px;margin-right:4px"><path d="M6 1v7M3 5.5 6 8.5 9 5.5M1.5 11h9"/></svg>';
const panelToolIcon = (/** @type {string} */ body) => `<svg aria-hidden="true" focusable="false" width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;
// Automatic detection fills the peak. Manual integration marks the two ends of the interval.
const IC_AUTO = panelToolIcon('<path d="M1 14C4 14 3.5 4 6 4S8 14 12 14Z" fill="currentColor" fill-opacity=".4"/><path d="M12 1Q12.4 4 15 4.5Q12.4 5 12 8Q11.6 5 9 4.5Q11.6 4 12 1Z" fill="currentColor" stroke-width=".8"/>');
const IC_MAN = panelToolIcon('<path d="M1.5 7v7h13V7M1.5 12C6 12 5 2 8 2s2 10 6.5 10"/>');
const IC_DEL_INT = panelToolIcon('<path d="M1 14C4 14 3.5 4 6 4S8 14 12 14h3M10.5 2l4.5 4.5M15 2l-4.5 4.5"/>');
const IC_ZOOM = panelToolIcon('<circle cx="6.5" cy="6.5" r="4.6"/><path d="M10 10l4.6 4.6M4.4 6.5h4.2M6.5 4.4v4.2"/>');
const IC_FIT = panelToolIcon('<path d="M2 6V2h4m4 0h4v4m0 4v4h-4m-4 0H2v-4M5 10l2-4 2 3 2-1"/>');
// enlarge the panel: arrows pointing out (the browser full screen of the header has corners)
const IC_FS = '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" style="vertical-align:-2px"><path d="M8.5 1.5h4v4M12.5 1.5 8 6M5.5 12.5h-4v-4M1.5 12.5 6 8"/></svg>';
// restore the panel: arrows pointing in
const IC_FSX = '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" style="vertical-align:-2px"><path d="M12 5.5H8.5V2M8.5 5.5 13 1M2 8.5h3.5V12M5.5 8.5 1 13"/></svg>';
const IC_SMOOTH = '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M1 11L2.6 7.5 4 10.5 5.6 5.5 7 9.5 8.6 4.5 10 8.5 11.6 6 13 9.5 15 7" stroke-width="1" stroke-opacity=".6"/><path d="M1 11C4 11 5 4 8 4s4 7 7 7" stroke-width="2"/></svg>';
const IC_RANGE = '<svg width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 2v10M12 2v10M2 7h10M4.5 4.7 2 7l2.5 2.3M9.5 4.7 12 7l-2.5 2.3"/></svg>';
const IC_LOCK = '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" style="vertical-align:-2px"><rect x="2.5" y="6.2" width="9" height="6.3" rx="1.2"/><path d="M4.5 6.2V4.3a2.5 2.5 0 0 1 5 0v1.9"/></svg>';
const IC_UNLOCK = '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" style="vertical-align:-2px"><rect x="2.5" y="6.2" width="9" height="6.3" rx="1.2"/><path d="M4.5 6.2V4.3a2.5 2.5 0 0 1 4.8-1"/></svg>';
// the loading phrases (ldNext, ldShow, ldRefresh) are in avvio.js: the first one shows at once, then one every 5 s; a status text or loading(true) never swaps the phrase early
let ldSlow = 0;
/** @param {boolean} on @param {string} [msg] */ function loading(on, msg) {
  const L = Q("#loading");
  if (on) {
    ldSince = Date.now(); ldMsg = msg ? { text: msg, pct: null } : null; ldRefresh();
    clearTimeout(ldSlow); ldSlow = setTimeout(() => { if (!window.qqFailed && !Q("#loading").hidden && !ldMsg && !window.qqPhaseCur) { ldMsg = { text: I18N.t("load.slow"), pct: null }; ldRefresh(); } }, 20000);
    // engine start and data loading: the ions (one analyser per load)
    ldIon(true);
    // a phrase already turning (first start) goes on with its 5 s clock
    if (!ldTimer) { ldNext(); ldTimer = setInterval(ldNext, 5000); } L.hidden = false;
  } else {
    // a failed engine start keeps its message (and the «start from scratch» button) on screen
    if (window.qqFailed) return;
    if (window.ldClearBootTimer) window.ldClearBootTimer();
    const wait = Math.max(0, 900 - (Date.now() - ldSince));
    clearTimeout(ldSlow); setTimeout(() => {
      L.classList.add("fade-out"); ldMsg = null;
      // the button of a stuck start goes with its veil (it would come back with the next one)
      setTimeout(() => { L.hidden = true; L.classList.remove("fade-out"); ldIon(false); ldAction(""); clearInterval(ldTimer); clearInterval(ldDotTimer); ldTimer = null; }, 400);
    }, wait);
  }
}

// progress bar for any API call (the work runs in the worker) that lasts more than ~1 s; the loading screen already covers file opening
(() => {
  const bar = () => document.getElementById("busybar"); let pending = 0, timer = 0; const orig = window.fetch.bind(window);
  const update = () => { const b = bar(); if (b) b.hidden = !(pending > 0 && !timer && Q("#loading").hidden && window.qqReady); };
  window.fetch = (input, init) => {
    const url = typeof input === "string" ? input : (input && /** @type {any} */ (input).url) || "";
    if (!/^(\.\/)?api\//.test(url)) return orig(input, init);
    if (!pending++) timer = setTimeout(() => { timer = 0; update(); }, 1000);
    const done = () => { if (!--pending) { clearTimeout(timer); timer = 0; } update(); };
    const p = orig(input, init); p.then(done, done); return p;
  };
})();

// ------------------------------------------------------------------ notebook (saved next to the data)
let nbTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null), nbLast = "", nbBase = /** @type {Bag} */ ({}), nbRemote = /** @type {Bag | null} */ (null), nbGen = 0, nbPost = 0, nbQueue = /** @type {Promise<unknown>} */ (Promise.resolve()), nbFlight = /** @type {Promise<unknown>} */ (Promise.resolve());      // one save at a time; a save overtaken by a newer one is dropped (its stale read of the stored copy, merged after the newer save moved nbBase, would write the old notebook back)
// schema of the notebook: bump it when a field changes meaning and migrate in nbLoad (2: NB.session in the format samples/1)
const NB_V = 2;
const nbPlain = (/** @type {unknown} */ v) => !!v && typeof v === "object" && !Array.isArray(v);
// what comes back from the storage can be old, empty or damaged: only a plain object is accepted and the fields the program iterates over must have the right type
function nbClean(/** @type {Bag} */ j) {
  if (!nbPlain(j) || j.error) return {};
  const o = { ...j };
  if ("session" in o && o.session != null && !Array.isArray(o.session)) delete o.session;
  if ("ui" in o && o.ui != null && !nbPlain(o.ui)) delete o.ui;
  if (o.session) o.session = o.session.filter((/** @type {Bag} */ f) => nbPlain(f) && typeof f.file === "string");
  if (o.ui) NBP.cleanRows(o.ui);
  for (const key of ["aside", "coming"]) if (o.ui && !Array.isArray(o.ui[key])) delete o.ui[key];
  if (o.ui) FILEIDX.markOld(o.ui);
  return o;
}
// two tabs (or a stale tab after the browser was closed and reopened) must not overwrite each other: only the fields THIS tab changed since it read the notebook win over the stored copy
function nbMerge(/** @type {Bag} */ remote) {
  const out = { ...nbClean(remote) }, now = Date.now(), mine = /** @type {string[]} */ ([]), same = (/** @type {unknown} */ a, /** @type {unknown} */ b) => a === b || JSON.stringify(a) === JSON.stringify(b);
  for (const k of new Set([...Object.keys(NB), ...Object.keys(nbBase)])) {
    if (k === "_f" || same(NB[k], nbBase[k]) || nbHeld && (k === "ui" || k === "session")) continue;
    mine.push(k); if (NB[k] === undefined) delete out[k]; else out[k] = NB[k];
  }
  out._f = NBLWW.stamp(out, mine, now); out._v = NB_V; out._t = now; return out;
}
/** The fields of this tab that a write of another one, made on an older copy, put back as they were: they count as changed again. @param {Bag} r the stored notebook */
function nbCovered(r) {
  let n = 0;
  for (const [k, t] of Object.entries(nbWrote)) {
    if (NBLWW.at(r, k) >= t || nbHeld && (k === "ui" || k === "session")) continue;
    if (JSON.stringify(r[k]) === JSON.stringify(NB[k])) delete nbWrote[k]; else { nbBase[k] = structuredClone(r[k]); nbLast = ""; n++; }
  }
  return n > 0;
}
function nbSave(now = false) {
  clearTimeout(/** @type {number} */ (nbTimer)); if (window.QQ_RESETTING) return;      // a reset clears the storage: the closing page must not write its old notebook back
  if (nbUnread) { if (JSON.stringify(NB) !== nbLast) NBP.lost(JSON.stringify(nbMerge(nbBase))); return; }
  const go = async (/** @type {number} */ gen) => {
    // not read yet (a save would erase the stored notebook), or nothing changed: no request (fewer aborted saves on reload)
    if (window.QQ_RESETTING || gen !== nbGen || !nbEverLoaded || JSON.stringify(NB) === nbLast) return;
    let remote = nbRemote;
    if (!now) {
      await nbFlight;
      const fresh = await nbRead(1);
      if (window.QQ_RESETTING || gen !== nbGen) return;
      if (fresh) { remote = fresh; nbCovered(fresh); }
      if (JSON.stringify(NB) === nbLast) return;
    }
    remote = NBP.peek(remote || nbBase) || remote;      // the last change of a tab that closed before its write arrived
    const out = nbMerge(remote || nbBase), body = JSON.stringify(out), snap = JSON.stringify(NB), post = ++nbPost;
    nbLast = ""; if (now) NBP.keep(body);      // Keep edits and deletions relative to the last confirmed base until this write succeeds.
    return nbFlight = fetch("api/notebook", { method: "POST", body, keepalive: true }).catch(() => null).then(r => {
      if (post !== nbPost || window.QQ_RESETTING) return;
      if (!r?.ok) { if (!now && gen === nbGen) NBP.keep(body); NBP.refused(body); return; }
      nbLast = snap; nbBase = JSON.parse(snap); nbRemote = JSON.parse(body); for (const k in out._f) if (out._f[k] === out._t) nbWrote[k] = out._t; NBP.done(body); nbOther?.postMessage(1);
    });
  };
  if (now) return go(++nbGen); else nbTimer = setTimeout(() => { const gen = ++nbGen; nbQueue = nbQueue.then(() => go(gen)).catch(() => {}); }, 500);      // closing the page does not wait for the queue
}
let nbEverLoaded = false, nbNamed = /** @type {Set<string>} */ (new Set());      // nbNamed: the files the notebook names at load (open, removed or set aside), read by restoreRows (shell.js)
const nbWrote = /** @type {Record<string, number>} */ ({});      // field -> date of the last write of this tab
let nbHeld = false;        // another tab saved other work: ui and session are not written until the user chooses (nb-tabs.js)
const nbOther = typeof BroadcastChannel === "function" ? new BroadcastChannel("mzlab-notebook") : null; if (nbOther) nbOther.onmessage = () => nbSync();
let nbUnread = false;      // the stored notebook could not be read: nothing is written over it (nb-non-salvato.js says so and tries again)
// Refresh old slots before comparing revisions. Initial load migrates after pending edits.
async function nbRead(attempts = 3, migrate = true) {
  for (let i = 0; i < attempts; i++) {
    try { const r = await fetch("api/notebook"), j = await r.json(); if (r.ok && !j?.error) { const fresh = nbClean(j); if (migrate) await NBP.legacySlots(fresh); return fresh; } } catch (_) { /* asked again */ }
    if (i + 1 < attempts) await new Promise(ok => setTimeout(ok, 200 * (i + 1)));
  }
  return null;
}
async function nbLoad() {
  ++nbGen; ++nbPost; const read = await nbRead(3, false); let j = read || {}; nbUnread = !read;
  const stored = JSON.stringify(j), again = nbUnread ? null : NBP.take(j, nbClean); if (again) j = again; Object.assign(NB, j);
  // Migrate slots before recording the baseline. Persist them on the next real edit.
  await NBP.legacySlots(NB);
  // a field the page set while the notebook was still being read (a file opened at once) is in no store yet: it is not part of the baseline, and it is saved now
  const own = Object.keys(NB).filter(k => NB[k] != null && !(k in j)), snap = JSON.stringify(NB); nbBase = JSON.parse(again ? stored : snap); for (const k of own) delete nbBase[k];
  nbRemote = j; nbLast = own.length ? "" : snap;
  nbEverLoaded = true; nbNamed = new Set([...(NB.session || []), ...((NB.ui && NB.ui.files) || [])].map((/** @type {Bag} */ f) => String(f.file).split("#")[0]).concat(NB.ui?.aside || []));
  if (again) { nbLast = ""; nbSave(true); } else if (own.length) nbSave();
  document.dispatchEvent(new Event("nbloaded"));
}
// back in the tab (after another tab or the browser was closed) the fields it did not change are refreshed from the stored notebook: the next save never undoes the other tab
async function nbSync(again = false) {
  if (!nbEverLoaded || nbUnread && !again) return;
  const post = nbPost; await nbFlight;
  const r = await nbRead();
  if (!r || post !== nbPost || window.QQ_RESETTING) return; nbRemote = r; nbUnread = false; if (nbCovered(r)) nbSave();      // null = offline engine: nothing to refresh
  for (const k of Object.keys(r)) if (JSON.stringify(NB[k]) === JSON.stringify(nbBase[k]) && k !== "ui" && k !== "session") { NB[k] = r[k]; nbBase[k] = structuredClone(r[k]); }
  if (nbHeld || !E.files.length || E.files[0]._pre || JSON.stringify([r.ui, r.session]) === JSON.stringify([nbBase.ui, nbBase.session])) return;
  const m = await import("./nb-tabs.js"); if (nbHeld || post !== nbPost || m.work(r) === m.work(nbBase)) return;
  nbHeld = true; m.ask({ keep: () => { nbHeld = false; nbBase.ui = nbBase.session = null; nbLast = ""; uiSave(true); } });
}
document.addEventListener("visibilitychange", () => { if (document.visibilityState === "visible") nbSync(); });
// the Disegno tab can be opened before any data file is loaded: the notebook (with the drawing) must be read first, otherwise the first save
// would overwrite the saved drawing with an empty one
window.nbEnsure = async () => { if (!nbEverLoaded) await nbLoad(); };
// Keep unresolved batch windows in the notebook for a later retry. Never
// expose them to drawing, manual export, history or integration tools.
const offlineBatch = new WeakMap(), readingBatch = new WeakSet();
const batchTarget = (/** @type {Bag} */ it) => it && Object.prototype.hasOwnProperty.call(it, "batch");
/** One panel as the notebook stores it (uiSave); the links are indices into E.panels. @param {any} p */
function panelRec(p, notebook = false) {
  const ints = window.INTCMP?.committed(p) ?? p.ints;
  return {
    type: p.type, tab: p.tab, title: p.title, x: p.x, y: p.y, w: p.w, h: p.type === "map" ? Math.max(200, p.h - MAPPA.extra(p)) : p.h, full: !!p.full, riga: p.full ? p.riga : undefined, quota: p.quota ?? undefined, kind: p.kind, smooth: p.smooth, area: window.SIMUI ? SIMUI.areaOf(p) : undefined, tol: p.tol,
    traces: (p.traces || []).map((/** @type {Bag} */ t) => ({ mz: t.mz, w: t.w, label: t.label, ion: t.ion || undefined, polarity: t.polarity || undefined, obs: t.obs || undefined, channel: t.channel || undefined, ppm: t.ppm, wda: t.wda, wins: t.ion && typeof savedWins === "function" ? savedWins(p.tab, t) : undefined, mdf: t.mdf, mzr: t.mzr })),
    channels: p.channels && p.channels.length ? p.channels : undefined,
    k: E.files[p.k]?.file ?? null, cur: p.cur ?? undefined, names: notebook ? undefined : E.files.map((/** @type {FileAperto} */ f) => f.file), away: p.away?.length ? p.away : undefined, r0: p.r0, r1: p.r1, level: p.level, prec: p.prec, ks: p.ks ? p.ks.map((/** @type {number} */ k) => E.files[k]?.file).filter(Boolean) : undefined, ptol: p.ptol ?? undefined, filt: p.filt || undefined, flv: p.flv ?? undefined, pin: p.pin || undefined, ranges: p.ranges || undefined, norm100: p.norm100 || undefined, all: p.all, zoom: p.zoom, anns: p.anns, note: p.note || undefined, ints: notebook && offlineBatch.has(p) ? [...ints, ...offlineBatch.get(p)] : ints, noise: p.noise || undefined, intExclusions: savedExclusions(p.intExclusions), tr: p.tr,
    link: p.link ? E.panels.findIndex((/** @type {Bag} */ q) => q.id === p.link) : -1, src: p.src ? E.panels.findIndex((/** @type {Bag} */ q) => q.id === p.src) : undefined,
    dda: p.dda != null ? E.panels.findIndex((/** @type {Bag} */ q) => q.id === p.dda) : undefined, dock: p.dock != null ? E.panels.findIndex((/** @type {Bag} */ q) => q.id === p.dock) : undefined, duo: p.duo != null ? E.panels.findIndex((/** @type {Bag} */ q) => q.id === p.duo) : undefined, extra: p.extra || undefined, sid: p.sid ?? undefined, ion: p.ion ?? undefined, avg: p.avg || undefined, imode: p.imode || null, intf: p.intf || "",
    averageWindow: p.type === "spec" && !p.uv && p.r0 < p.r1 && p.averageWindow?.[0] === p.r0 && p.averageWindow?.[1] === p.r1 ? [p.r0, p.r1] : undefined,
    spectrumView: !notebook && p.type === "spec" && !p.uv ? p.spectrumView : undefined,
    spectrumFilter: !notebook && p.type === "spec" && !p.uv && p.spectrumFilter ? TABPICCHI.filters(p.spectrumFilter) : undefined,
    uv: p.uv || undefined, uvslot: p.uvslot || undefined, lock: p.type === "spec" ? !!p.lock : undefined, sty: p.type === "spec" && p.sty ? p.sty : undefined, nrm: p.type === "spec" && p.nrm ? p.nrm : undefined, ymaxFix: p.type === "spec" && p.ymaxFix > 0 ? p.ymaxFix : undefined, rel: p.type === "spec" && typeof p.rel === "boolean" ? p.rel : undefined, sticks: p.type === "spec" && p.sticks ? true : undefined, dots: p.type === "spec" && p.dots ? true : undefined, mk: p.type === "spec" && p.mk != null ? (typeof p.mk === "number" ? p.mk : +!!p.mk) : undefined, noCont: p.type === "spec" && p.noCont ? true : undefined, thr: p.type === "spec" ? p.thr : undefined, nlab: p.type === "spec" ? p.nlab : undefined, dec: p.type === "spec" ? p.dec : undefined, meas: p.type === "spec" && p.meas ? p.meas : undefined, amp: p.amp && p.amp.length ? p.amp : undefined, tl: p.tl === undefined ? undefined : !!p.tl, overlay: p.overlay || undefined, etpk: typeof p.etpk === "boolean" ? p.etpk : undefined, lblOn: p.lblOn && p.lblOn.length ? p.lblOn : undefined, lblOff: p.lblOff && p.lblOff.length ? p.lblOff : undefined, lblz: p.type === "spec" && p.lblz ? true : undefined, lblr: p.type === "spec" && p.lblr ? true : undefined, nz: p.type === "spec" && p.nz ? true : undefined, pv: p.type === "spec" && p.pv ? p.pv : undefined, pdaAlign: p.pdaAlign || undefined, pdaDelay: p.pdaDelay ?? undefined, gdelay: p.gdelay || undefined, ms2tri: p.ms2tri || undefined, iso: p.iso || null, isoLast: p.isoLast || undefined, fondo: p.fondo && p.fondo.mode !== "none" ? p.fondo : undefined, clipDraw: p.clipDraw || undefined, mz0: p.mz0 ?? null, mz1: p.mz1 ?? null, xw: p.xw, mode: p.mode, log: p.log, hid: p.hid, bk: p.bk === "" || p.bk == null ? "" : E.files[+p.bk]?.file ?? "",
    ticbg: p.ticbg ? { ...p.ticbg, blank: E.files[parseInt(p.ticbg.blank)]?.file ?? "" } : undefined, adduct: p.adduct, bg: p.bg === "" || p.bg == null ? "" : p.bg === "w" || p.bg === "x" ? p.bg : E.files[+p.bg]?.file ?? "", bw0: p.bw0, bw1: p.bw1, bw2: p.bw2 ?? undefined, bw3: p.bw3 ?? undefined, bwi: p.bwi || undefined, mapKind: p.mapKind === "pda" ? "pda" : undefined, stripMs: p.stripMs, msTrace: p.msTrace, msMz: p.msMz, msFrom: p.msFrom, msOffset: p.msOffset, _msUsed: p._msUsed, scale: p.scale, gamma: p.scale === "gamma" ? p.gamma : undefined, norm: p.norm, corr: p.type === "map" ? p.corr : undefined, bgr: p.type === "map" && p.bgr ? p.bgr : undefined, zoomY: p.zoomY, ref: p.ref === "" || p.ref == null ? "" : E.files[+p.ref]?.file ?? "",
    spectrumSlot: p.type === "spec" && !p.uv ? NBP.slot(p) : undefined,
  };
}
// Only a unique live acquisition can own a saved exclusion. Rebind the trace key with the file index.
function savedExclusions(/** @type {unknown} */ entries) {
  if (!Array.isArray(entries) || !entries.length) return undefined;
  const owners = new Map();
  E.files.forEach((/** @type {Bag} */ f, /** @type {number} */ k) => {
    const id = typeof f?.sha256 === "string" && f.sha256.toLowerCase();
    if (id) owners.set(id, f.gone || owners.has(id) ? null : k);
  });
  return entries.flatMap(e => {
    const k = typeof e?.source === "string" ? owners.get(e.source.toLowerCase()) : null, ws = e?.windows;
    if (k == null || !/^[a-f0-9]{64}$/i.test(e.source) || e.action !== "exclude" || typeof e.at !== "string" || !Number.isFinite(Date.parse(e.at)) ||
        !Array.isArray(ws) || ![1,2].includes(ws.length) || !Array.from(ws).every(w => exclusionWindow(w, ws[0]))) return [];
    const windows = ws.map(({id,key,ion,a,b}) => ({id, k, key:key.replace(/^[acmx]\|[0-9]+\|/, key[0] + "|" + k + "|"), ion, a, b}));
    const details = Object.fromEntries(Object.entries(e.details || {}).filter(([,v]) => typeof v === "string" || typeof v === "boolean" || Number.isFinite(v)));
    return [{action:e.action, at:e.at, source:E.files[k].sha256, windows, details}];
  });
}
/** The rows read and not open: unticked ones («Choose», the other resolution) a reload must not open; ticked ones (`use`) are still coming and it must. */
const asideRows = (use = false) => { const l = unopenedRows().filter((/** @type {FileRiga} */ f) => !!f.use === use && f.kind in GORD).map((/** @type {FileRiga} */ f) => f.name); return l.length ? l : undefined; };
let uiTimer = /** @type {ReturnType<typeof setTimeout> | null} */ (null);
function uiSave(now = false) {
  clearTimeout(/** @type {number} */ (uiTimer));
  const run = () => {
    if (!E.files.length || E.files[0]._pre || readingBatch.has(E.files)) return;
    if (typeof AVVIO !== "undefined" && AVVIO.segnaSessione) AVVIO.segnaSessione(true);
    NB.session = SAMPLES_DOC.session(E.files.filter((/** @type {FileAperto} */ f) => !f.gone));
    NB.ui = {
      ionRatio: INTOPT.ir, // The engine derives the reference and tolerances from the standards.
      intCols: ["sn", "par", "q", "au"].filter(k => INTOPT[k]),
      contEx: window.LISTE ? LISTE.exclExport() : undefined,
      ref: { ...S.ref, k: S.ref.k === "auto" ? "auto" : E.files[S.ref.k]?.file ?? "auto" },
      tab: E.tab, cur: E.cur, msn: window.INF ? INF.state() : undefined, files: E.files.map((/** @type {FileAperto} */ f) => ({ file: f.file, label: f.label, vis: f.vis, color: f.colorSet ? f.color : undefined, place: f.place, gone: f.gone || undefined, ugrp: f.ugrp || undefined })), ugBy: E.ugBy, ugOrder: E.ugOrder, ugNone: E.ugNone, folders: FOLDERS.saved(), rowOrder: ST.order,
      panels: E.panels.filter((/** @type {Pannello} */ p) => !p._pre).map((/** @type {Pannello} */ p) => panelRec(p, true)), away: AWAY?.save(), hidden: HIDDEN.save(), aside: ST.files.length ? asideRows() : NB.ui?.aside, coming: ST.files.length ? asideRows(true) : NB.ui?.coming, mrmIds: 1, fileIds: 1
    };
    nbSave(now);
  };
  if (now) run(); else uiTimer = setTimeout(run, 800);
}
// Flush all views on hide, even without open files. A reset must not recreate the notebook.
const flushAll = () => { if (window.QQ_RESETTING) return; uiSave(true); nbSave(true); };
addEventListener("pagehide", flushAll);
document.addEventListener("visibilitychange", () => { if (document.visibilityState === "hidden") flushAll(); });

// colours of the saved images: always the light theme, whatever the page theme is (so a PNG is the same in light and dark); css() everywhere else
const EXPORT_LIGHT = /** @type {Record<string, string>} */ ({ "--panel": "#ffffff", "--line": "#e2e5ea", "--ink": "#25282c", "--muted": "#5e6676", "--accent": "#3b4350", "--warn": "#92400e", "--sel": "#eceef1", "--soft": "#f0f3f6", "--bg": "#ffffff", "--diff-pos": "#D55E00", "--diff-neg": "#0072B2" });
// opaque pale version of a trace colour (85% towards white): the area under a saved cascade trace
const lightTint = (/** @type {string} */ c) => { const m = /^#([0-9a-f]{6})$/i.exec(c); if (!m) return "#ffffff"; const v = parseInt(m[1], 16); return "#" + [v >> 16, v >> 8 & 255, v & 255].map(x => Math.round(x + (255 - x) * .85).toString(16).padStart(2, "0")).join(""); };
/** @param {string} n @returns {any} kept loose: picchi.js builds [sign, colour] pairs from it */ const ecss = n => EXPORTING && n in EXPORT_LIGHT ? EXPORT_LIGHT[n] : css(n);
const fz = () => EXPORTING ? 1 : window.QTZ || 1;        // text size of the graph labels: the Settings choice (settings.js sets QTZ), 1 in saved images; the browser zoom adds to it
const fpx = (/** @type {number} */ n, st = "") => `${st}${+(n * fz()).toFixed(1)}px system-ui`;
// ------------------------------------------------------------------ data (cached)
const J = (/** @type {string} */ u) => /** @type {Promise<any> | null | undefined} */ (/** @type {any} */ (window).TICPROV?.ask(u)) || fetch(u).then(async r => { const j = await r.json(); if (j.error) throw I18N.err(j); return j; });
// precursor + scan filter (high-resolution bench: the type of scan chosen in a cell) travel together in the "precursor" slot of the caches and the requests
const prk = (/** @type {unknown} */ pr, /** @type {string | undefined} */ ft) => ft ? `${pr ?? ""}~${ft}` : pr;
const prSplit = (/** @type {unknown} */ pr) => { const t = String(pr ?? ""), i = t.indexOf("~"); return i < 0 ? [/** @type {string} */ (pr ?? ""), ""] : [t.slice(0, i), t.slice(i + 1)]; };
const FT = (/** @type {string | undefined} */ ft) => ft ? `&filt=${encodeURIComponent(ft)}` : "";
const lvN = (/** @type {any} */ k) => Math.max(2, E.files[k]?.lv || 2);      // MSn level of a product file; getMs2Tr: its precursor > fragment pairs (unit resolution)
const getMs2Tr = (/** @type {string | number} */ k, lv = 2) => memo(`m2t${k}|${lv}`, () => J(`api/ms2tr?k=${k}&level=${lv}`)).then((/** @type {Bag} */ d) => d.files[0].transitions);
(() => {
  addEventListener("mzlab-index", (/** @type {any} */ e) => {
    const d = e && e.detail;
    if (!d || !d.name) return;
    // keyed by the base name: the parts of a multi-part file (x.mzML#full) share the early TIC of their file
    const base = fileBase(d.name), parts = E.files.filter((/** @type {FileAperto} */ x) => fileBase(x.file) === base);
    if (d.early_tic) {
      (E.earlyTic || (E.earlyTic = new Map())).set(base, d.early_tic);
      if (parts.length) {
        parts.forEach((/** @type {FileAperto} */ f) => { f._provisional = true; });
        redrawAll();
      }
    } else if (d.phase === "open" || d.frac >= 1) {
      if (E.earlyTic) E.earlyTic.delete(base);
      const shown = parts.filter((/** @type {FileAperto} */ f) => f._provisional);
      if (shown.length) {
        shown.forEach((/** @type {FileAperto} */ f) => { delete f._provisional; });
        redrawAll();
      }
    }
  });
})();
// the provisional TIC is the MS1 one: only a level 1 TIC of the whole file may show it
const earlyTicFor = (/** @type {string | null} */ name, /** @type {number} */ lv, /** @type {Map<string, any> | undefined} */ local, /** @type {((n: string) => any) | undefined} */ lr) =>
  lv === 1 && name ? (local && local.get(fileBase(name))) || (lr && lr(fileBase(name))) : null;
/** @param {string | number} k @param {string} kind @param {number} lv @param {number | string} [mz0] @param {number | string} [mz1] @param {unknown} [prec] @param {string} [filt] @param {number | null} [ptol] the precursor window in Da (default 0.6) */ const getChrom = (k, kind, lv, mz0, mz1, prec, filt, ptol) => {
  const key = `c${k}|${kind}|${lv}|${mz0 ?? ""}|${mz1 ?? ""}|${prec ?? ""}|${filt ?? ""}|${ptol ?? ""}`;
  const f = E.files[k], name = f ? f.file : null;
  const early = (kind === "tic" && mz0 == null && mz1 == null && prec == null && !filt && name) ? earlyTicFor(name, lv, E.earlyTic, (/** @type {any} */ (window).MZLAB_LR)?.earlyTic) : null;
  const url = `api/chrom?k=${k}&kind=${kind}&level=${lv}` + (mz0 != null ? `&mz0=${mz0}` : "") + (mz1 != null ? `&mz1=${mz1}` : "") + (prec ? `&prec=${prec}` + (ptol ? `&ptol=${ptol}` : "") : "") + FT(filt);
  if (early && !CACHE.has(key)) {
    CHROM1.once(key, () => J(url).then(res => {
      if (f) delete f._provisional; E.earlyTic?.delete(fileBase(name));      // the real one is here: when the places change and CACHE is empty, it is asked again
      if (E.files[k] !== f) return;      // moved meanwhile: this place is another file's
      CACHE.set(key, Promise.resolve(res));
      redrawAll();
    }).catch(() => {}));
    return Promise.resolve({ rt: early.rt, y: early.y || early.tic, provvisorio: true });
  }
  return CHROM1.sent(memo(key, () => J(url)));
};
// api/xicbin: 4 bytes = length of the JSON header {mz, tol, traces:[{k, n}]}, the header, zeros up to a multiple of 8, then per trace rt and y as float64; the same {k, rt, y} as api/xic
async function xicBin(/** @type {string} */ url) {
  const r = await fetch(url);
  if (!r.ok) { let m = new Error(I18N.t("err.http", { status: r.status })); try { const j = await r.json(); if (j && j.error) m = I18N.err(j); } catch (e) { /* not JSON */ } throw m; }
  const buf = await r.arrayBuffer(), hl = new DataView(buf).getUint32(0, true), head = JSON.parse(new TextDecoder().decode(new Uint8Array(buf, 4, hl)));
  let off = (4 + hl + 7) & ~7;
  const traces = head.traces.map((/** @type {Bag} */ t) => { const rt = rtArr(t.k, new Float64Array(buf, off, t.n)), y = f64Arr(new Float64Array(buf, off + 8 * t.n, t.n)); off += 16 * t.n; return { k: t.k, rt, y }; });
  return { mz: head.mz, tol: head.tol, traces };
}
// the caller in grafici.js spreads [mz, tol] from HR.xicArgs, so the middle arguments are a rest list for tsc
// channel: the XIC inside the scans of a channel (api/xic, canali.js) or, "ms2:PRECURSOR", of a precursor (xic-spettro.js), otherwise the whole level
const getXic = /** @type {(k: string | number, ...rest: (number | string | null | undefined)[]) => Promise<Bag>} */ ((k, mz, tol, lv, channel) => channel
  ? memo(`x${k}|${mz}|${tol}|${lv}|${channel}`, () => String(channel).startsWith("ms2:") ? XICBTN.frag(k, mz, tol, channel) : J(`api/xic?k=${k}&mz=${mz}&tol=${tol}&level=${lv}&channel=${encodeURIComponent(channel)}`).then(j => j.traces ? j.traces[0] : j))
  : memo(`x${k}|${mz}|${tol}|${lv}`, () => xicBin(`api/xicbin?k=${k}&mz=${mz}&tol=${tol}&level=${lv}`).then(j => j.traces[0])));
// + "&hr=0" when high resolution is switched off (hr.js)
const MERGE = () => (window.HR ? HR.q() : "");   // no merge flag: the engine decides (unit-resolution centroids are merged, profile and HR never)
const getSpec = (/** @type {string | number} */ k, /** @type {number | string} */ a, /** @type {number | string} */ b, /** @type {number} */ lv, /** @type {unknown} */ pr, /** @type {number[] | null | undefined} */ bg, sid = /** @type {number | null} */ (null)) => memo(`s${k}|${a}|${b}|${lv}|${pr}|${bg ? bg.join(",") : ""}|${sid ?? ""}`, () => J(`api/spectrum?k=${k}&rt0=${a}&rt1=${b}&level=${lv}&precursor=${prSplit(pr)[0]}${FT(prSplit(pr)[1])}${sid == null ? "" : "&sid=" + sid}` + (bg ? `&bgk=${bg[0]}&bgrt0=${bg[1]}&bgrt1=${bg[2]}&bgf=${bg[3] ?? 1}&bgclip=${bg[4] ?? 1}&bgev=1` + (bg[5] != null ? `&bgrt2=${bg[5]}&bgrt3=${bg[6]}` : "") : "") + MERGE()));
const getFormula = (/** @type {string} */ f, /** @type {string | undefined} */ ad) => J(`api/formula?f=${encodeURIComponent(MOLUI.formulaInput(f))}&adduct=${encodeURIComponent(MOLUI.formulaInput(ad || ""))}`);
// default adduct from the polarity of the visible files
// polarity of the files (read from the mzML): a small sign next to the name, the default adduct of a graph follows ITS files
const POLS = /** @type {Record<string, string[]>} */ ({ positive: ["+", "pol.positive"], negative: ["−", "pol.negative"], mixed: ["±", "pol.mixed"], unknown: ["?", "pol.unknown"] });
// the polarity: beside a file only its sign (+, −, ±; the tooltip says "Positive ions (ESI)"), to leave the room to the name; figure captions (polLabel) write "ESI+", or "positive" when the file names no source. Beside every file whose polarity is known, also when all the files share it (owner, 11 Dec: the polarity must be seen at a glance); list is kept for old callers
const polLabel = (/** @type {Bag | null | undefined} */ f) => (!f || f.polarity === "unknown" || !POLS[f.polarity] ? "" : f.source ? f.source + POLS[f.polarity][0] : I18N.t(`method.pol.${f.polarity}`));
const polSign = /** @type {(f: Bag | null | undefined, list?: FileAperto[] | null) => string} */ ((f, list) => { const q = POLS[f && f.polarity]; if (!q || q === POLS.unknown) return ""; const tip = I18N.t(q[1]) + (f?.source ? ` (${f.source})` : ""); return `<span class="pol" title="${tip}" aria-label="${tip}">${q[0]}</span>`; });
// the polarity written once in the heading of a group when all its files share it: " · ESI+"
const polMixed = () => new Set(shown().map((/** @type {FileAperto} */ f) => f.polarity).filter((/** @type {unknown} */ x) => x && x !== "unknown")).size > 1;
// the legend shows the sign only when positive and negative files are drawn together
const legPol = (/** @type {FileAperto | null | undefined} */ f) => polMixed() && f ? " " + polSign(f, shown()) : "";
/** @param {FileAperto[]} [fs] */ const defAdduct = fs => { const l = fs || (shown().length ? shown() : E.files.filter((/** @type {FileAperto} */ f) => f.vis)); return l.some((/** @type {FileAperto} */ f) => f.polarity === "negative") && !l.some((/** @type {FileAperto} */ f) => f.polarity === "positive") ? "[M-H]-" : "[M+H]+"; };
/** The ion typed in a field: an m/z as it is, a formula with the default adduct of `fs` ([M-H]- when they are all negative). @param {unknown} text @param {FileAperto[]} fs */
const typedIon = async (text, fs) => {
  const s = String(text || "").trim().replace(",", ".");
  if (/^\d+(\.\d+)?$/.test(s)) return { mz: parseFloat(s), formula: null };
  const j = await getFormula(s, defAdduct(fs));
  return { mz: window.HR && typeof BANCO !== "undefined" && BANCO.on() ? j.mz5 : j.mz, formula: j.formula };
};
const getMrm = (/** @type {string | number} */ k) => memo(`m${k}`, () => J(`api/mrm?k=${k}`).then(j => SIMUI.numbered(j.files[0].transitions)));

// a method (.dam) of another experiment type than the open files (MRM against Full Scan...): a visible notice above the panels, not a toast
/** @param {{ method: string, note: string, typeOnly: boolean } | null} [diff] what the check of a method just loaded found against the sample (eventi.js `methodMismatch`) */
async function methodWarn(diff = null) {
  const el = Q("#methwarn"); if (!el) return;
  try {
    const j = await J("api/method_warnings");
    const show = diff && !(diff.typeOnly && j.warnings.some((/** @type {Bag} */ w) => w.method === diff.method)) ? " " + diff.note : "";       // a type difference is what the notice above already says about the same method
    if (!j.warnings.length && !show) { el.hidden = true; el.innerHTML = ""; return; }
    el.innerHTML = (j.warnings.length ? I18N.t("methwarn.title") + " " : "") + j.warnings.map((/** @type {Bag} */ w) => I18N.t("methwarn.item", { method: EH(w.method), expects: EH(w.expects), files: EH(w.files.length === 2 ? I18N.t("methwarn.and", { a: w.files[0], b: w.files[1] }) : w.files.join(", ")) })).join(" ") + show + ` <button type="button" id="methwarn-x" title="${I18N.t("methwarn.hide")}" aria-label="${I18N.t("methwarn.hide")}">&times;</button>`;
    el.hidden = false; Q("#methwarn-x").onclick = () => { el.hidden = true; };
  } catch (_) { /* no session or no method: nothing to say */ }
}
async function bootSession() { await bootSession0(); methodWarn(); window.TOUR && TOUR.offri(); }
let AWAY = /** @type {typeof import("./session-away.js") | null} */ (null);      // the part of the saved work whose files are not here
const awayFiles = (/** @type {Bag} */ u) => (u.files || []).filter((/** @type {Bag} */ sf) => !sf.gone && !E.files.some((/** @type {FileAperto} */ f) => f.file === sf.file));
const PEND = new WeakMap();      // object -> { key: { k: placeholder index, name: file name } }
/** A file index follows its file name; a file not back yet (list reopened file by file) keeps its name in PEND and is found at a later step.
 *  @param {any} o @param {string} key @param {any} none value while the file is missing @param {string[]} oldNames @param {{file: string}[]} files */
function remapFileIndex(o, key, none, oldNames, files) {
  const v = o[key], pend = (PEND.get(o) || {})[key];
  // the placeholder written at an earlier step (even "") is still in place: the file may be back now
  const pending = !!pend && String(pend.k) === String(v);
  if (!pending && (v == null || v === "" || isNaN(+v))) return;
  const name = pending ? pend.name : oldNames[+v], i = files.findIndex(f => f.file === name);
  const out = i >= 0 ? (typeof v === "string" ? String(i) : i) : none;
  if (i >= 0) { if (pend) delete PEND.get(o)[key]; } else if (name != null) PEND.set(o, { ...(PEND.get(o) || {}), [key]: { k: out, name } });
  o[key] = out;
}
// the saved MRM integrations and hidden traces find their transition by its masses, when the file numbers them in another way (mrm-rebind.js)
const mrmCheck = () => { if (E.panels.some((/** @type {Pannello} */ p) => p.ints?.some((/** @type {Bag} */ i) => /^m\|/.test(i.key || "") && !i.batch) || Object.entries(p.hid || {}).some(([k, v]) => /^m\|/.test(k) && typeof v === "string"))) import("./mrm-rebind.js").then(m => m.run(getMrm, trKey)).catch(e => console.error(e)); };
async function bootSession0() {
  const j = await J("api/session"); if (!window.INF && j.session) await TIPOF.infusione(j.session);      // an infusion file brings its tools before any cell reads INF
  S.sess = j.session;
  if (typeof AVVIO !== "undefined" && AVVIO.segnaSessione) AVVIO.segnaSessione(!!j.session);
  if (!j.session) { E.files = E.files.filter((/** @type {FileAperto} */ f) => f._pre); E.ugBy = E.ugOrder = E.ugNone = undefined; E.key = ""; E.pending = []; E._seq = false; E._mem = null; if (j.ended) await nbEnsure();
    if (NB.ui?.files?.some((/** @type {Bag} */ f) => f.gone)) { NB.ui = { ...NB.ui, files: NB.ui.files.filter((/** @type {Bag} */ f) => !f.gone) }; nbSave(); }      // freed: a file of the same name that is added now is another one (lr-sessione.js endRemovals)
    return; }
  const key = JSON.stringify(j.session.map((/** @type {Bag} */ s) => s.file));
  if (key === E.key) return; if (E.files[0]?._pre) E.files = [];      // the entries of the file being indexed (tic-provvisorio.js) give way to the session's
  if (nbEverLoaded && E.files.length && !E.panels.length) { uiSave(true); await nbFlight; }      // with no panel the page is built again from the stored notebook (nbLoad below): the last changes go there first
  const oldNames = E.files.map((/** @type {FileAperto} */ f) => f.file), mem = E._mem || {};
  // a list reopened file by file: the files not back yet keep their state (visibility, label, role) until they return
  E.files.forEach((/** @type {FileAperto} */ f) => { mem[f.file] = f; });
  const oldVis = mem;
  E.key = key;
  const grown = oldNames.length && oldNames.length < j.session.length && oldNames.every((/** @type {string} */ n, /** @type {number} */ i) => j.session[i].file === n); if (!grown) FILEMEM.forget();  // answers are keyed by k: files only appended at the end keep every old k (else N files → N² requests)
  // seq: a list opened file by file, this is not its first step
  const seq = !!E._seq, waiting = !!(E.pending && E.pending.some((/** @type {Pendiente} */ x) => x.state === "wait"));
  E._seq = waiting; E._mem = waiting ? mem : null;
  // while a list is opened file by file the new ones follow the rules of the first load
  const isFirstLoad = !oldNames.length || seq || waiting, first = firstOpenK(j.session);
  E.files = j.session.map((/** @type {Bag} */ s, /** @type {number} */ k) => {
    // a file new to the session starts hidden, LR and HR alike (first load and additions): until a click the work area shows the sample table; a restore gives the saved visibility back (restoreUi)
    const vis = oldVis[s.file] ? oldVis[s.file].vis && !(isFirstLoad && isBlankFile(s) && fileBase(s.file) !== fileBase(j.session[first].file)) : false;
    const t = TIPOF.apply(s, s.file), o = oldVis[s.file], e = { ...t, ...SAMPLES.keep(o), k, vis, label: noExt(noFullScan(o ? o.label : s.label, s.dda)), lv: t.kind === "ms2" ? t.msn_level || 2 : 1 };
    return o && o.gone ? Object.assign(o, e, { vis: false }) : grown && o ? FILEMEM.same(o, e) : e;      // a removed file stays removed, the same object as in its «Removed · Undo» entry (lista-file.js fileRemoval)
  }); uniqueLabels(E.files);
  paintFiles(); if (window.SIMUI) SIMUI.mark(E.files);
  if (window.HR) HR.notice(E.files);
  if (E.panels.length && oldNames.length) {                // later load: the panels stay
    AWAY?.rename(); FILEIDX.follow(oldNames, E.files, true); AWAY?.back(); mrmCheck();
    STATO.file(Math.min(E.cur, E.files.length - 1), "reload");
    if (isFirstLoad && E.files[E.cur] && isBlankFile(E.files[E.cur]) && !isBlankFile(E.files[first])) activeFile(first);
    renderFileList();
    // @ts-ignore toolbar() below is also window.toolbar (a BarProp) for lib.dom
    toolbar(); E.panels.forEach(ctl); redrawAll();
    const added = E.files.filter((/** @type {FileAperto} */ f) => !oldNames.includes(f.file)); if (added.length && window.setTab && !seq && !(typeof OPENNOW !== "undefined" && OPENNOW.batchShown()) && added[0].kind !== E.tab) setTab(added[0].kind); else if (added.length) { ensureLayout(); }
    if (added.length && window.INF && INF.autoOpen) INF.autoOpen(added);
    return;
  }
  if (first > 0 && isFirstLoad) STATO.file(first, "first"); renderFileList();
  const pre = /** @type {any[]} */ ((/** @type {any} */ (window).TICPROV?.panels()) || []); STATO.pannelli(pre, "clear"); [...Q("#dpanels").children].forEach(c => { if (!pre.some(p => c === p.el)) c.remove(); }); syncWorkEmpty();      // the provisional TIC's panel (and an XIC asked meanwhile) stays: the first layout of its file takes it over (tic-provvisorio.js)
  await nbLoad(); SAVEDNAMES.load(E.files);
  SAMPLES.restore(NB.session);
  const files = E.files; AWAY?.clear(); HIDDEN.load(NB.ui?.hidden);
  if (NB.ui && (NB.ui.away || awayFiles(NB.ui).length)) {      // some files of the saved work are not here: their part waits aside (session-away.js)
    readingBatch.add(files);
    try { const m = await import("./session-away.js"); if (E.files !== files) return; AWAY = m; m.part(); }
    catch (e) { console.error(e); } finally { readingBatch.delete(files); }
  }
  const u = NB.ui;
  const batch = u?.panels?.flatMap((/** @type {Bag} */ sp) => Array.isArray(sp.ints) ? sp.ints.filter(batchTarget) : []);
  let resolved = new Map();
  if (batch?.length) {
    readingBatch.add(files);
    try {
      const { restoreBatchRecords } = await import("./integra-batch-restore.js");
      if (E.files !== files || NB.ui !== u) return;
      resolved = await restoreBatchRecords(batch, files, k => {
        if (E.files !== files || NB.ui !== u) throw new Error("Stale session");
        return getMrm(k);
      });
    } catch { /* Keep batch targets offline if the module is unavailable. */ }
    finally { readingBatch.delete(files); }
    if (E.files !== files || NB.ui !== u) return;
  }
  if (!restoreUi(resolved)) STATO.scheda(pickTab(E.tab), "reload"); else { /** @type {any} */ (window).TICPROV?.drop(); mrmCheck(); }      // a saved layout of these files wins over the provisional TIC
  ensureLayout();
  // @ts-ignore toolbar() is also window.toolbar (a BarProp) for lib.dom
  toolbar(); uiSave();
  if (window.INF && INF.autoOpen) INF.autoOpen(E.files);
}
// the spectrum starts at the retention time with the highest intensity (of all the visible full-scan/MS2 files)
async function apexSpectrum(/** @type {Bag} */ c, /** @type {Pannello} */ sp, k = /** @type {number | undefined} */ (undefined)) {
  try {
    let all = await rawSeries(c), best = null;
    if (CHROM1.late()) { await CHROM1.late(); all = await rawSeries(c); }      // a provisional TIC can have its apex in the lock mass, which is not the sample's
    all = all.filter((/** @type {Bag} */ s) => E.files[s.k] && ESP.scans(E.files[s.k]) && (k == null || s.k === k));
    for (const s of all) for (let i = 0; i < s.y.length; i++) if (!best || s.y[i] > best.v) best = { v: s.y[i], rt: s.x[i], k: s.k };
    if (!best) return;
    const f = E.files[best.k], n = await nearScan(best.k, best.rt); if (E.files[best.k] !== f || !E.panels.includes(sp)) return;
    const rt = n ? n.rt : best.rt, half = n ? NEAR : scanStep(best.k) / 2;      // one exact scan, as a click on the apex and the panels drawn before the index do: every export says this range
    c.cur = rt; Object.assign(sp, { k: best.k, level: f.lv, r0: rt - half, r1: rt + half, zoom: null });
    ctl(sp); draw(c); draw(sp); uiSave();
  } catch (_) { /* the spectrum simply waits for a click */ }
}
// width available for the panels (the panel area may still be hidden while the files are being opened)
function hostWidth() {
  const w = Q("#dpanels").clientWidth;
  return w > 100 ? w : Math.max(600, innerWidth - 28 - (window.BARRA ? BARRA.dockedWidth : 0));
}
// full-width panels follow the page: when the window or the file list changes size
function fitWidth() {
  const w = Q("#dpanels").clientWidth; if (w < 100) return;
  const st = stackOrder();
  E.panels.forEach((/** @type {Pannello} */ p) => { p._hw = w; if (p.full && !dockedP(p) && !hasDocked(p) && !LAYOUT.inRiga(p, st) && Math.abs(p.w - w) > 1) { p.x = 0; p.w = w; apply(p); } });      // _hw: the host width of the last fit; a size notice (pannelli.js onSize) that sees the host moved since is a panel a frame behind, not a hand on the resize corner
  // panels side by side follow the width too (and stack when it is too narrow)
  const rows = st.some((/** @type {Bag} */ q) => LAYOUT.inRiga(q, st));
  // Full Scan and MS2 of a DDA file side by side only when the page is wide enough
  if (rows || window.DDA && E.panels.some((/** @type {Bag} */ q) => q.dock != null)) { relayout(); if (window.DDA) DDA.sync(); }
}
/** Opens a panel from its notebook record (restoreUi, and the Undo of a closed panel); the links to other panels are set by the caller. A file that is not here: the panel goes to
 *  the first one, a background or reference is empty until it is back. @param {any} sp @param {string[]} [names] the files at the places of the record @param {Set<string>} [gone] (FILEIDX.load) */
function reopenPanel(sp, names = sp.names || [], gone = undefined) {
  const kof = (/** @type {string} */ n, /** @type {any} */ none = 0) => { const i = E.files.findIndex((/** @type {FileAperto} */ f) => f.file === n); return i < 0 ? none : i; };
  const own = FILEIDX.load(sp, names, gone), p = addPanel(sp.type, {
    ...sp, names: undefined, hid: own.hid, intf: own.intf, intExclusions: savedExclusions(sp.intExclusions), ks: sp.ks ? sp.ks.map((/** @type {string} */ n) => kof(n, -1)).filter((/** @type {number} */ k) => k >= 0) : undefined, tab: sp.tab || (sp.type === "mrm" ? "mrm" : E.files[kof(sp.k)]?.kind === "ms2" ? "ms2" : "full"), k: sp.k ? kof(sp.k) : undefined, ref: sp.ref ? kof(sp.ref, "") : "", bk: sp.bk ? kof(sp.bk, "") : "", ticbg: sp.ticbg ? { ...sp.ticbg, blank: String(sp.ticbg.blank ? kof(sp.ticbg.blank, "") : "") } : undefined, bg: sp.bg === "w" || sp.bg === "x" ? sp.bg : sp.bg ? kof(sp.bg, "") : "", traces: (sp.traces || []).map((/** @type {any} */ t) => savedWindow({ id: E.seq++, ...t })), link: null, ints: own.ints, anns: sp.anns || []
  }); p.cur = sp.cur ?? null;   // addPanel starts every panel without its time cursor
  for (const key of ["ref", "bk", "bg"]) if (sp[key] && p[key] === "") PEND.set(p, { ...(PEND.get(p) || {}), [key]: { k: "", name: sp[key] } });
  if (sp.ticbg?.blank && p.ticbg.blank === "") PEND.set(p.ticbg, { blank: { k: "", name: sp.ticbg.blank } });
  if (own.away.length) p.away = own.away;
  return p;
}
function restoreUi(resolved = new Map()) {
  const u = NB.ui; if (u) { E.ugBy = u.ugBy; E.ugOrder = u.ugOrder; E.ugNone = u.ugNone; FOLDERS.load(u.folders); if (u.rowOrder) { ST.order = u.rowOrder; sortFiles(); renderFiles(); } }
  if (u && u.contEx && window.LISTE) LISTE.exclImport(u.contEx);
  if (u && u.msn && window.INF) INF.restore(u.msn);
  if (!u || !u.files) return false;
  const names = new Set(E.files.map((/** @type {FileAperto} */ f) => f.file));
  const saved = u.files.filter((/** @type {Bag} */ sf) => !sf.gone || names.has(sf.file));  // a removed file's entry only records the removal: it must not make the restore fail
  if (!saved.every((/** @type {FileAperto} */ f) => names.has(f.file))) return false;
  INTOPT.ir = u.ionRatio === true; for (const k of ["sn", "par", "q", "au"]) INTOPT[k] = !!u.intCols?.includes?.(k);
  if (typeof u.ionRatio !== "boolean" && u.panels?.some((/** @type {Bag} */ p) => p.type === "mrm" && p.ints?.length)) window.toast(I18N.t("canali.manint.ir.notSaved"));
  if (u.ref) { const r = u.ref, i = r.k === "auto" ? -1 : E.files.findIndex((/** @type {FileAperto} */ f) => f.file === r.k); S.ref = { ...S.ref, ...r, k: i < 0 ? "auto" : i, on: { ...(r.on || {}) } }; }      // also when no panel opens yet: session-away.js keeps the reference only while its file is missing
  if (!u.panels || !u.panels.length) { AWAY?.bind([]); saved.forEach((/** @type {Bag} */ sf) => { const f = E.files.find((/** @type {FileAperto} */ x) => x.file === sf.file); if (!f || sf.gone) return; f.label = sf.label || f.label; if (sf.ugrp) f.ugrp = sf.ugrp; if (sf.place >= 0) f.place = sf.place; if (/^#[0-9a-f]{6}$/i.test(sf.color || "")) { f.color = sf.color; f.colorSet = true; } }); if (saved.some((/** @type {Bag} */ sf) => sf.ugrp)) loadScript("groups.js").then(() => GROUPS.rowsFrom(saved)); paintFiles(); return false; }  // an empty work area keeps the user groups of the restored E.ugBy
  saved.forEach((/** @type {Bag} */ sf) => { const f = E.files.find((/** @type {FileAperto} */ x) => x.file === sf.file); f.label = sf.label || f.label; if (sf.ugrp) f.ugrp = sf.ugrp; if (sf.place >= 0) f.place = sf.place; f.vis = sf.vis !== false; if (typeof sf.color === "string" && /^#[0-9a-f]{6}$/i.test(sf.color)) { f.color = sf.color; f.colorSet = true; } if (sf.gone) { f.gone = true; f.vis = false; } }); paintFiles();
  if (saved.some((/** @type {Bag} */ sf) => sf.ugrp)) loadScript("groups.js").then(() => GROUPS.rowsFrom(saved));
  const order = u.files.map((/** @type {Bag} */ f) => f.file), gone = new Set(u.files.filter((/** @type {Bag} */ f) => f.gone).map((/** @type {Bag} */ f) => f.file));      // the places of the saved records are the ones of this list
  STATO.file(Math.max(0, E.files.findIndex((/** @type {FileAperto} */ f) => f.file === order[u.cur || 0])), "notebook"); migrateBrowse(u); STATO.scheda(pickTab(u.tab), "notebook");
  const made = u.panels.map((/** @type {Bag} */ sp) => {
    if (!sp.ints?.some(batchTarget)) return reopenPanel(NBP.restoreSpectrum(sp), sp.names || order, gone);
    const offline = /** @type {Bag[]} */ ([]), ints = /** @type {Bag[]} */ ([]);
    for (const it of sp.ints) {
      if (!batchTarget(it)) { ints.push(it); continue; }
      const next = resolved.get(it), file = next && E.files[next.k];
      if (!file || file.gone || file.excluded) offline.push(it);
      else ints.push(next);
    }
    const panel = reopenPanel(NBP.restoreSpectrum({ ...sp, ints }), sp.names || order, gone);
    if (offline.length) offlineBatch.set(panel, offline);
    return panel;
  });
  u.panels.forEach((/** @type {Bag} */ sp, /** @type {number} */ i) => { if (sp.link >= 0 && made[sp.link]) made[i].link = made[sp.link].id; if (sp.src >= 0 && made[sp.src]) made[i].src = made[sp.src].id; });
  // DDA trio: Full Scan / MS2 side by side (dda.js)
  u.panels.forEach((/** @type {Bag} */ sp, /** @type {number} */ i) => { for (const k of ["dda", "dock", "duo"]) if (sp[k] != null) made[i][k] = sp[k] >= 0 && made[sp[k]] ? made[sp[k]].id : null; });
  AWAY?.bind(made);
  if (window.DDA) DDA.restored(made);
  // one live spectrum per chromatogram, even in an old notebook
  made.forEach((/** @type {Pannello} */ q) => { if (q.type === "spec" && q.link) ctl(q); });
  if (E.files[E.cur]?.kind !== E.tab) STATO.file((tabFiles()[0] || { k: 0 }).k, "notebook");
  // a session saved with one type at a time: the blocks go one under the other
  if (typeof stackBlocks === "function") stackBlocks();
  renderFileList(); return true;
}

// a file of another experiment type: that type becomes the current one (toolbar, precursor list) and the page goes to its block, or stays for the caller to show a panel of it
function goToFileTab(/** @type {FileAperto} */ f, stay = false) {
  setTab(f.kind); STATO.file(f.k, "file"); renderFileList(); renderNav(); redrawAll(); uiSave(); if (!stay) scrollToBlock(f.kind);
}
const flCompact = () => !!(/** @type {any} */ (window).matchMedia && matchMedia("(pointer:coarse), (max-width:1100px)").matches);
function flGrpGet() { return lsObj(NOMI.KEY("flgrp")); }
function flGrpSet(/** @type {Bag} */ m) { try { localStorage.setItem(NOMI.KEY("flgrp"), JSON.stringify(m)); } catch (_) { /* no storage */ } }
// the rows of the list: a click selects the file (the active one), a double click on the name shows only that file (rename: right click), on the colour square it opens the colour picker (called by renderFileList)
function bindFileRows() {
  bindListaFile();
  // the WHOLE row selects the file (colour square, time, empty space); only the check box shows / hides. The list is not rebuilt on a click (only the classes change), so a double click on the name still reaches it.
  Q("#flst").querySelectorAll(".fl:not(.pr)").forEach((/** @type {ElementoDati} */ row) => {
    const nm = row.querySelector(".nm"); if (!nm) return;
    const scan = /** @type {HTMLButtonElement | null} */ (row.querySelector("button.mk"));
    if (scan) {
      scan.onpointerdown = e => e.stopPropagation();   // the row starts a drag on long press
      scan.onclick = e => {
        e.stopPropagation();
        const full = /** @type {HTMLElement} */ (row.querySelector(".mk-full"));
        full.hidden = !full.hidden;
        scan.setAttribute("aria-expanded", String(!full.hidden));
      };
    }
    row.onclick = (/** @type {PointerEvent} */ e) => {
      if (/** @type {HTMLElement} */ (e.target).closest("input") || /** @type {HTMLElement} */ (e.target).closest(".pr-tog")) return;
      const f0 = E.files[+nm.dataset.k];
      // the first click (nothing shown yet, the work area holds the sample table): only this file, with the starting layout of its type
      if (f0 && !E.files.some((/** @type {FileAperto} */ f) => f.vis && !f.gone)) { soloFile(f0); return; }
      if (f0 && ESP.scans(f0)) { followSpectra(f0); ms2Follow(f0); }
      // from the block of a detector trace to that of a mass spectrometer, or back: also in high resolution, where the other experiments share their panels
      const mine = (/** @type {string} */ t) => (t === "trace") === ESP.traces(f0), other = !!f0 && !mine(E.tab);
      // high resolution: a click on a file of the list that is not open opens it (it joins the open ones)
      if (window.BANCO && BANCO.on() && f0 && !f0.vis && f0.kind !== "mrm") {
        sibsOf(f0).forEach((/** @type {FileAperto} */ f) => { f.vis = true; }); STATO.file(f0.k, "file"); if (other) { setTab(f0.kind, false, "file"); scrollToBlock(f0.kind); } else if (ESP.traces(f0) || !E.panels.some((/** @type {Pannello} */ q) => mine(q.tab))) { ensureLayout(); if (E.panels.length > 1) scrollToBlock(f0.kind); } renderFileList(); renderNav(); redrawAll(); uiSave(); return;
      }
      // a hidden file (or an empty work area): the file opens with the starting layout of its type (MRM: its chromatograms; Full Scan: TIC + spectrum...); panels left without a visible file are closed, none stays empty
      if (lrTog() && f0 && (!E.panels.length || !f0.vis)) {
        const far = E.panels.length && f0.kind !== E.tab;
        sibsOf(f0).forEach((/** @type {FileAperto} */ f) => { f.vis = true; }); STATO.file(f0.k, "file"); setTab(f0.kind); ensureLayout(); cleanupOrphanPanels(); renderFileList(); renderNav(); redrawAll(); uiSave();
        if (far) scrollToBlock(f0.kind); return;
      }
      if (f0 && (other || lrTog() && f0.kind !== E.tab)) return goToFileTab(f0);
      STATO.file(+nm.dataset.k, "file"); Q("#flst").querySelectorAll(".fl").forEach((/** @type {ElementoDati} */ r) => { r.classList.toggle("cur", r === row); if (r === row) r.setAttribute("aria-current", "true"); else r.removeAttribute("aria-current"); }); renderNav(); if (E.browse) redrawAll();
    };
  });
}

// HTML5 drag and drop of one row of the file list
function bindDragDrop(/** @type {ElementoDati} */ el, /** @type {number} */ k) {
  el.ondragstart = (/** @type {DragEvent} */ e) => {
    /** @type {DataTransfer} */ (e.dataTransfer).setData("text/plain", String(k));
    /** @type {DataTransfer} */ (e.dataTransfer).effectAllowed = "move";
    el.classList.add("fl-dragging"); loadScript("groups-dnd.js").then(() => { if (el.classList.contains("fl-dragging")) GDND.start(k); });      // already dropped while the script was loading: no drag to hold the list for
  };
  el.ondragover = (/** @type {DragEvent} */ e) => {
    e.preventDefault();
    /** @type {DataTransfer} */ (e.dataTransfer).dropEffect = "move";
    const rect = el.getBoundingClientRect();
    if (e.clientY < rect.top + rect.height / 2) {
      el.classList.add("drop-before");
      el.classList.remove("drop-after");
    } else {
      el.classList.add("drop-after");
      el.classList.remove("drop-before");
    }
  };
  el.ondragleave = () => {
    el.classList.remove("drop-before", "drop-after");
  };
  el.ondrop = (/** @type {DragEvent} */ e) => {
    e.preventDefault();
    const fromK = +/** @type {DataTransfer} */ (e.dataTransfer).getData("text/plain");
    const isBefore = el.classList.contains("drop-before");
    el.classList.remove("drop-before", "drop-after");
    if (!isNaN(fromK) && fromK !== k) {
      reorderFiles(fromK, k, isBefore);
    }
  };
  el.ondragend = () => {
    document.querySelectorAll("#flst .fl").forEach(f => f.classList.remove("fl-dragging", "drop-before", "drop-after"));
  };
}

// short tag of a standard / blank file (3 letters, the full word in the tooltip)
const typeTag = (/** @type {boolean} */ blank) => `<abbr class="ftag" title="${blank ? I18N.t("files.type.blk.title") : I18N.t("files.type.std.title")}">${blank ? I18N.t("files.type.blk") : I18N.t("files.type.std")}</abbr>`;
// While files are still being read or opened, renders are throttled to one per interval (files arrive one every ~150 ms, so one frame merges nothing); the trailing render always runs. Outside loading the call is synchronous; renderFileList.now() always renders at once.
const FLQ = { tm: 0, force: false, had: false }; renderFileList.now = () => { if (FLQ.tm) { clearTimeout(FLQ.tm); FLQ.tm = 0; } FLQ.force = true; try { renderFileList(); } finally { FLQ.force = false; } };
// a long file name is cut in the MIDDLE, never at the end: the start and the last characters (replicate, time point, polarity...) stay readable; the full name is the tooltip of the row. Two spans: the first shrinks with an ellipsis, the tail never does, so the cut follows the width of the list with no measuring. The text of .nm stays the whole name
const nmMid = (/** @type {string | undefined} */ v) => { const s = String(v || ""); if (s.length <= 16) return `<span class="nm-a">${EH(s)}</span>`; let t = 9; for (let j = 7; j <= 12; j++) if (/[_\-. ]/.test(s[s.length - j - 1])) { t = j + 1; break; }
  return `<span class="nm-a">${EH(s.slice(0, s.length - t))}</span><span class="nm-b">${EH(s.slice(s.length - t))}</span>`;
};
function renderFileList() {
  const hasNow = E.files.some((/** @type {FileAperto} */ f) => !f.gone && !f._pre);
  if (!FLQ.force && (FLQ.had || !hasNow) && !(/** @type {any} */ (window)).__flSync && ((E.pending && E.pending.length) || (typeof OPENNOW !== "undefined" && OPENNOW.busy() > 0))) { if (!FLQ.tm) FLQ.tm = window.setTimeout(renderFileList.now, Math.min(400, 100 + 3 * E.files.length)); return; }
  if (FRAME.held(Q("#flst"), renderFileList.now) || (window.GDND && GDND.busy() && (GDND.defer(), true))) return; if (window.GROUPS) GROUPS.adopt(); FLQ.had = hasNow;
  // files grouped by experiment type (Full scan, MS2, MRM...): the type is written once per group, not per file. ALL the files are listed, all of them live
  const groups = /** @type {{ g: string, fs: FileAperto[] }[]} */ ([]);
  // both worlds list the files of every experiment, all of them live
  const side = window.BANCO && BANCO.on() ? E.files.filter((/** @type {FileAperto} */ f) => !f.gone && !f._pre && f.kind !== "mrm") : E.files.filter((/** @type {FileAperto} */ f) => !f.gone && !f._pre);
  const byG = /** @type {Map<string, { g: string, fs: FileAperto[] }>} */ (new Map()); side.forEach((/** @type {FileAperto} */ f) => { const g = grpOf(f); let G = byG.get(g); if (!G) { G = { g, fs: [] }; byG.set(g, G); groups.push(G); } G.fs.push(f); });
  groups.forEach(G => { G.fs = rowsOf(G.fs); });
  if (E.ugBy && E.ugBy.by !== "custom" && E.ugBy.by !== "flat") loadScript("groups.js").then(() => GROUPS.follow());
  if (window.GROUPS) GROUPS.order(groups); ugArrange(groups);
  if (window.BANCO && BANCO.on() && E.tab === "mrm") groups.sort((a, b) => ["standard", "sample", "blank"].indexOf(a.g) - ["standard", "sample", "blank"].indexOf(b.g));
  const sub = (/** @type {FileAperto} */ f) => {
    if (f.role === "qc") return `<abbr class="ftag" title="${I18N.t("files.type.qc.title")}">${I18N.t("load.role.qc")}</abbr>`;
    if (f.type === "blank") return typeTag(true);
    if (f.type !== "standard") return "";
    return typeTag(false) + (f.conc != null && ESP.voce(f.kind)?.spettri === false ? " " + EH(f.conc + " " + (f.cunit || "")) : "");
  };
  const mkMixed = new Set(); groups.forEach(G => { if (!G.g.startsWith("u:") && new Set(G.fs.map(f => mkOf(f).join())).size > 1) G.fs.forEach(f => mkMixed.add(f.k)); });   // a group whose files the instrument names differently (Q1 MS and EMS): each row says its own name
  const fileInfo = (/** @type {FileAperto} */ f, /** @type {boolean} */ hasPr, /** @type {boolean} */ prOpen, /** @type {string} */ sign) => {
    const role = sub(f), scan = mkMixed.has(f.k) ? EH(mkOf(f).join(", ")) : "";
    const trigger = scan ? `<button type="button" class="mk" aria-expanded="false" aria-controls="mk-${f.k}" data-tip="${scan}" style="min-width:24px;min-height:24px;max-inline-size:9ch;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;padding:0 2px;outline-offset:-2px">${scan}</button>` : "";
    const detail = scan ? `<small hidden class="mk-full" id="mk-${f.k}" style="order:1;flex:0 0 100%;min-width:0;white-space:normal;overflow-wrap:anywhere">${scan}</small>` : "";
    return `<div class="fi"><b class="nm" data-k="${f.k}" style="flex-basis:0">${nmMid(noPart(f.label))}</b><span class="fmeta">${role ? `<small>${role}</small>` : ""}${trigger}${partialChip(f)}${f._provisional ? `<span class="sm muted provvisorio" title="${I18N.t("load.ph.index")}"> ⏳</span>` : ""}${hasPr ? `<span class="pr-tog${prOpen ? " on" : ""}" role="button" tabindex="0" aria-expanded="${prOpen}" aria-label="${I18N.t("files.showHidePrec")}" data-prk="${f.k}" title="${I18N.t("files.showHidePrec")}"></span>` : ""}${sign}</span></div>${detail}`;
  };
  const row = fileRowRenderer(fileInfo);
  const pre = window.DDA && DDA.listMode() ? DDA.listBlock() : "";
  E._grpOpen = E._grpOpen || {};
  // by default only the first group is expanded; a group the student opened or closed (E._grpOpen) keeps that choice
  const firstKey = groups.length ? (groups[0].g.startsWith("u:") ? groups[0].g : lrTog() ? groups[0].g.slice(2) : E.tab) : "", firstOpen = groups.length > 1 && (lrTog() || groups.some(G => G.g.startsWith("u:")));
  const isExpOpen = (/** @type {string} */ t) => E._grpOpen[t] !== undefined ? E._grpOpen[t] : (ESP.voce(t) || {}).chiuso ? false : (firstOpen ? t === firstKey : (t === E.tab || lrTog() || t.startsWith("u:")));
  // the open/closed state of a group: one per experiment type in the low-resolution list (its files are of one type), one for the whole list in the bench
  const gkOf = (/** @type {{ g: string, fs: FileAperto[] }} */ G) => G.g.startsWith("u:") ? G.g : lrTog() ? G.g.slice(2) : E.tab;   // open/closed key of a group: its mode in the low-resolution list, the tab in the bench
  // compact list (iPad, narrow window), high resolution: lower rows and groups that fold, remembered in qqq.flgrp
  const compact = !!(window.BANCO && BANCO.on() && flCompact());
  const grpClosed = (/** @type {string} */ g) => compact && flGrpGet()[g] === 1;
  const gh = (/** @type {{ g: string, fs: FileAperto[] }} */ G, /** @type {string} */ label) => {
    if (G.g.startsWith("u:")) return ugHead(G, isExpOpen(G.g));
    const gk = gkOf(G), open = isExpOpen(gk), mk = mkNames(G.fs), tt = [/^(m|hr)\./.test(G.g) ? I18N.t(`files.grp.tip.${G.g.replace(/^(m|hr)\./, "")}`) : "", mk.length ? I18N.t("files.grp.tip.maker", { names: mk.join(", ") }) : ""].filter(Boolean).join(" \u00b7 "), tip = tt ? ` title="${EH(tt)}"` : "";
    if (compact && G.g.startsWith("hr.")) return `<div class="fgh" data-gg="${EH(G.g)}" style="cursor:pointer"${tip}><input type="checkbox" class="gall" data-g="${EH(G.g)}" ${G.fs.every((/** @type {FileAperto} */ f) => f.vis) ? "checked" : ""} title="${I18N.t("files.showHideGroup")}" aria-label="${I18N.t("files.showHideGroup")}"><span class="chv${grpClosed(G.g) ? "" : " on"}" role="button" tabindex="0" aria-expanded="${!grpClosed(G.g)}" aria-label="${I18N.t("files.grp.toggle")}"></span><span>${EH(label)}</span>${mkHead(G)}<em>${G.fs.length}</em></div>`;
    return `<div class="fgh" data-gt="${gk}" style="cursor:pointer"${tip}><input type="checkbox" class="gall" data-g="${EH(G.g)}" ${G.fs.every((/** @type {FileAperto} */ f) => f.vis) ? "checked" : ""} title="${I18N.t("files.showHideGroup")}" aria-label="${I18N.t("files.showHideGroup")}"><span class="chv${open ? " on" : ""}" role="button" tabindex="0" aria-expanded="${open}" aria-label="${I18N.t("files.grp.toggle")}"></span><span>${EH(label)}</span>${mkHead(G)}<em>${G.fs.length}</em></div>`;
  };
  // files grouped strictly by experiment type; user groups that are all single files are listed flat (ugFlat, lista-file.js)
  const flatUg = ugFlat(groups), body = groups.map(G => { const flat = flatUg && G.g.startsWith("u:"); return (flat ? "" : gh(G, grpLabel(G.g, G.fs))) + `<div class="grp-files" style="${flat || (isExpOpen(gkOf(G)) && !grpClosed(G.g)) ? "" : "display:none"}">${G.fs.map(row).join("")}</div>`; }).join("");
  // the files still being read or converted: one progress row each, under the open ones (upload-rows.js)
  const back = FRAME.focus(Q("#flst")); Q("#flst").innerHTML = pre + body + UPROWS.html(); back();
  UPROWS.wire(Q("#fl-up")); UPROWS.paint();
  if (window.BARRA) { BARRA.fitNames(); BARRA.syncMode(); }      // a tick can show or hide a tool: MS² search is there for a GC-MS file
  Q("#flst").querySelectorAll("input[data-pr]").forEach((/** @type {CampoDati} */ x) => x.onchange = () => ms2Toggle(x.dataset.pr, x.checked, +(/** @type {string} */ (x.dataset.pk))));
  { const dl = Q("#ddalist"); if (dl) dl.onclick = () => DDA.openList(); }
  Q("#flst").querySelectorAll("[data-pg]").forEach((/** @type {ElementoDati} */ x) => { x.onclick = () => ms2Goto(x.dataset.pg); x.ondblclick = () => ms2Spectrum(x.dataset.pg); });
  Q("#flst").querySelectorAll(".fgh[data-gt]").forEach((/** @type {ElementoDati} */ el) => {
    const flip = () => { const t = el.dataset.gt; E._grpOpen[t] = !isExpOpen(t); renderFileList.now(); };
    el.onclick = (/** @type {PointerEvent} */ e) => { if (!(/** @type {HTMLElement} */ (e.target)).closest("input")) flip(); };
    const cv = el.querySelector(".chv"); if (cv) cv.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); flip(); } };
  });
  Q("#flst").querySelectorAll(".pr-tog").forEach((/** @type {ElementoDati} */ tog) => {
    const flip = () => { const f = E.files[+tog.dataset.prk]; if (f) { f._prOpen = f._prOpen === false; renderFileList.now(); } };
    tog.onclick = (/** @type {MouseEvent} */ e) => { e.stopPropagation(); flip(); };
    tog.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); flip(); } };
  });
  Q("#flst").querySelectorAll(".fgh[data-gg]").forEach((/** @type {ElementoDati} */ el) => {
    const flip = () => { const m = flGrpGet(); m[el.dataset.gg] = m[el.dataset.gg] === 1 ? 0 : 1; flGrpSet(m); renderFileList.now(); };
    el.onclick = (/** @type {PointerEvent} */ e) => { if (!(/** @type {HTMLElement} */ (e.target)).closest("input")) flip(); };
    const cv = el.querySelector(".chv"); if (cv) cv.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopPropagation(); flip(); } };
  });
  Q("#flst").querySelectorAll(".gall").forEach((/** @type {CampoDati} */ x) => groupBox(x) ?? (x.onchange = () => {
    fileTicks(() => side.filter((/** @type {FileAperto} */ f) => x.dataset.g === "__all" || grpOf(f) === x.dataset.g).forEach((/** @type {FileAperto} */ f) => f.vis = x.checked));
    if (!x.checked) cleanupOrphanPanels(); else if (lrTog()) ensureLayout();
    renderFileList.now(); renderNav();
    redrawAll();
    uiSave();
  }));
  Q("#flst").querySelectorAll("input[data-k]").forEach((/** @type {CampoDati} */ x) => x.onchange = () => toggleFileBox(x));
  Q("#flst").querySelectorAll(".fl").forEach((/** @type {ElementoDati} */ el) => { const nm = el.querySelector(".nm"); if (nm) el.oncontextmenu = (/** @type {MouseEvent} */ e) => fileCtx(e, E.files[+nm.dataset.k]); });
  bindFileRows();
  bindFileReorder(); syncGroupBy();
  renderNav();
  syncWorkEmpty();
  document.dispatchEvent(new CustomEvent("filelist"));
}
const vis = () => tabFiles().filter((/** @type {FileAperto} */ f) => f.vis);
// "Solo il selezionato": every graph follows the file chosen in the toolbar, so the controls that choose a file inside a graph are switched off
const follow = (/** @type {string} */ tab) => !!(E.browse && E.files[E.cur] && E.files[E.cur].kind === tab);
const shown = () => E.browse && E.files[E.cur] && E.files[E.cur].kind === E.tab && E.files[E.cur].vis && !E.files[E.cur].gone ? [E.files[E.cur]] : ESP.soloUno(vis());   // an unticked current file is not drawn
// the files a cell draws: those of ITS tab (the same as shown() unless, in the bench, the cell is not of the tab of the active cell)
const shownFor = (/** @type {Bag} */ p) => {
  if (p && p._only != null) return E.files[p._only] && !E.files[p._only].gone ? [E.files[p._only]] : [];      // seriesFor (grafici.js): one file, shown or not
  const l = p && p.tab && p.tab !== E.tab ? ESP.soloUno(tabFiles(p.tab).filter((/** @type {FileAperto} */ f) => f.vis)) : shown();
  // an MS2 precursor chromatogram ticked file by file (the sidebar rows) draws only the files ticked
  return p && p.type === "chrom" && p.ks ? l.filter((/** @type {FileAperto} */ f) => !(f.precursors || []).length || p.ks.includes(f.k)) : l;
};
/** @template {{ kind?: unknown }} T @param {T[]} l */ const scanFiles = l => l.filter(ESP.scans);

// ------------------------------------------------------------------ bar: arrows between files, method, export
let _navCtx = /** @type {CanvasRenderingContext2D | null} */ (null);
function renderNav() {
  const s = Q("#fsel"); if (!s) return;
  // full names; the width follows the longest up to 36 ch (CSS ellipsises)
  const opts = tabFiles().map((/** @type {FileAperto} */ f) => `<option value="${f.k}" ${f.k === E.cur ? "selected" : ""} style="--fc:${EH(f.color || "")}">${EH(/** @type {string} */ (f.label))}</option>`).join("");
  if (/** @type {any} */ (s)._opts !== opts) { /** @type {any} */ (s)._opts = opts; s.innerHTML = opts; } else s.value = String(E.cur);      // the same files: an open menu stays open
  const cur = tabFiles().find((/** @type {FileAperto} */ f) => f.k === E.cur);
  // as wide as the longest name (up to 36 ch) plus the select's own padding and border (dot at the left, arrow at the right); CSS sets the minimum and the maximum
  // (the files still being read and the ones on their way in, OPENNOW.incoming, count too: the bar does not grow as they arrive)
  const coming = /** @type {string[]} */ (typeof OPENNOW === "undefined" ? [] : OPENNOW.incoming());
  const names = [...[...s.options].map(o => o.textContent || ""), ...(E.pending || []).filter((/** @type {Pendiente} */ x) => x.state !== "err").map((/** @type {Pendiente} */ x) => x.label === x.file ? x.file.replace(/\.[^.]+$/, "") : x.label), ...coming.map(n => n.replace(/\.[^.]+$/, ""))], wKey = fontKey() + "\n" + names.join("\n");
  if (/** @type {any} */ (s)._wKey !== wKey) { /** @type {any} */ (s)._wKey = wKey;      // the same names in the same font: the width stays, with no reading of the style
    const g = (_navCtx ||= /** @type {CanvasRenderingContext2D} */ (document.createElement("canvas").getContext("2d"))), cs = getComputedStyle(s); g.font = `${cs.fontSize} ${cs.fontFamily}`;
    s.style.width = Math.ceil(Math.min(maxOf(names.map(n => g.measureText(n).width), 0), g.measureText("0".repeat(36)).width) + parseFloat(cs.paddingLeft) + parseFloat(cs.paddingRight) + parseFloat(cs.borderLeftWidth) + parseFloat(cs.borderRightWidth) + 6) + "px"; }
  s.style.setProperty("--fc", cur?.color || "transparent");
  const few = tabFiles().length + coming.length < 2;      // a file on its way in counts: the picker is there from the first paint and the buttons after it do not jump when the second file lands
  // one file shown (ticked) = the graphs follow it; several = overlaid, the active one drives the spectrum
  syncBrowse();
  // fewer than two files of this type: the picker cannot act, so it is not shown (it returns with the second file); the bar keeps its height (app.css)
  Q("#g-file").hidden = few; if (tabFiles().length > 1) [Q("#fprev"), Q("#fnext"), Q("#fsel")].forEach(b => { b.disabled = false; b.setAttribute("aria-disabled", "false"); });
  if (cur && !s.disabled) s.title = cur.label;                       // the whole name, also when it had to be cut
  // the graphs' own file choosers depend on the mode
  const sig = [E.browse, E.cur, tabFiles().length, E.tab].join("|"); if (/** @type {any} */ (renderNav)._sig !== sig) { /** @type {any} */ (renderNav)._sig = sig; E.panels.forEach((/** @type {Pannello} */ q) => q.el && ctl(q)); }
}
Q("#fprev").onclick = () => goFile(-1); Q("#fnext").onclick = () => goFile(1);
Q("#fsel").onchange = (/** @type {Event & { target: HTMLSelectElement }} */ e) => activeFile(+e.target.value);
// ← → (scan by scan or file by file), Maiusc + ← →, Spazio and Esc: see scroll.js (scrollKeys)
/** do the open files hold scan data (full scan, MS2 or infusion)? the test of the XIC action (data.xic), of the buttons of the work-area bar and of the panel-bar hint */
const hasScanData = () => ["full", "ms2", "infusion"].some(t => tabFiles(t).length > 0); /** @type {any} */ (window).hasScanData = hasScanData;
// the add buttons the open files cannot fill (data-why, toolbar()): a click does nothing
Q("#g-add").addEventListener("click", (/** @type {MouseEvent} */ e) => { if (e.target instanceof Element && e.target.closest("[data-why]")) { e.stopPropagation(); e.preventDefault(); } }, true);
// @ts-ignore toolbar() is also window.toolbar (a BarProp) for lib.dom: the function declaration of a classic script wins at run time
function toolbar() {
  if (window.BANCO) BANCO.bar();       // high-resolution bench: its toolbar (banco.js)
  // the buttons follow the experiment types the files have
  const has = (/** @type {string} */ t) => tabFiles(t).length > 0, empty = !hasScanData() && !has("mrm") && !has("trace");
  // a panel the open files cannot fill: its button stays, grey, the reason as its tooltip (AZIONI.lacks); area-lavoro.js keeps it off, the guard below eats the click
  const adds = [["#np-chrom", "chrom"], ["#np-spec", "scans"], ["#np-map", "full"], ["#np-mrm", "mrm"]].map(([q, n]) => {
    const b = Q(q), w = AZIONI.lacks(n);
    if (b.dataset.tip0 == null) b.dataset.tip0 = b.title;
    b.hidden = false; if (w) b.dataset.why = w; else delete b.dataset.why;
    b.title = w || b.dataset.tip0; b.setAttribute("aria-disabled", String(!!w || b.disabled));
    return b;
  });
  // the usable ones first: on a narrow screen #g-add scrolls, the grey ones go out of sight before them
  Q("#g-add").append(...adds.filter(b => !b.dataset.why), ...adds.filter(b => b.dataset.why));
  if (window.PBAR) PBAR.sync();   // the panel-bar hint offers the XIC with scan data
  if (window.SIMUI) SIMUI.button();
  Q("#g-add").hidden = empty; Q("#g-tools").hidden = empty; Q("#g-file").hidden = empty || tabFiles().length < 2; Q("#dpanels").hidden = empty; Q("#tools .sp").hidden = empty; Q("#np-method").hidden = empty;
}
// ------------------------------------------------------------------ piccole finestre e menu
function ask(/** @type {string} */ title, def = "", opts = /** @type {Bag} */ ({})) {   // opts.suggest: COMBO rows under the field (lazy combobox.js); opts.tip: its tooltip
  return new Promise(res => {
    const d = Q("#askdlg"), i = Q("#askin"), sug = opts.suggest ? COMBO.attach(i, { id: "asksug", cls: "asksug", min: 2, label: I18N.t("ctx.ask.sug.label"), count: (/** @type {number} */ n) => I18N.t("ctx.ask.sug.n", { n }), ...opts.suggest }) : null;
    i.hidden = false; Q("#askno").hidden = false; i.title = opts.tip || "";
    Q("#asktxt").innerHTML = title; i.value = def;
    const done = (/** @type {string | null} */ v) => { if (sug) sug.detach(); d.close(); Q("#askok").onclick = Q("#askno").onclick = i.onkeydown = null; res(v); };
    Q("#askok").onclick = () => done(i.value.trim());
    Q("#askno").onclick = () => done(null);
    i.onkeydown = (/** @type {KeyboardEvent} */ e) => { if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); done(i.value.trim()); } };
    d.oncancel = () => done(null);
    d.showModal(); i.focus(); const dot = opts.stem ? def.lastIndexOf(".") : -1; if (dot > 0) i.setSelectionRange(0, dot); else i.select();
  });
}
function yesno(/** @type {string} */ html) {
  return new Promise(res => {
    const d = Q("#askdlg"); Q("#asktxt").innerHTML = html; Q("#askin").hidden = true; Q("#askno").hidden = false;
    const done = (/** @type {boolean} */ v) => { d.close(); Q("#askin").hidden = false; Q("#askok").onclick = Q("#askno").onclick = null; res(v); };
    Q("#askok").onclick = () => done(true); Q("#askno").onclick = () => done(false); d.oncancel = () => done(false); d.showModal();
  });
}
function info(/** @type {string} */ html) {
  const d = Q("#askdlg");
  Q("#asktxt").innerHTML = html; Q("#askin").hidden = true; Q("#askno").hidden = true;
  const back = () => { d.close(); Q("#askin").hidden = false; Q("#askno").hidden = false; }; Q("#askok").onclick = back; d.oncancel = back; d.showModal();
}
/** @param {string} title @param {string} html @param {() => void} [onopen] */ function big(title, html, onopen) {
  Q("#bigtt").textContent = title; Q("#bigbody").innerHTML = html;
  const d = Q("#bigdlg"); Q("#bigx").onclick = () => d.close(); d.showModal(); if (onopen) onopen();
}
function menu(/** @type {CtxEv} */ ev, /** @type {(Bag | string)[]} */ items) {
  ev.preventDefault(); items = AZIONI.clean(items);
  const m = Q("#ctx");
  m.innerHTML = "";
  m.removeAttribute("aria-label");  // the same popup also opens without a title
  // the label in ONE span: on a finger the row is a flex box, and the italic m/z the page adds (i18n.js) would split the text into flex items that lose the spaces next to it
  const labelOf = (/** @type {string} */ t) => { const s = document.createElement("span"); s.textContent = t; return s; };
  // one entry; `fila` groups two or more entries in a single row (icons only, split in equal columns)
  const mk = (/** @type {Bag} */ it) => {
    const d = document.createElement("div");
    if (it.icon) {
      // decorative icon on the left (currentColor, so it follows the theme and the grey of a disabled entry); a checkable entry keeps its mark on the right
      const ic = document.createElement("span");
      ic.className = "ic";
      ic.setAttribute("aria-hidden", "true");
      ic.innerHTML = it.icon;
      d.appendChild(ic);
      if (!it.soloIcona) d.appendChild(labelOf(it.label));
      if (it.check) { const ck = document.createElement("span"); ck.className = "ck"; ck.setAttribute("aria-hidden", "true"); ck.textContent = "\u2713"; d.appendChild(ck); }
    } else {
      d.appendChild(labelOf((it.check ? "\u2713 " : "") + it.label));
    }
    if (it.key && !it.soloIcona) d.dataset.key = it.key;
    if (it.tip || it.soloIcona) d.title = it.tip || it.label;
    if (it.aria) d.setAttribute("aria-label", it.aria);
    d.setAttribute("role", it.check != null ? "menuitemcheckbox" : "menuitem");
    // The leading chart readout names the menu. Keep its row styling but omit the duplicate command from the accessibility tree.
    if (it === items[0] && it.dim && !it.id) {
      m.setAttribute("aria-label", it.label);
      d.setAttribute("aria-hidden", "true");
    }
    if (it.check != null) d.setAttribute("aria-checked", String(!!it.check));
    // an action of the registry actions/1: the same id in every menu that offers it
    if (it.id) d.dataset.azione = it.id; if (it.sub && !it.dim && window.MENUSUB) { MENUSUB.wire(d, it, m); return d; }   // an entry with a submenu (menu-sotto.js)
    // an action not available now: grey, still reachable from the keyboard
    if (it.dim) { d.className = "dim"; if (it.id) { d.tabIndex = -1; d.setAttribute("aria-disabled", "true"); } }
    else { d.tabIndex = -1; d.onclick = () => { m.hidden = true; it.fn(); AZIONI.menuBack(m); }; }
    return d;
  };
  items.forEach((/** @type {Bag | string} */ it) => {
    if (it === "-") { m.appendChild(document.createElement("hr")); return; }
    if (/** @type {Bag} */ (it).fila) {
      const r = document.createElement("div");
      r.className = "mrow"; r.setAttribute("role", "group");
      /** @type {Bag} */ (it).fila.forEach((/** @type {Bag} */ x) => r.appendChild(mk(x)));
      m.appendChild(r);
      return;
    }
    m.appendChild(mk(/** @type {Bag} */ (it)));
  });
  m.hidden = false; m.setAttribute("role", "menu");
  // keyboard: arrows move, Enter/Space choose, Esc closes
  if (!m._kb) { m._kb = true; m.addEventListener("keydown", (/** @type {KeyboardEvent} */ e) => {
    const its = [...m.querySelectorAll('div[role^=menuitem]:not(.dim), div[aria-disabled=true]')].filter(x => !x.closest(".ctxsub")), i = its.indexOf(document.activeElement);
    if (e.key === "Home" || e.key === "End") {
      e.preventDefault();
      if (its.length) its[e.key === "Home" ? 0 : its.length - 1].focus();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp" || e.key === "Tab") {
      e.preventDefault();
      const back = e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey);
      if (its.length) its[(i + (back ? -1 : 1) + its.length) % its.length].focus();
    } else if (e.key === "ArrowLeft" || e.key === "ArrowRight") { e.preventDefault(); e.stopPropagation(); }
    else if (e.key === "Enter" || e.key === " ") { if (i >= 0) { e.preventDefault(); if (!its[i].hasAttribute("aria-disabled")) its[i].click(); } }
    else if (e.key === "Escape") { e.preventDefault(); m.hidden = true; if (m._ret && m._ret.focus) m._ret.focus({ preventScroll: m._ret.classList.contains("pbmenu") }); }
  }); }
  // The file name itself is not keyboard focusable. Return to its row's checkbox.
  const row = ev instanceof MouseEvent && ev.target instanceof Element && ev.target.closest("#flst .fl");
  m._from = (row && row.querySelector("input[data-k]")) || document.activeElement;
  m._ret = m._from; m._lp = !!ev.lp; m._t = Date.now();
  // with a finger the menu opens beside it: lifting the finger must not click an item
  const off = document.documentElement.classList.contains("touch") ? 16 : 0;
  PLACE.event(m, ev, off);      // its real size: a finger makes the rows taller and wider; no room below: above the pointer
  m.querySelector('div[role^=menuitem]:not(.dim)')?.focus({ preventScroll: true });
}
document.addEventListener("pointerup", () => { const m = Q("#ctx"); if (m._lp && !m.hidden) m._up = Date.now(); }, true);
// a long press opens the menu: the click that may follow the lifted finger must not close it
document.addEventListener("click", () => { const m = Q("#ctx"); if (m._lp && m._up && Date.now() - m._up < 400) { m._lp = false; m._up = 0; return; } m.hidden = true; });
// the Correzione menu closes when the click is elsewhere
document.addEventListener("click", e => { document.querySelectorAll(".corrm:not([hidden])").forEach(m => { if (!m.parentNode.contains(e.target)) m.hidden = true; }); });
document.addEventListener("keydown", e => { if (e.key === "Escape") document.querySelectorAll(".corrm:not([hidden])").forEach(m => { m.hidden = true; }); });
// _ctxWas: this Esc only closed the menu (the full-screen handler below leaves the panel alone)
document.addEventListener("keydown", e => { if (e.key === "Escape") { /** @type {any} */ (e)._ctxWas = !Q("#ctx").hidden; if (/** @type {any} */ (e)._ctxWas) e.preventDefault(); Q("#ctx").hidden = true; } });
// CSV/TSV text carries its provenance line (PROV, schema provenance/1) by default; prov = the fields the export knows ({table, p, file}), or false for a file made for another program (mzFinder).
// `text` is a string, a Blob/Uint8Array or an (async) iterable of those: an iterable, or a string/Blob over 8 MB, goes piece by piece through OPFS (export-pezzi.js) with the same bytes.
async function dl(/** @type {string} */ name, /** @type {string | Blob | Uint8Array | Iterable<string | Uint8Array> | AsyncIterable<string | Uint8Array>} */ text, type = "application/octet-stream", prov = undefined) {
  const iter = typeof text !== "string" && !(text instanceof Blob) && !(text instanceof Uint8Array) && !!text && (Symbol.asyncIterator in text || Symbol.iterator in text);
  const size = iter ? 0 : typeof text === "string" ? text.length : /** @type {{ size?: number, byteLength?: number }} */ (text).size || /** @type {{ byteLength?: number }} */ (text).byteLength || 0;
  // the piece-by-piece writer is loaded on the first big export
  if ((iter || size >= 8 << 20) && window.loadScript) await window.loadScript("m:export-pezzi.js").catch(console.error);
  const EP = /** @type {any} */ (window).EXPORT_PEZZI, tab = /csv|tab-separated/.test(type);
  if (prov !== false && tab && typeof text === "string") text = await PROV.tsv(text, prov || {});
  else if (prov !== false && tab && EP && EP.isIter(text)) { const src = /** @type {AsyncIterable<string | Uint8Array>} */ (text); text = (async function* () { let first = true; for await (const p of src) { yield first && typeof p === "string" ? await PROV.tsv(p, prov || {}) : p; first = false; } })(); }
  const big = EP && (EP.isIter(text) || (typeof text === "string" ? text.length : /** @type {{ size?: number }} */ (text).size || /** @type {{ byteLength?: number }} */ (text).byteLength || 0) >= EP.MIN_STREAM);
  if (big) { try { await EP.save(name, text, type); } catch (e) { console.error(e); if (window.toast) toast(I18N.t("export.stream.fail")); } return; }
  saveBlob(new Blob([/** @type {BlobPart} */ (text)], { type }), name);
}
const LOCALE = "en-GB";           // dates in the exported files
// data of a plot as columns side by side (each trace has its own x), one sheet with the units in the headers: for graphs and tables made in Excel
function plotSheets(/** @type {Pannello} */ p) {
  const a = p._a; if (!a) return null;
  const cols = [], yt = (/** @type {Bag} */ s) => p.kind === "pda" ? I18N.t("export.col.pdaSignal") : isAnalog(p.kind) ? analogTitle(p, [s]) : CANALI.columnTitle(s, I18N.t("export.col.intensity"));
  if (p.type === "spec" && a.uvd && a.uvd.ser && a.uvd.ser.length > 1) a.uvd.ser.forEach((/** @type {Bag} */ s) => { cols.push([`nm - ${s.label}`, s.nm], [`${I18N.t("tdati.col.mau")} - ${s.label}`, s.y]); });
  else if (p.type === "spec" && a.uvd) cols.push(["nm", a.uvd.nm], [I18N.t("tdati.col.mau"), a.uvd.y]);
  else if (p.type === "spec") a.data.forEach((/** @type {Bag} */ x) => { cols.push([`m/z - ${x.f.label}`, x.d.mz], [`${I18N.t("export.col.intensity")} - ${x.f.label}`, x.d.y0 || x.d.y]); });
  else if (a.sr) {
    // total chromatograms of one run type share the time axis: one RT column
    const same = p.type === "chrom" && a.sr.length > 1 && a.sr.every((/** @type {Bag} */ q) => q.x.length === a.sr[0].x.length && q.x.every((/** @type {number} */ v, /** @type {number} */ i) => v === a.sr[0].x[i]));
    if (same) { cols.push(["RT (min)", a.sr[0].x]); a.sr.forEach((/** @type {Bag} */ sr) => cols.push([`${yt(sr)} - ${sr.name}`, sr.y])); }
    else a.sr.forEach((/** @type {Bag} */ sr) => { cols.push([`RT (min) - ${sr.name}`, sr.x], [`${yt(sr)} - ${sr.name}`, sr.y]); });
  }
  if (!cols.length) return null;
  const n = maxOf(cols.map(c => c[1].length)), rows = [];
  for (let i = 0; i < n; i++) rows.push(cols.map(c => (i < c[1].length ? c[1][i] : null)));
  /** @type {any[]} */
  const out = [{ name: ptitleP(p) || I18N.t("export.sheet.data"), head: cols.map(c => c[0]), rows, widths: cols.map(c => Math.min(44, Math.max(14, c[0].length + 2))) }];
  const metaRows = [
    [{ v: I18N.t("export.meta.property"), b: true }, { v: I18N.t("export.meta.value"), b: true }],
    [{ v: I18N.t("export.meta.title"), b: true }, ptitleP(p) || I18N.t("export.meta.chart")],
    [{ v: I18N.t("export.meta.type"), b: true }, (/** @type {Record<string, string>} */ ({ chrom: I18N.t("export.type.chrom", { kind: kindUp(p) }), xic: I18N.t("export.type.xic"), mrm: I18N.t("panel.title.mrm"), spec: I18N.t("export.type.spec", { ms: TITOLI.msSup(p.level || 1) }), map: I18N.t("panel.title.map") }))[p.type] || p.type],
    [{ v: I18N.t("export.meta.samples"), b: true }, plotFiles(p).map((/** @type {FileAperto} */ f) => f.label).join(", ")],
    [{ v: I18N.t("export.meta.caption"), b: true }, plotCaption(p)],
    [{ v: I18N.t("export.meta.date"), b: true }, new Date().toLocaleString(LOCALE)],
    [{ v: "Software", b: true }, APP_NAME]
  ];
  if (p.r0 != null && p.r1 != null) metaRows.push([{ v: I18N.t("export.meta.rtRange"), b: true }, `${p.r0.toFixed(2)} - ${p.r1.toFixed(2)}`]);
  if (a.x0 != null && a.x1 != null) metaRows.push([{ v: I18N.t("export.meta.axis"), b: true }, `${a.x0.toFixed(2)} - ${a.x1.toFixed(2)}`]);
  if (ibOf(p)) metaRows.push([{ v: I18N.t("export.meta.ibk"), b: true }, ibkText(ibOf(p))]);
  else if (p.fondo && p.fondo.mode === "auto") metaRows.push([{ v: I18N.t("export.meta.fondoAuto"), b: true }, fondoText(p)]);
  const subT = window.SUBREF ? SUBREF.text(p) : "";
  if (subT) metaRows.push([{ v: I18N.t("export.meta.sub"), b: true }, subT]); if (window.AMPLI && AMPLI.text(p)) metaRows.push([{ v: I18N.t("export.meta.amp"), b: true }, AMPLI.text(p) + " · " + I18N.t("export.note.amp")]);
  out.push({ name: I18N.t("export.sheet.meta"), rows: metaRows, widths: [24, 60] });
  if (subT) out.push({ name: I18N.t("export.sheet.notes"), rows: [[{ v: I18N.t("export.meta.sub"), b: true }, subT], [I18N.t("export.note.sub")]], widths: [28, 60] });
  if (ibOf(p)) out.push({ name: I18N.t("export.sheet.notes"), rows: [[{ v: I18N.t("export.meta.ibkApplied"), b: true }, ibkText(ibOf(p))], [I18N.t("export.note.ibk")]], widths: [28, 60] });
  else if (p.fondo && p.fondo.mode === "auto") out.push({ name: I18N.t("export.sheet.notes"), rows: [[{ v: I18N.t("export.meta.fondoAuto"), b: true }, fondoText(p)], [I18N.t("export.note.fondoAuto")]], widths: [28, 60] });
  return out;
}

