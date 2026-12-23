// @ts-check
// Flow (administrator mode): what `ui_show` of the catalog `tools/1` puts on screen: the XIC of an m/z and the spectrum at an RT in the Data view, a row of the last feature table under the canvas, a step
// of the plan. View only: it does what a click does, and says why when there is nothing to show. Loaded with flow-llm-tools.js. English only.
(() => {
  "use strict";
  const F = /** @type {any} */ (globalThis).FLOW, G = /** @type {any} */ (globalThis);
  const bad = (/** @type {string} */ key, /** @type {any} */ params) => ({ ok: false, content: { error_key: key, params: params || {} } });
  const good = (/** @type {any} */ content) => ({ ok: true, content });
  /** how long a panel may take to draw a large file, in ms */
  const WAIT = 20000;
  // E, AZIONI and ESP are `const` of the page's scripts: they are in scope here, but they are not properties of window
  /** @returns {{ files: any[], panels: any[], active: any, cur: number }} */
  const app = () => (typeof E === "undefined" ? { files: [], panels: [], active: null, cur: -1 } : /** @type {any} */ (E));
  /** resolves with the first truthy answer of `ok`, or null after `ms` @param {() => any} ok @param {number} ms @returns {Promise<any>} */
  const until = (ok, ms) => new Promise(done => {
    const t0 = performance.now(), tick = () => { const v = ok(); if (v || performance.now() - t0 > ms) done(v || null); else setTimeout(tick, 40); };
    tick();
  });

  /** the open files with scans, the ticked ones first, the selected one before the others; or the refusal @returns {{ files: any[] } | { why: any }} */
  const scans = () => {
    const A = app(), open = A.files.filter(f => !f.gone), files = open.filter(f => ESP.voce(f.kind)?.spettri);
    if (!files.length) return { why: bad(open.length ? "err.llm.show.scans" : "err.llm.show.files") };
    const rank = (/** @type {any} */ f) => (f.vis ? 0 : 2) + (f.k === A.cur ? 0 : 1);
    return { files: files.sort((a, b) => rank(a) - rank(b)) };
  };
  /** the Data view with a file of scans in front; an unticked one is ticked, or its panels would be empty @param {any} f */
  const front = f => { G.setView("data"); if (!f.vis) setVisOf([f], true); };

  const xic = async (/** @type {any} */ a) => {
    const s = scans(); if ("why" in s) return s.why;
    front(s.files[0]);
    const before = new Set(app().panels);
    await G.openXic(null, { mz: a.mz, diretto: true });
    const p = app().panels.find(q => !before.has(q));
    if (!p || !(await until(() => p._a, WAIT))) return bad("err.llm.tool.failed");
    return good({ shown: "show_xic", mz: a.mz, files: new Set((p._a.sr || []).map((/** @type {any} */ r) => r.k)).size });
  };

  /** the chromatogram the spectrum belongs to: the active panel, else the first one of a type with scans */
  const chrom = () => {
    const A = app(), can = (/** @type {any} */ p) => p && ["chrom", "xic"].includes(p.type) && ESP.spettri(p) && p._a?.sr?.length && A.panels.includes(p);
    return can(A.active) ? A.active : A.panels.find(p => p.type === "chrom" && can(p));
  };
  const spectrum = async (/** @type {any} */ a) => {
    const s = scans(); if ("why" in s) return s.why;
    front(s.files[0]);
    const p = await until(chrom, WAIT); if (!p) return bad("err.llm.show.chrom");
    const [from, to] = p._a.full, x = a.rt_min;
    if (x < from || x > to) return bad("err.llm.show.rt", { from: +from.toFixed(2), to: +to.toFixed(2) });
    const drawn = p._a.sr.map((/** @type {any} */ r) => r.k), f = s.files.find(q => drawn.includes(q.k)), before = new Set(app().panels);
    await AZIONI.run("chrom.specAtRt", { view: p.type, p, x, k: f ? f.k : drawn[0] });
    const sp = await until(() => app().panels.find(q => !before.has(q) && q.type === "spec"), WAIT);
    if (!sp || !(await until(() => sp._a, WAIT))) return bad("err.llm.tool.failed");
    G.reveal(sp);
    return good({ shown: "show_spectrum_at_rt", rt_min: +((sp.r0 + sp.r1) / 2).toFixed(3) });
  };

  /** the table this file put under the canvas: a second row of it needs no new reading @type {{ map: any, item: any } | null} */
  let mounted = null;
  /** the row in the Feature table view under the canvas, opened; a filter that hides it is switched off @param {any} ctx @param {any} a */
  const row = async (ctx, a) => {
    const t = await ctx.results.tableOf(a.table); if (!t) return bad("err.llm.result.none");
    if (!(await ctx.results.hasRow(t.item, a.row))) return bad("err.llm.show.row", { row: a.row, table: t.id });
    if (G.setView) G.setView("flow");
    const shown = () => (mounted && mounted.item === t.item && mounted.map === G.FEATMAP && mounted.map.alive() ? mounted.map : null);
    if (!shown() || !shown().open(a.row)) {
      await F.openResult(t.item);
      mounted = G.FEATMAP ? { map: G.FEATMAP, item: t.item } : null;
      const box = document.querySelector("#flx-root .flx-res"), note = box && box.querySelector("#ft-n"), chip = /** @type {HTMLElement | null} */ (box && box.querySelector('[data-fc="blank"][aria-pressed="true"]'));
      // «N of M rows»: before the engine answers it is empty, or 0 of 0
      await until(() => !note || /of [1-9]/.test(note.textContent || ""), WAIT);
      if (shown() && !shown().open(a.row) && chip) chip.click();
      if (!shown() || !(await until(() => shown() && shown().open(a.row), WAIT))) return bad("err.llm.tool.failed");
    }
    // the table scrolls to the row; the page may still be above the table
    document.querySelector("#flx-root .flx-res .tpt-head")?.scrollIntoView({ block: "center" });
    return good({ shown: "show_row", table: t.id, row: a.row });
  };

  const step = (/** @type {any} */ ctx, /** @type {any} */ a) => {
    const inst = F.instanceOf(ctx.S.plan, a.instance); if (!inst) return bad("err.llm.tool.args", { field: "instance" });
    ctx.select(inst.id);
    return good({ shown: "select_node", instance: inst.id });
  };

  /** the targets of `ui_show`, by name @type {Record<string, (ctx: any, a: any) => any>} */
  const SHOW = { show_xic: (_, a) => xic(a), show_spectrum_at_rt: (_, a) => spectrum(a), show_row: row, select_node: step };
  /** @param {any} ctx the page of flow-llm-tools.js @param {{show: string, args: any}} a */
  F.llmShow = (ctx, a) => (SHOW[a.show] ? SHOW[a.show](ctx, a.args || {}) : bad("err.llm.tool.args", { field: "show" }));
  F.llmShow.names = Object.keys(SHOW);
})();
