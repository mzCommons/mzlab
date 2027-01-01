// @ts-strict
"use strict";
// Peak table of the spectrum panel (button «Tabella picchi», the action `panel.tabp` of azioni-barra.js): the rows of the peak list the chart draws (p._a.data[0].d), its
// filters (threshold, max rows, sort, only labelled) and the calls of the page. The popover, COPY and CSV are peak-table.js, read on first use.
// Numbers are data: I18N.num, always with the decimal point. Classic helpers used by name: E, I18N. State per panel in p._tp.
(() => {
  /** @param {string} k @param {any} [v] */
  const T = (k, v) => I18N.t(k, v);
  /** Whitelist scalar filters for notebook records, excluding live popovers and timers. @param {any} s */
  function filters(s) {
    return {
      thr: Number.isFinite(s?.thr) && s.thr >= 0 && s.thr <= 100 ? s.thr : 2,
      max: Number.isInteger(s?.max) && s.max >= 1 && s.max <= 5000 ? s.max : 50,
      sort: s?.sort === "int" ? "int" : "mz",
      lab: s?.lab === true
    };
  }
  /** @param {any} p */
  const st = p => p._tp || (p._tp = { ...filters(p.spectrumFilter), pop: null, tm: 0 });
  /** `prec` of the panel is the fixed product of a precursor-ion scan: no shift from a precursor @param {any} p */
  const product = p => window.TITOLI?.fixedScan(p._a.data[0].f) === "PREC";
  /** the m/z window of a zoomed spectrum, else null @param {any} p */
  const zoomed = p => (p.zoom && p._a && p._a.x0 != null && p._a.x1 != null ? [p._a.x0, p._a.x1] : null);
  /** the rows to show (strings, already formatted) and the header; `digits` of the intensity (the list shows 3, clipboard and CSV keep 5) @param {any} p @param {number} [digits] */
  function indexedRows(p, digits = 5) {
    const a = p._a, s = st(p), d = a.data[0].d, prec = a.data[0].ion ?? p.prec, ms2 = p.level >= 2 && p.prec != null && !product(p), dec = a.hrp ? a.dec : (p.dec ?? 2), y = d.y0 || d.y;
    const z = zoomed(p), inz = (/** @type {number} */ j) => !z || (d.mz[j] >= z[0] && d.mz[j] <= z[1]);   // zoomed: the peaks in view, the base peak of that window is 100
    const top = PEAKINFO.top(p);
    const lab = s.lab ? (a.lbls || []).filter((/** @type {any} */ b) => typeof b.m === "number" && !b.ann).map((/** @type {any} */ b) => b.m) : null;
    /** @type {number[]} */ let ix = [];
    for (let j = 0; j < d.mz.length; j++) if (inz(j) && y[j] > 0 && y[j] / top * 100 >= s.thr && (!lab || lab.some((/** @type {number} */ m) => Math.abs(m - d.mz[j]) < 1e-9))) ix.push(j);
    ix.sort((u, v) => y[v] - y[u]); ix = ix.slice(0, Math.max(1, s.max));                       // most intense first, then the cut
    if (s.sort === "mz") ix.sort((u, v) => d.mz[u] - d.mz[v]);
    const head = ["m/z", T("tabp.c.int"), T("tabp.c.rel"), ...(ms2 ? [T("tabp.c.dmz"), T("tabp.c.nl")] : [])];
    const body = ix.map(j => [I18N.num(d.mz[j], dec), I18N.sciE(y[j], digits), I18N.num(y[j] / top * 100, 1), ...(ms2 ? [I18N.num(PEAKINFO.dmz(d.mz[j], prec), dec), I18N.num(PEAKINFO.nl(d.mz[j], prec), dec)] : [])]);
    return { head, body, ix };
  }
  /** @param {{ head: string[], body: string[][] }} r */
  const tsv = r => [r.head, ...r.body].map(l => l.join("\t")).join("\n");
  /** the popover and the CSV: peak-table.js, read on first use; `box` is that module once it is here */
  /** @type {any} */ let box = null;
  const table = () => (box ? Promise.resolve(box) : window.sayLoading(import("./peak-table.js").then(m => (box = m))));
  /** @param {any} e */ const failed = e => info(T("draw.error", { message: EH(e.message) }));
  const has = (/** @type {any} */ p) => !!(p._a && p._a.data && p._a.data[0]);
  /** opens the popover of a panel, or closes the open one @param {any} p */
  function open(p) { if (p._tp?.pop || has(p)) table().then(m => m.open(p)).catch(failed); }
  /** saves the peak list as CSV; false = nothing drawn @param {any} p */
  function save(p) { if (has(p)) table().then(m => m.save(p)).catch(failed); return has(p); }
  /** the entry «Peak list (CSV)» of the panel download menu @param {any} p @param {string} icon */
  const item = (p, icon) => ({ label: T("tabp.dl"), icon, fn: () => { if (!save(p)) info(T("panel.dl.nodata")); } });
  /** Lazy panel controls, never attached to a temporary export canvas. @param {any} p */
  function sync(p) {
    if (p._exp || p.type !== "spec" || !p.el?.isConnected) return;
    if (p._tp?.pop) {
      if (p._a?.data?.[0]) box.render(p);
      else box.close(p);
    }
    if (p._spectrumList) return p._spectrumList.sync();
    if (p._listLoading || p.uv || p.iso?.only || p._a?.data?.length !== 1 || p._a.data[0].d.diff) return;
    const canvas = p.cv;
    p._listLoading = true;
    import("./spectrum-list.js").then(({mountSpectrumList}) => {
      if (p.cv !== canvas || !p.el?.isConnected || p._spectrumList) return;
      p._spectrumList = mountSpectrumList(p);
      if (p._tp?.pop && p._spectrumList) box.render(p);
    }).catch(failed).finally(() => { p._listLoading = false; });
  }
  /** Restore only list preferences, never the live popover or a measured peak.
   * @param {any} p @param {any} next */
  function setFilters(p, next) {
    const s = st(p);
    p.spectrumFilter = filters(next);
    Object.assign(s, p.spectrumFilter);
    NBP.rememberSpectrum(p, "filter");
    if (s.pop) {
      for (const key of ["thr", "max", "sort"]) s.pop.querySelector('[data-f="' + key + '"]').value = s[key];
      s.pop.querySelector('[data-f="lab"]').checked = s.lab;
    }
    sync(p);
  }
  COMMANDS.handler("spec.filters", {
    read: p => JSON.stringify(filters(st(p))),
    apply: (p, snap) => setFilters(p, JSON.parse(snap))
  });
  window.TABPICCHI = { setFilters, sync, filters, state: st, product, zoomed, indexedRows, open, save, item, tsv };
})();
