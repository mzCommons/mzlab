// @ts-check
// Flow registers its main navigation button. Loaded with Tabui's package (static/mzfinder/, tpmine-loader.js), FIRST in the run order.
// Opening the tab draws a small static skeleton at once; the modules the shell needs (CORE) and the descriptors come in the background, the rest (LATE: results, review,
// runners) after the first draw. Nothing heavy runs before the first draw. English only. Docs: docs/agenti/flow-graphics.md («Avvio»).
(() => {
  "use strict";
  const T = /** @type {any} */ (window).QTOOLS;
  if (!T) return;
  const ICON = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="19" height="19" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 17h2c3 0 3-13 6-13s3 13 6 13h6m-4-4 4 4-4 4"></path></svg>';
  // what the shell needs to draw (the order is the order of execution)
  const CORE = ["flow-registry.js", "flow-check.js", "flow-plan.js", "flow-inputs.js", "flow-ui.js", "flow-palette.js", "flow-form.js", "flow-liste.js", "flow-compare.js", "flow-chain.js", "flow-page.js", "flow-names.js", "flow-fix.js", "flow-ready.js", "flow-canvas.js", "flow-inspect.js", "flow-issues.js", "flow-shell-css.js", "flow-pick.js", "flow-shell.js"];
  // what is used only after a click or when a result arrives; the shell hooks guard for it and redraw when it is there (F.whenLate)
  const LATE = ["flow-web-plausible.js", "flow-web-rtpredict.js", "flow-results.js", "flow-tables.js", "flow-run-end.js", "flow-meta-grid.js", "flow-samples.js", "flow-parent.js", "flow-parent-card.js", "flow-import.js", "flow-raw-files.js", "flow-xlsx.js", "flow-report.js", "flow-select.js", "flow-views-attributio.js", "flow-views-pair.js", "flow-views-trend.js", "flow-sortable.js", "flow-views-covariate.js", "flow-views-removal.js", "flow-views-dig.js", "flow-views-ms2links.js", "flow-views-pillars.js", "flow-views-kinetics.js", "flow-views-classes.js", "flow-views-competition.js", "flow-views-curve.js", "flow-views-msn.js", "flow-msn-graph.js", "flow-web-msn.js", "flow-web-tp.js", "flow-biot.js", "flow-web-ident.js", "flow-web-qc.js", "flow-web-ms2links.js", "flow-web-fragscan.js", "flow-web-suspects.js", "flow-imported.js", "flow-web-insilico.js", "flow-web-drift.js", "flow-web-group.js", "flow-web-companions.js", "flow-web-union.js", "flow-web-pair.js", "flow-web-tptable.js", "flow-web-stat.js", "flow-web-struct.js", "flow-web-estimate.js", "flow-web-transitions.js", "flow-web-quanttargets.js", "flow-web-quant.js", "flow-web-uv.js", "flow-web-inclusion.js", "flow-web-qcreport.js", "flow-web-export-annot.js", "flow-web-fbmn.js", "flow-web-semi.js", "flow-views-qc.js", "flow-msn-molecule.js", "flow-campaign.js", "flow-digest.js", "flow-review.js", "flow-decisions.js", "flow-family-proofs.js", "flow-kin-cols.js", "flow-groups.js", "flow-bg-tag.js", "flow-views-features.js", "flow-views-drift.js", "flow-views-tabui.js", "flow-views-tptab.js", "flow-desktop.js", "flow-web-run.js", "flow-live-view.js", "flow-live-card.js", "flow-kinclass-card.js", "flow-live-bar.js", "flow-live-desktop.js", "flow-live-jobs.js", "flow-web-prov.js", "flow-live.js", "flowplan-wasm.js", "flow-web-batch.js", "flow-batch-desktop.js", "flow-web-ui.js", "flow-terminal.js", "flow-run-ui.js"];
  // not in these lists: flow-llm-chart.js, flow-llm-chart-ui.js, flow-llm-tools.js, flow-llm-quality.js, flow-llm-evidence.js, flow-llm-libraries.js, flow-llm-results.js, flow-llm-show.js, flow-llm-ui.js, flow-llm-readers.js, flow-llm-errors.js and flow-llm.js (the assistant) are fetched by flow-shell.js only when the profile, the settings and the consent allow it; flow-llm-facts.js (with flow-llm-errors.js) in the profile «research»
  const LISTS = ["steps-1.json", "steps-attributio-1.json", "steps-tabui-1.json", "steps-cli-1.json"];
  const idle = (/** @type {() => void} */ fn) => { if ("requestIdleCallback" in window) /** @type {any} */ (window).requestIdleCallback(fn, { timeout: 1500 }); else setTimeout(fn, 150); };
  /** @type {Promise<any[][]> | null} */ let listsP = null;
  /** the four descriptor lists, fetched once @param {any} ctx */
  const getLists = ctx => listsP || (listsP = Promise.all(LISTS.map(async n => { const r = await fetch(new URL("mzfinder/" + n, ctx.base)); if (!r.ok) throw new Error(n); return r.json(); })).catch(e => { listsP = null; throw e; }));

  // the skeleton has the size of the real shell (bar, canvas, side box) so nothing jumps when it is replaced; colours come from the page variables
  const SK_CSS = ".flx-sk{display:flex;flex-direction:column;gap:8px;min-width:0}.flx-sk *{box-sizing:border-box}.flx-sk-bar{display:flex;flex-wrap:wrap;gap:8px;align-items:center}"
    + ".flx-sk-bar button{min-height:28px;padding:2px 10px;border:1px solid var(--line);border-radius:6px;background:var(--panel);color:var(--muted);font:inherit}"
    + ".flx-sk-body{display:grid;grid-template-columns:minmax(0,1fr) clamp(300px,30%,440px);gap:32px;align-items:start}.flx-sk-cv{border:1px solid var(--line);border-radius:10px;background:var(--panel);height:min(70vh,640px);min-height:340px}.flx-sk-side{border:1px solid var(--line);border-radius:10px;background:var(--panel);min-height:120px}"
    + "@media (max-width:900px){.flx-sk-body{grid-template-columns:minmax(0,1fr)}}";
  /** @param {HTMLElement} sec */
  const skeleton = sec => {
    if (!document.getElementById("flx-sk-css")) { const st = document.createElement("style"); st.id = "flx-sk-css"; st.textContent = SK_CSS; document.head.append(st); }
    const mk = (/** @type {string} */ tag, /** @type {string} */ cls, /** @type {string} */ text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text) n.textContent = text; return n; };
    const bar = mk("div", "flx-sk-bar", "");
    for (const t of ["Undo", "Redo", "Open plan", "Save plan", "More", "Auto-run", "Run"]) { const b = /** @type {HTMLButtonElement} */ (mk("button", "", t)); b.type = "button"; b.disabled = true; bar.append(b); }
    const body = mk("div", "flx-sk-body", ""); body.append(mk("div", "flx-sk-cv", ""), mk("div", "flx-sk-side", ""));
    const root = mk("div", "flx-sk", ""); root.id = "flx-sk"; root.setAttribute("aria-busy", "true"); root.append(bar, body);
    sec.replaceChildren(root);
  };

  /** the modules of the shell, the descriptors and the late modules' loader, once: the Flow tab uses it, and so does the «Feature table» of the 2D map, which has no Flow page @param {any} ctx */
  const boot = async ctx => {
    const L = /** @type {any} */ (window).TPLAZY;
    const [lists] = await Promise.all([getLists(ctx), L.load(...CORE)]);
    const F = /** @type {any} */ (globalThis).FLOW;
    // the rest arrives after the first draw; whoever needs it waits on F.whenLate
    if (!F.whenLate) { /** @type {() => void} */ let go = () => {}; F.whenLate = new Promise(res => { go = () => res(undefined); }).then(() => L.whenLoaded()).then(() => L.load(...LATE)); F.whenLate.catch(() => {}); F.goLate = () => go(); F.injectCss(); }
    return { F, lists };
  };
  T.flowBoot = boot;
  T.register({
    id: "flow", nav: true, name: "Flow", icon: ICON, desc: "Build and export a chain of steps",
    /** @param {HTMLElement} sec @param {any} ctx */
    async open(sec, ctx) {
      skeleton(sec);
      try {
        const { F, lists } = await boot(ctx);
        F.shell(sec, lists);
        idle(() => F.goLate());
      } catch (e) { sec.textContent = "Flow failed to load: " + (e && /** @type {any} */ (e).message || e); }
    },
  });
  // flow-button-degradation.js (the Preview box), flow-button-reports.js (Optional reports), flow-button-sweep.js (Compare values), flow-button-queue.js (Add study), flow-button-package.js (Save and Open), flow-button-find.js (filters and export of the results table), flow-button-library.js (Library changes), flow-button-import.js (tables of other programs), flow-button-lipids.js (lipid amounts by class), flow-button-study.js (several analyses of one study), flow-button-overview.js (transformation branches), flow-button-previews.js (product thumbnails), flow-button-programs.js (SIRIUS and GNPS2), flow-button-export.js (the list of the files to save), flow-button-pairs.js (both polarities), flow-button-methods.js (parameters and methods workbook of a run), flow-button-scan.js (the spectrum at a time of the chromatogram of one row), flow-button-msn.js (the MSn spectra of the parent from its infusion files), flow-button-compound.js, flow-button-card.js (the same row in a card beside the table), flow-button-split.js (where that card goes and how wide it is), flow-button-grid.js (the columns of the table and their order), flow-button-chains.js (the columns of a polymer), flow-button-figures.js, flow-button-structures.js, flow-button-ions.js, flow-button-reasons.js and flow-button-traces.js (the page of one row) load at their first use, and flow-evidence.js (the shared opener of the evidence of a result) when a result row is opened, flow-report-tables.js with the first report that has tables, flow-report-studies.js with the first that compares samples, flow-report-counts.js with the first that counts them, flow-report-follow.js with the first follow-up report, flow-report-emerging.js with Emerging signals, and in the app flow-reports-desktop.js with the first report run (the native engine in place of the worker). Keep them out of idle warming.
  // The guided action can be used without opening the canvas. Warm only on idle.
  const guided = ["flow-button.js", "flow-button-steps.js", "flow-button-map.js", "flow-button-signals.js", "flow-button-wait.js", "flow-button-roles.js", "flow-button-ticks.js", "flow-button-files.js", "flow-button-rows.js", "flow-button-suspects.js", "flow-button-lists.js", "flow-button-traits.js", "flow-button-course.js", "flow-button-conditions.js", "flow-button-order.js", "flow-button-tolerance.js", "flow-button-picks.js", "flow-button-setup-css.js", "flow-button-tp.js", "flow-button-libraries.js", "flow-button-degradation.js", "flow-button-dialog.js", "flow-button-canvas.js", "flow-button-result.js"];
  if (T.ctx) idle(() => /** @type {any} */ (window).TPLAZY?.warm(guided, true));
  // at once, before the page's own scripts queue up: the descriptors and the modules of the shell are fetched and run (they only define things), so the first click draws
  // from what is already there; the late modules are downloaded at low priority when the page is idle, and the plan compiler (flowplan-wasm.js, whose own idle step then fetches the .wasm at low priority) is started then too, after CORE (flow-registry.js makes the FLOW it writes to), so it is ready when Flow opens
  { const L = /** @type {any} */ (window).TPLAZY; if (L && T.ctx) { getLists(T.ctx).catch(() => {}); const core = L.loadNow(...CORE); core.catch(() => {}); idle(() => L.warm(LATE, true)); idle(() => Promise.all([core, L.whenLoaded()]).then(() => L.load("flowplan-wasm.js")).catch(() => {})); } }
})();
