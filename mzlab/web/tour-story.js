// @ts-strict
"use strict";
// The story of the example files (chapter 5 of tour.js): one irradiation seen in Full Scan, identified by MS², quantified by MRM and confirmed at high resolution.
// Each step opens the example group it talks about (DEMO_SETS, the same path as the example chips, each file once) and points at the control that shows it.
// Texts: lang/en/tour.js, keys tour.<id>.title|text|try. Classic script, loaded on first use.
// The example files in the session: which are there, opening and showing a group, taking them out.
const STORYFILES = (() => {
  const nameOf = (/** @type {any} */ f) => (f.file || "").split("#")[0];
  const mine = new Set(["full", "ms2", "mrm", "hrms"].flatMap(s => DEMO_SETS[s]));
  const live = () => E.files.filter(f => !f.gone);
  const setAside = () => ST.files.filter((/** @type {any} */ r) => !OPENNOW.isOpen(r.name) && !E.files.some(g => g.gone && nameOf(g) === r.name));
  /** a file of the student's is in the session: the story neither starts nor moves on, because it chooses what is open and what is shown */
  const own = () => live().some(f => !mine.has(nameOf(f))) || setAside().some((/** @type {any} */ r) => !mine.has(r.name));
  /** the example files in the session, open or set aside */
  const names = () => [...new Set(live().map(nameOf).concat(setAside().map((/** @type {any} */ r) => r.name)))].filter(n => mine.has(n));
  const filesOf = (/** @type {string} */ set) => live().filter(f => DEMO_SETS[set].includes(nameOf(f)));
  const isOpen = (/** @type {string} */ set) => DEMO_SETS[set].every((/** @type {string} */ n) => OPENNOW.isOpen(n));

  /** Opens a group: downloads the files not in the list yet, then switches between low and high resolution (never open together) if it has to. */
  async function open(/** @type {string} */ set) {
    if (own()) { window.toast(I18N.t("tour.story.own")); return; }
    await upload([], "data", DEMO_SETS[set]);
    await OPENNOW.idle();
    const hr = set === "hrms";
    if (!isOpen(set) && OPENNOW.world() === !hr) { await OPENNOW.toWorld(hr); await OPENNOW.idle(); }
    // a file of the group unticked in the sample table comes back
    for (const r of ST.files) if (DEMO_SETS[set].includes(r.name) && !OPENNOW.isOpen(r.name)) OPENNOW.tick(r, true);
    await OPENNOW.idle();
  }

  /** the files a step shows: the group, or only its first file */
  const chosen = (/** @type {string} */ set, first = false) => filesOf(set).filter(f => !first || nameOf(f) === DEMO_SETS[set][0]);
  /** they are the ones on screen (some parts of a file, like the MS² of a DDA one, are ticked by the page itself) @param {any[]} fs */
  const shown = fs => !!fs.length && E.tab === fs[0].kind && fs.some(f => f.vis) && live().every(f => !f.vis || fs.includes(f)) && new Set(fs.filter(f => f.vis).map(nameOf)).size === new Set(fs.map(nameOf)).size;
  /** Shows the files of a step and hides the others. Nothing moves when they are already on screen. */
  function show(/** @type {string} */ set, first = false) {
    const fs = chosen(set, first), lead = fs[0];
    if (!lead || shown(fs)) return;
    E._grpOpen = { ...E._grpOpen, [lead.kind]: true };      // its rows are in view in the list
    soloNow(lead);
    if (!first) {
      fileViewNow(() => fs.forEach(f => { f.vis = true; }));
      renderFileList.now(); renderNav(); redrawAll(); uiSave();
    }
  }
  /** Takes the example files out of the session and frees them, open or set aside, at once as the end of the other tours does; a file of the student's stays. */
  async function remove() {
    const rs = setAside().filter((/** @type {any} */ r) => mine.has(r.name)).map(rowRemoval).concat(live().filter(f => mine.has(nameOf(f))).map(fileRemoval));
    rs.forEach((r, i) => r.take(i < rs.length - 1));
    for (const r of rs) await r.free(true).catch(() => { /* not in the browser store (desktop): nothing to free */ });
    renderFiles();
    await reindexAfterFree();
    uiSave();
  }
  return { own, names, isOpen, open, chosen, shown, show, remove };
})();
const TOURSTORY = (() => {
  const { own, names, isOpen, open, chosen, shown, show } = STORYFILES;
  const panel = (/** @type {string} */ sel) => () => /** @type {HTMLElement | null} */ (document.querySelector(sel));
  const chrom = panel(".pnl.chrom canvas");
  const seen = (/** @type {HTMLElement | null} */ el) => !!el && el.offsetParent !== null && el.getBoundingClientRect().width > 0;
  /** the control of the step is on screen; the one of a step with a `prep` (the file list) appears with it @param {any} step */
  const there = step => !!step.prep || seen(step.target());
  /** a step about the group `set`: ready when its files are the ones on screen and its control is there (the panels are built a moment after the files are shown) @param {string} set @param {any} step */
  const on = (set, step) => ({
    ...step,
    ready: () => isOpen(set) && shown(chosen(set, step.first)) && there(step) && !empty(),
    load: async () => {
      await open(set);
      if (!isOpen(set)) return false;
      show(set, step.first);
      await step.make?.();
      // the first scan can be read after the panels are made, and a quick «Next» used to leave them empty for good
      for (let i = 0; i < 50 && empty(); i++) { await apexSpectrum(now("chrom"), empty()); if (empty()) await new Promise(ok => setTimeout(ok, 100)); }
      for (let i = 0; i < 50 && !there(step); i++) await new Promise(ok => setTimeout(ok, 100));
      return true;
    }
  });
  const now = (/** @type {string} */ type) => E.panels.find(q => q.type === type);
  const panelOf = async (/** @type {string} */ type) => { for (let i = 0; i < 50 && !now(type); i++) await new Promise(ok => setTimeout(ok, 100)); return now(type); };
  /** the spectrum under the chromatogram while it still shows no time */
  const empty = () => { const c = now("chrom"); return c && E.panels.find(p => p.type === "spec" && p.link === c.id && !p.dda && p.r0 == null); };
  const integrated = () => now("mrm")?.ints?.length || 0;
  // the Calibration windows closed so far (the event does not bubble: caught on its way down)
  let closed = 0;
  document.addEventListener("close", e => { if (/** @type {HTMLElement} */ (e.target).querySelector?.("#qcal-h")) closed++; }, true);
  const cal = () => /** @type {HTMLButtonElement | null} */ (document.querySelector("[data-qcal]"));

  const steps = [
    on("full", { id: "st_start", prep: () => {
      if (!window.BARRA || !BARRA.isDataView() || BARRA.isOpen("file")) return;
      const was = BARRA.isOpen();
      BARRA.show("file", { noFocus: true, instant: true });
      return () => { if (!was) BARRA.close(false); };
    }, target: () => panel("#flst .grp-files")() || panel("#sb-pane")() }),
    on("full", { id: "st_parent", target: panel(".pnl.chrom") }),
    on("full", {
      id: "st_products", target: chrom, prova: true,
      initProva: () => now("chrom")?.cur,
      attesa: (/** @type {any} */ was) => { const p = now("chrom"); return !!p && p.cur !== was; }
    }),
    on("ms2", { id: "st_ms2", first: true, target: panel(".pnl.ms2c") }),
    on("mrm", { id: "st_mrm", target: panel(".pnl.mrm") }),
    // the tool acts on the active panel: the MRM one
    on("mrm", { id: "st_areas", make: async () => { const p = await panelOf("mrm"); if (p) setActive(p); }, target: panel(".iall"), prova: true, initProva: integrated, attesa: (/** @type {number} */ was) => integrated() > was }),
    // «Next» without having integrated: the areas are computed here, so the button of the calibration is there
    on("mrm", {
      id: "st_cal", target: cal, prova: true, initProva: () => closed, attesa: (/** @type {number} */ was) => closed > was,
      make: async () => { const p = await panelOf("mrm"); if (p && !integrated()) await intAll(p); }
    }),
    on("hrms", { id: "st_hr", first: true, target: panel(".pnl.spec:not(.ms2c)") }),
    on("hrms", { id: "st_hrms2", first: true, target: panel(".pnl.ms2c") }),
    on("hrms", { id: "st_hrproducts", target: panel(".pnl.chrom") }),
    { id: "st_end", target: panel("button.hq[data-help=header]") }
  ];
  // the step where the story was left: it goes on from there
  let at = 0;
  const left = (/** @type {number} */ step) => { at = step; };
  /** starts the story, or goes on with it; it opens and hides files, so not with a file of the student's own in the session */
  const start = () => { if (own()) window.toast(I18N.t("tour.story.own")); else TOUR.inizia(5, at); };
  const remove = () => { left(0); return STORYFILES.remove(); };
  return { steps, names, remove, start, left, get at() { return at; } };
})();
window.TOURSTORY = TOURSTORY;
