// @ts-strict
// @ts-noany
// @ts-check
// Experiment types of the Dati view: Full Scan, MS2 (Product Ion) and MRM never share a graph. Classic script, loaded after explore.js
// (uses E, ESP, tabFiles, tabPanels, addPanel, ... from there). Each type has its own block of panels (and starting layout) on the same page; E.tab is the type of the current file.

const firstTab = () => (ESP.ids.find((/** @type {string} */ t) => tabFiles(t).length) || ESP.ids[0]);
const pickTab = (/** @type {string | null | undefined} */ want) => (want && tabFiles(want).length ? want : firstTab());
E.curBy = {};

// the page goes to the first panel of an experiment type. A panel that is still being drawn makes the page longer, or another layout ends the smooth scroll half-way: for 3 s the page goes on
// to the block, unless the user moves or presses something
function scrollToBlock(/** @type {string} */ t) {
  const user = new AbortController(), end = performance.now() + 3500;
  for (const n of ["wheel", "touchstart", "pointerdown", "keydown"]) addEventListener(n, () => user.abort(), { signal: user.signal, passive: true, capture: true });
  let last = -1, left = 3;
  const go = () => {
    const f = E.panels.filter((/** @type {Pannello} */ q) => q.tab === t && q.el).sort((/** @type {Pannello} */ u, /** @type {Pannello} */ v) => u.y - v.y)[0];
    if (user.signal.aborted || E.tab !== t || !f || performance.now() > end) { user.abort(); return; }
    const room = document.documentElement.scrollHeight - innerHeight - scrollY, top = f.el.getBoundingClientRect().top;
    if (last < 0 || scrollY === last && (top < 0 ? top < -5 : top > innerHeight / 4 && room > 8) && left-- > 0) f.el.scrollIntoView({ block: "start", behavior: FRAME.behavior() });
    last = scrollY; setTimeout(go, 200);
  };
  setTimeout(go, 500);
}

/** @param {string} t @param {boolean} [quiet] @param {string} [motivo] */
function setTab(t, quiet, motivo) {
  if (t === E.tab && !quiet) return;
  E.curBy[E.tab] = E.cur;
  // coming back to a tab: same active graph as when the student left it (no automatic scroll)
  E.activeBy = E.activeBy || {};
  E.activeBy[E.tab] = E.active; STATO.scheda(t, motivo || "tab");
  const back = E.curBy[t]; STATO.file(E.files[back]?.kind === t ? back : (tabFiles()[0] || { k: E.cur }).k, "tab");
  setActive(E.activeBy[t] && E.panels.includes(E.activeBy[t]) ? E.activeBy[t] : null); playStop();
  // changing tab: the axes of the spectra are free again
  E.panels.forEach((/** @type {Pannello} */ q) => { if (q.type === "spec") q.lock = null; });
  // no full-screen veil here: a tab (or a file of another type) opening after start-up never blocks the page, its panels fade in where they stay
  ensureLayout();
  fitWidth(); relayout(); fitHost(); renderFileList(); renderNav();
  // @ts-expect-error toolbar() of explore.js is also window.toolbar (a BarProp) for lib.dom
  toolbar();
  FRAME.next(() => redrawAll());
  uiSave();
}

// first time a tab is shown (or after all its panels were closed and the page reloaded): its starting layout
function ensureLayout() {
  // every type with a visible file gets its block, placed under the ones already there (also the type just opened by a click in the list)
  if (lrTog()) ensureBlocks();
  // high resolution: the experiments share their panels, only the ones of the detector traces are apart
  else if (E.panels.some((/** @type {Pannello} */ p) => p.tab === "trace")) ensureBlocks([E.tab]);
  // a block is made only for a type with a visible file: no empty panels
  else if (tabFiles().some((/** @type {MzFile} */ f) => f.vis) && !E.panels.some((/** @type {Pannello} */ p) => p.tab === E.tab)) defaultLayoutTab(E.tab);
  ensureTraces();
}
/** does the file hold the trace this chromatogram plots (the UV, the trace of a detector)? */
const holdsTrace = (/** @type {Pannello} */ p, /** @type {MzFile} */ f) => p.kind === "pda" ? !!f.pda : !!analogOf(f, p.kind);
// the files with only detector traces: runs with the same detector share a chromatogram, one with another detector gets its own under it
function ensureTraces() {
  E.files.filter((/** @type {MzFile} */ f) => f.vis && !f.gone && ESP.traces(f)).forEach((/** @type {MzFile} */ f) => {
    if (E.panels.some((/** @type {Pannello} */ p) => p.type === "chrom" && p.tab === "trace" && holdsTrace(p, f))) return;
    const y = E.panels.reduce((/** @type {number} */ m, /** @type {Pannello} */ q) => Math.max(m, q.y + q.h + 24), 0);
    STATO.conScheda("trace", () => addPanel("chrom", { tab: "trace", kind: ESP.segnale(f), x: 0, y, w: hostWidth(), h: 420, full: true }), "blocks");
  });
}
// every experiment type that has files gets its block (its starting layout) under the ones already on the page
function ensureBlocks(ids = ESP.ids) {
  ids.forEach((/** @type {string} */ t) => {
    if (t === "trace") return;      // ensureTraces()
    // a type whose files are all closed has no block until one of them is opened
    if (!tabFiles(t).some((/** @type {MzFile} */ f) => f.vis) || E.panels.some((/** @type {Pannello} */ p) => p.tab === t)) return;
    const before = new Set(E.panels);
    STATO.conScheda(t, () => defaultLayoutTab(t), "blocks");
    const shift = () => {
      const nw = E.panels.filter((/** @type {Pannello} */ q) => !before.has(q) && q.tab === t && !q._sh); if (!nw.length) return false;
      const top = minOf(nw.map((/** @type {Pannello} */ q) => q.y)), off = E.panels.filter((/** @type {Pannello} */ q) => q.tab !== t).reduce((/** @type {number} */ m, /** @type {Pannello} */ q) => Math.max(m, q.y + q.h + 24), 0) - top;
      nw.forEach((/** @type {Pannello} */ q) => { q._sh = 1; q.y += off; apply(q); });
      relayout(); fitHost(); renderFileList(); return true;
    };
    if (!shift() && t === "mrm") { let i = 0; const iv = setInterval(() => { if (shift() || ++i > 80) clearInterval(iv); }, 150); }
  });
}
// The blocks of the types one under the other, in the order of the types. Panels of a session saved when only one type was shown at a time share the same space: if two panels of different types cover each other the blocks are moved down here.
// Panels moved by the user among those of another type cover nothing: they stay where they are.
function stackBlocks() {
  const over = (/** @type {Pannello} */ a, /** @type {Pannello} */ b) => a.tab !== b.tab && Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y) > 1 && Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x) > 1;
  if (!E.panels.some((/** @type {Pannello} */ a, /** @type {number} */ i) => E.panels.some((/** @type {Pannello} */ b, /** @type {number} */ j) => j > i && over(a, b)))) return;
  /** @type {number | null} */
  let y = null;
  ESP.ids.forEach((/** @type {string} */ t) => {
    const ps = E.panels.filter((/** @type {Pannello} */ p) => p.tab === t); if (!ps.length) return;
    const top = minOf(ps.map((/** @type {Pannello} */ p) => p.y)), off = y === null ? 0 : y - top;
    ps.forEach((/** @type {Pannello} */ p) => { p._sh = 1; if (off) { p.y += off; apply(p); } });
    y = maxOf(ps.map((/** @type {Pannello} */ p) => p.y + p.h)) + 24;
  });
}
// transitions of the MRM files and which one is the quantifier / qualifier (by the name in the method: Quant, Qual; otherwise the first and the second).
// The calibration line itself is NOT made by the program: the students do it in Excel from the integration table.
const CAL = { quant: null, qual: null, trs: /** @type {any[]} */ ([]) };
function calPick() {
  const t = CAL.trs;
  if (!t.some(x => x.key === CAL.quant)) CAL.quant = (t.find(x => /quant/i.test(x.name)) || t[0] || {}).key || null;
  // without Quant/Qual names the second transition must share the Q1 of the first (same compound), otherwise there is only one
  const q1 = (/** @type {string | null} */ k) => String(k || "").split(">")[0], ions = (/** @type {string | null} */ k) => String(k || "").replace(/ #\d+$/, "");
  const other = (/** @type {Bag} */ x) => ions(x.key) !== ions(CAL.quant);      // the same masses in another time window are not a second ion
  if (!t.some(x => x.key === CAL.qual) || CAL.qual === CAL.quant) CAL.qual = (t.find(x => /qual/i.test(x.name) && other(x) && q1(x.key) === q1(CAL.quant)) || t.find(x => /qual/i.test(x.name) && other(x)) || t.find(x => other(x) && q1(x.key) === q1(CAL.quant)) || {}).key || null;
}
async function calLoad() {
  const mf = E.files.filter((/** @type {MzFile} */ f) => f.kind === "mrm"), seen = new Map();
  (await Promise.all(mf.map((/** @type {MzFile} */ f) => getMrm(f.k)))).forEach(tr => tr.forEach((/** @type {Bag} */ t) => { const key = trKey(t); if (!seen.has(key)) seen.set(key, { key, name: t.name || "" }); }));
  CAL.trs = [...seen.values()]; calPick();
}

// MS2 experiments = one per precursor, over all the MS2 files: [{prec, ce: [..], n scans, files: n}]
function ms2Exps() {
  const m = new Map();
  tabFiles("ms2").forEach((/** @type {MzFile} */ f) => (f.ms2_exps || []).forEach((/** @type {Bag} */ x) => {
    const e = m.get(x.prec) || { prec: x.prec, ce: new Set(), n: 0, files: new Set(), k: f.k };
    if (x.ce != null) e.ce.add(x.ce); e.n += x.n; e.files.add(f.k); m.set(x.prec, e);
  }));
  const l = [...m.values()];
  // a data-dependent file has many precursors with few scans: the most scanned first
  return l.length > 8 ? l.sort((a, b) => b.n - a.n) : l.sort((a, b) => (a.prec ?? 0) - (b.prec ?? 0));
}
// a triangle on the survey chromatogram: open that product-ion scan in the MS2 tab
async function goMs2(/** @type {Bag} */ t) {
  setTab("ms2", true);
  await new Promise(r => setTimeout(r, 700));
  await ms2Switch(t.prec);
  const c = tabPanels("ms2").filter((/** @type {Pannello} */ q) => q.type === "chrom").sort((/** @type {Pannello} */ a, /** @type {Pannello} */ b) => a.y - b.y)[0]; if (!c) return;
  STATO.file(t.k2, "transition"); c.cur = t.rt; c.sel = null; const dt = 0.01;
  pushLinked(c, t.rt - dt / 2, t.rt + dt / 2, t.k2); draw(c); uiSave();
}

/** Share the available height across the TIC and its spectra, keeping each plot readable on short screens. */
function firstPlotHeights(/** @type {number} */ available, /** @type {number} */ gap, trio = false) {
  const count = trio ? 3 : 2, usable = Math.floor(available - (count - 1) * gap);
  const hs = Math.max(190, Math.floor(usable / count));
  return [Math.max(190, usable - (count - 1) * hs), hs];
}
/** Height the window leaves to the plots under `top` (page px). Shared by the first layout and by every later fit: two rules would make the plots jump as a file opens. */
function plotRoom(/** @type {number} */ top, scale = 1) {
  // Keep 4px of bare page below the 16px fitHost gutter for outside taps on iPad.
  return (innerHeight - top) / scale - (parseFloat(getComputedStyle(Q("#v-data")).paddingBottom) || 0) - 16 - 4;
}
function ticSpecHeights(trio = false) {
  const dp = Q("#dpanels"), rect = dp.getBoundingClientRect(), shown = dp.offsetParent && rect.width;
  return firstPlotHeights(shown ? plotRoom(rect.top + scrollY, rect.width / dp.offsetWidth) : plotRoom(Q("header").getBoundingClientRect().height + 84), pnlGap(), trio);
}
// Only the panels created by a default layout participate. A saved or hand-sized
// layout keeps its own geometry. Never use a previous expansion as the baseline.
/** @type {WeakMap<Pannello, number>} */
const autoPlotHeight = new WeakMap();
let plotFitFrame = 0;
function schedulePlotFit() {
  if (!plotFitFrame) plotFitFrame = FRAME.next(fitAutomaticPlots);
}
function fitAutomaticPlots() {
  plotFitFrame = 0;
  const dp = Q("#dpanels");
  /** @type {Pannello[]} */ const plots = stackOrder();
  if (!dp.offsetParent || !plots.length || plots.length !== E.panels.length) return;
  if (plots.some(p => autoPlotHeight.get(p) !== p.h || LAYOUT.inRiga(p, plots) || p.el.classList.contains("max"))) return;
  const rect = dp.getBoundingClientRect(), scale = rect.width / dp.offsetWidth;
  if (!scale) return;
  const gaps = plots.slice(1).reduce((sum, p, i) => sum + gapAfter(plots[i], p), 0);
  const room = Math.floor(plotRoom(rect.top + scrollY, scale) - gaps);
  const n = plots.length, base = Math.max(190, Math.floor(room / n));
  const extra = Math.max(0, room - base * n);
  // Wrapped touch controls can leave less than the canvas minimum inside the
  // clipped card. Measure before writing heights and let the page scroll.
  const floors = plots.map(p => {
    const min = parseFloat(getComputedStyle(p.cv).minHeight) || 0;
    return Math.ceil(p.cv.offsetTop + min + p.el.offsetHeight - p.el.clientHeight);
  });
  let changed = false;
  plots.forEach((p, i) => {
    const h = Math.max(floors[i], base + (i < extra ? 1 : 0));
    if (p.h === h) return;
    p.h = h; autoPlotHeight.set(p, h); changed = true;
  });
  if (!changed) return;
  // A fit is not a move of the user: the panels below take their place at once, without the glide of `.pnl`.
  for (const p of plots) p.el.style.transition = "none";
  relayout(); fitHost(); // the existing size observers redraw the canvases
  void dp.offsetHeight;
  for (const p of plots) p.el.style.transition = "";
}
let watchingPlotSize = false;
// Crossing the dock breakpoint can paint before the window resize listener.
function fitPlotHeightsNow() {
  if (!watchingPlotSize) return;
  FRAME.cancel(plotFitFrame);
  fitAutomaticPlots();
}
function trackAutomaticPlots(/** @type {Pannello[]} */ plots) {
  if (!watchingPlotSize) {
    // Fit heights alongside fitWidth, before drawSized paints the next frame.
    addEventListener("resize", fitPlotHeightsNow);
    document.addEventListener("fullscreenchange", schedulePlotFit);
    FRAME.ro(Q("#v-workspace"), schedulePlotFit);
    FRAME.ro(Q("#dpanels"), schedulePlotFit);
    watchingPlotSize = true;
  }
  for (const p of plots) autoPlotHeight.set(p, p.h);
  fitAutomaticPlots(); // before the first paint, or the page visibly jumps
  schedulePlotFit();
}
/** Where the panels of a new type of data start: at the top as always, but under a page with panels put side by side by hand, or they came in the middle of a row and broke it. */
const newTop = () => { const st = stackOrder(); return st.some((/** @type {Pannello} */ q) => LAYOUT.inRiga(q, st)) ? maxOf(st.map((/** @type {Pannello} */ q) => q.y + q.h)) + 24 : 0; };
function defaultLayoutTab(/** @type {string} */ t) {
  const w = hostWidth();
  if (ESP.voce(t)?.vista === "tic-spettro") {
    const nodi = !!ESP.voce(t)?.nodi, f0 = tabFiles(t)[0];
    // chromatogram + linked spectrum must both fit in the window (a laptop at 1280x720 would push the spectrum below the fold and the arrows need both in view)
    const trio = !nodi && !!window.DDA && DDA.trio(f0);
    const g = pnlGap(), [hc, hs] = ticSpecHeights(trio), top = newTop();
    // the panels drawn while the file was indexed (tic-provvisorio.js) become these: same canvases, zoom and cursor
    const early = !nodi && /** @type {any} */ (window).TICPROV?.adopt(t, f0, w, hc, hs, trio);
    const c = early?.c || addPanel("chrom", { tab: t, x: 0, y: top, w, h: hc, full: true });
    const sp = early?.sp || addPanel("spec", { tab: t, link: c.id, k: f0.k, level: 1, x: 0, y: top + hc + g, w, h: hs, full: true });
    const product = early?.s2 || (trio ? DDA.make(c, sp) : null);
    // an MSn infusion starts on its richest node (the TIC of the node and its mean spectrum)
    if (nodi) INF.layout(c, sp, f0); else if (!(/** @type {any} */ (window).TICPROV?.spectrumAt(c, sp, f0))) apexSpectrum(c, sp);      // spectrumAt: the scan chosen on the provisional TIC
    trackAutomaticPlots(product ? [c, sp, product] : [c, sp]);
    // high-resolution bench: product ions that are not a DDA (infusion MSn, PRM) get their own cells under the survey
    if (window.BANCO) BANCO.afterLayout();
  } else if (t === "ms2") {
    const exps = ms2Exps(), cur = E.files[E.cur], f0 = cur && cur.kind === t && cur.vis && !cur.gone ? cur : tabFiles("ms2").find((/** @type {MzFile} */ f) => f.vis) || tabFiles("ms2")[0]; let y = newTop();
    // ONE pair (chromatogram + spectrum) for the first precursor of a shown file (one of a hidden file draws nothing); the list on the left switches it
    const e0 = exps.find(e => e.files.has(f0.k));
    const list = e0 ? [{ ...e0, k: f0.k }] : exps.length ? exps.slice(0, 1) : [{ prec: null, k: f0.k }];
    list.forEach(e => { const c = addMs2Chrom(e, y); trackAutomaticPlots([c, addMs2Spec(c, e, y + 260)]); y += 550; });
  } else if (t === "mrm") {
    if (E._mrmLoading) return; E._mrmLoading = true;
    calLoad().catch(() => {}).then(async () => {
      const ticked = () => tabFiles("mrm").filter((/** @type {MzFile} */ f) => f.vis), files = ticked();
      const shown = tabPanels("mrm").length || !files.length ? [] : await mrmShownKeys(files).catch(() => /** @type {string[]} */ ([]));
      E._mrmLoading = false; if (tabPanels("mrm").length) return;
      // the ticks changed while the channels were read: nothing for files no longer shown, the layout again for the ones shown now
      const now = ticked(); if (!now.length) return;
      if (now.length !== files.length || now.some((/** @type {MzFile} */ f, /** @type {number} */ i) => f !== files[i])) { ensureLayout(); return; }
      HIDDEN.back(shown); if (tabPanels("mrm").length) return;      // the panel of these channels that waits for another sample, not a second one
      // the student's last choice of channels when the samples shown have some of them, otherwise the quantifier / qualifier
      const w2 = hostWidth(), keys = [CAL.quant, CAL.qual].filter(Boolean), mem = mrmRecall(shown);
      const pn = addPanel("mrm", { tab: "mrm", tr: mem ?? (keys.length ? keys : ""), title: window.SIMUI && SIMUI.allSim() ? "@sim" : PT.mrm, x: 0, y: newTop(), w: w2, h: 420, full: true, imode: "man", intf: "all", intfFixed: true });
      trackAutomaticPlots([pn]);
      pn._trAuto = pn.tr;   // what the layout chose is not the student's choice: it is not remembered
      relayout(); fitHost(); uiSave();
    });
  }
}
// the channels an MRM / SIM panel draws: its choice (p.tr), or all of them when none of the chosen ones is in the files shown (a SIM file shown after the MRM
// file whose quantifier / qualifier the layout chose would draw nothing); the choice itself stays for when those files come back (canali.js ticks the same)
function mrmSel(/** @type {string | string[] | null | undefined} */ tr, /** @type {string[]} */ keys) {
  const want = Array.isArray(tr) ? tr : tr ? [tr] : [];
  return want.length && !want.some(k => keys.includes(k)) ? "" : tr;
}
// the channels last plotted by an MRM / SIM panel, one choice per kind (SIM ions, transitions), for this session: a sample unticked and ticked again, or another
// sample with those channels, opens on that choice (the program only remembers what the student picked); channels the samples shown lack are left out
const MRM_MEM = /** @type {Record<string, string | string[]>} */ ({});
const mrmKindOf = (/** @type {string[]} */ keys) => keys.every(k => !k.includes(">")) ? "sim" : "srm";
function mrmRemember(/** @type {string | string[] | null | undefined} */ tr, /** @type {string[]} */ keys) {
  if (keys.length && tr != null) MRM_MEM[mrmKindOf(keys)] = Array.isArray(tr) ? [...tr] : tr;
}
// "" (every channel), the remembered channels the samples shown have, or null (nothing remembered or none of them there: the default)
function mrmRecall(/** @type {string[]} */ keys) {
  const m = keys.length ? MRM_MEM[mrmKindOf(keys)] : undefined; if (m === undefined) return null; if (m === "") return "";
  const w = (Array.isArray(m) ? m : [m]).filter(k => keys.includes(k)); return w.length ? w : null;
}
async function mrmShownKeys(/** @type {MzFile[]} */ fs) {
  return [...new Set((await Promise.all(fs.map(f => getMrm(f.k)))).flat().map((/** @type {Bag} */ t) => trKey(t)))];
}

// one MS2 experiment = precursor chromatogram (above) + product-ion spectrum (below, linked); the sidebar opens the chromatogram alone (addMs2Chrom), the spectrum comes on a double click
function addMs2Chrom(/** @type {Bag} */ e, /** @type {number} */ y) {
  const w = hostWidth();
  return addPanel("chrom", { tab: "ms2", prec: e.prec, title: ptMs2(e.prec), x: 0, y, w, h: 250, full: true });
}
function addMs2Spec(/** @type {Pannello} */ c, /** @type {Bag} */ e, /** @type {number} */ y) {
  const f0 = tabFiles("ms2")[0], k = e.k ?? f0.k;
  const sp = addPanel("spec", { tab: "ms2", link: c.id, k, level: lvN(k), prec: e.prec, title: ptProduct(e.prec), x: 0, y, w: c.w, h: 280, full: true });
  apexSpectrum(c, sp); return sp;
}
function addMs2Pair(/** @type {Bag} */ e, /** @type {number} */ y) { const c = addMs2Chrom(e, y); addMs2Spec(c, e, y + 260); return c; }
// the MS2 file drawn for a precursor: when the drawn one (one per never-overlaid type, ESP.soloUno) does not hold it, the first file that does becomes the
// current and only ticked one of its type (a chromatogram of a hidden or undrawn file would be empty: «no file visible»); true when the ticks changed
function ms2Show(/** @type {number | string} */ prec) {
  if (ms2Drawn().some((/** @type {MzFile} */ f) => ms2Holds(f, prec))) return false;
  const h = tabFiles("ms2").find((/** @type {MzFile} */ f) => !f.gone && ms2Holds(f, prec)); if (!h) return false;
  STATO.file(h.k, "file"); fileViewDo(() => sibsOf(h).forEach((/** @type {MzFile} */ g) => { g.vis = true; })); return true;
}
// the MS2 files drawn now (ticked, and one per never-overlaid type)
const ms2Drawn = () => ESP.soloUno(tabFiles("ms2").filter((/** @type {MzFile} */ f) => f.vis && !f.gone));
const ms2PairOf = (/** @type {unknown} */ prec) => E.panels.find((/** @type {Pannello} */ p) => p.tab === "ms2" && p.type === "chrom" && String(p.prec) === String(prec));
// sidebar of the MS2 tab: tick a precursor to show its chromatogram (created if missing; its spectrum comes on a double click on the name or on the chromatogram), untick to close its graphs, click the name to go to them
// a row of the sidebar is one (file, precursor) pair: ticked when the precursor chromatogram exists and draws that file
const ms2RowOn = (/** @type {number | string} */ prec, /** @type {number} */ k) => { const c = ms2PairOf(prec); return !!c && shownFor(c).some((/** @type {MzFile} */ f) => f.k === k && !f.gone); };
// the MS2 files that hold a precursor
const ms2Holds = (/** @type {MzFile} */ f, /** @type {unknown} */ prec) => (f.precursors || []).some((/** @type {number} */ v) => Math.abs(v - Number(prec)) < 0.6);
// an MS2 pair draws only the drawn files (shownFor: ticked, one per never-overlaid type, kept by its rows) that hold its precursor; null for any other panel
const ms2PairFiles = (/** @type {Pannello} */ p) => p.tab === ESP.ms2 && p.type === "chrom" && p.prec != null && /** @type {unknown} */ (p.prec) !== "" ? shownFor(p).filter((/** @type {MzFile} */ f) => !f.gone && ms2Holds(f, p.prec)) : null;
const ms2Holders = (/** @type {number | string} */ prec) => tabFiles("ms2").filter((/** @type {MzFile} */ f) => ms2Holds(f, prec)).map((/** @type {MzFile} */ f) => f.k);
// the top MS2 pair over a precursor no visible file holds (cleanupOrphanPanels) moves to the first precursor of the drawn MS2 file that no other pair shows; true when it moved
function ms2Rehome(/** @type {Pannello} */ c) {
  const top = tabPanels("ms2").filter((/** @type {Pannello} */ q) => q.type === "chrom").sort((/** @type {Pannello} */ a, /** @type {Pannello} */ b) => a.y - b.y)[0];
  if (c !== top || c.tab !== ESP.ms2) return false;
  const taken = tabPanels("ms2").filter((/** @type {Pannello} */ q) => q.type === "chrom" && q !== c).map((/** @type {Pannello} */ q) => Number(q.prec));
  const prec = ms2Drawn().flatMap((/** @type {MzFile} */ f) => (f.ms2_exps || []).map((/** @type {Bag} */ e) => e.prec).filter((/** @type {number | null} */ v) => v != null).sort((/** @type {number} */ a, /** @type {number} */ b) => a - b))
    .find((/** @type {number} */ v) => !taken.some((/** @type {number} */ t) => Math.abs(t - v) < 0.6));
  if (prec == null) return false;
  c.ks = null; ms2Switch(prec, false); return true;
}
function ms2Toggle(/** @type {number | string} */ prec, /** @type {boolean} */ on, /** @type {number | undefined} */ k = undefined) {
  let c = ms2PairOf(prec);
  if (k != null) {
    // one file only: the other rows of the same precursor keep their own state
    // the row of a file that is not drawn: the file becomes the current and only ticked one of its type (its pair would be blank otherwise)
    const f = E.files[k];
    if (on && f && !ms2Drawn().includes(f)) { STATO.file(k, "file"); fileViewDo(() => sibsOf(f).forEach((/** @type {MzFile} */ g) => { g.vis = true; })); c = ms2PairOf(prec); }
    const cur = c ? (c.ks || ms2Holders(prec)) : [];
    const ks = on ? [...new Set([...cur, k])] : cur.filter((/** @type {number} */ q) => q !== k);
    // the pair closes when none of the files it keeps is drawn (it would be blank); it closes with the files it had, or its undo would bring back a blank one
    const shut = !on && c && !ms2Drawn().some((/** @type {MzFile} */ g) => ks.includes(g.k));
    if (c && !shut) c.ks = ks;
    if (on && !c) { const e = ms2Exps().find(x => String(x.prec) === String(prec)); if (e) { c = addMs2Chrom(e, tabPanels().reduce((/** @type {number} */ m, /** @type {Pannello} */ q) => Math.max(m, q.y + q.h + pnlGap()), 0)); c.ks = ks; relayout(); fitHost(); } }
    if (on) redrawAll();
    if (shut) { [...E.panels.filter((/** @type {Pannello} */ q) => q.link === c.id || q.src === c.id), c].forEach(q => q.el.querySelector(".x").click()); }
    else if (c) draw(c);
    renderFileList(); uiSave(); return;
  }
  if (on) ms2Show(prec);
  if (on && !c) { const e = ms2Exps().find(x => String(x.prec) === String(prec)); if (e) { addMs2Chrom(e, tabPanels().reduce((/** @type {number} */ m, /** @type {Pannello} */ q) => Math.max(m, q.y + q.h + pnlGap()), 0)); relayout(); fitHost(); } }
  if (on) redrawAll();
  if (!on && c) { [...E.panels.filter((/** @type {Pannello} */ q) => q.link === c.id || q.src === c.id), c].forEach(q => q.el.querySelector(".x").click()); }
  renderFileList(); uiSave();
}
// click on a precursor in the list: if it already has its graphs, go there; otherwise the main pair (the top one) switches to it: no new panels
// double click on a precursor in the list: its product-ion spectrum (the chromatogram is created too if missing) at the highest scan
async function ms2Spectrum(/** @type {number | string} */ prec) {
  let c = ms2PairOf(prec); if (!c) { ms2Toggle(prec, true); c = ms2PairOf(prec); } if (!c) return;
  ms2Show(prec); renderFileList();
  let sp = E.panels.find((/** @type {Pannello} */ q) => q.type === "spec" && q.link === c.id);
  if (!sp) { const e = ms2Exps().find(x => String(x.prec) === String(prec)); if (!e) return; sp = newSpec(c, null, null, e.k ?? tabFiles("ms2")[0].k); sp.level = lvN(sp.k); }
  await apexSpectrum(c, sp);
  setActive(sp); front(sp.el);
}
function ms2Goto(/** @type {number | string} */ prec) {
  const c = ms2PairOf(prec); if (!c) return ms2Switch(/** @type {number} */ (prec));
  setActive(c); front(c.el); window.scrollTo({ top: Q("#dpanels").getBoundingClientRect().top + scrollY + c.y - hdrH() - 12, behavior: FRAME.behavior() });
}
// `k`: the spectrum is of that file, not of the highest of all; `show` = false keeps the other files hidden (the file just shown alone, ms2Follow)
function ms2Switch(/** @type {number | null} */ prec, show = true, k = /** @type {number | undefined} */ (undefined)) {
  const c = tabPanels("ms2").filter((/** @type {Pannello} */ q) => q.type === "chrom").sort((/** @type {Pannello} */ a, /** @type {Pannello} */ b) => a.y - b.y)[0];
  if (!c) return prec == null ? undefined : ms2Toggle(prec, true);
  c.prec = prec; c.title = ptMs2(prec); c.sel = null; if (show && prec != null) ms2Show(prec);
  const live = E.panels.filter((/** @type {Pannello} */ q) => q.type === "spec" && q.link === c.id);
  live.forEach((/** @type {Pannello} */ sp) => { sp.prec = prec; sp.zoom = null; sp.zoomY = null; sp.lock = null; sp.title = ptProduct(prec); });
  ctl(c); live.forEach(ctl);
  renderFileList(); uiSave();
  // the spectrum of the highest scan of the new precursor
  return Promise.resolve(draw(c)).then(() => live[0] ? apexSpectrum(c, live[0], k) : null);
}
// the file just picked in the list (a click, soloFile) whose precursors do not include the one of the MS2 pair: the pair switches to its first precursor, or the chromatogram and spectrum stay blank
function ms2Follow(/** @type {MzFile} */ f0) {
  const ps = (f0.ms2_exps || []).map((/** @type {Bag} */ e) => e.prec).filter((/** @type {number | null} */ v) => v != null).sort((/** @type {number} */ a, /** @type {number} */ b) => a - b);
  const cs = tabPanels("ms2").filter((/** @type {Pannello} */ q) => q.type === "chrom").sort((/** @type {Pannello} */ a, /** @type {Pannello} */ b) => a.y - b.y), c = cs[0];
  if (!c || f0.kind !== c.tab) return;
  const kind = window.TITOLI?.fixedScan(f0);
  if (kind === "NL" || kind === "NG") return c.prec == null ? undefined : (c.ks = [], ms2Switch(null, false, f0.k));      // no precursor to choose: the traces of the files that have none, or nothing would be drawn
  if (!ps.length) return;
  if (kind === "PREC" && c.prec == null) { c.ks = null; return ms2Switch(ps[0], false); }
  if (c.ks && !c.ks.includes(f0.k)) c.ks = null;
  // a pair that already draws a precursor of the file (the top one or a second pair) is left as it is
  if (cs.some((/** @type {Pannello} */ q) => q.prec == null || /** @type {unknown} */ (q.prec) === "" || ps.some((/** @type {number} */ v) => Math.abs(v - Number(q.prec)) < 0.6))) return;
  return ms2Switch(ps[0], false);
}
